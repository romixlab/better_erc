//! What happens to the operations of the tools: a thread writes them into the sheet file, and each can be undone.
//!
//! One step runs at a time, on a copy of the undo list of its file. The list that comes back takes the place of the old
//! one, so that a step that fails halfway leaves the old one.
//!
//! No step waits for another. From the start of a change until the sheet on screen is drawn from the file as written,
//! [`Editing::off`] says why nothing can be changed: a drag never starts from an old place.

use super::scene::SheetScene;
use crate::session::{Request, Session};
use crate::task;
use better_erc::edit::{Document, History, ItemId, KicadSheet, Operation, Refusal};
use better_erc::model::Pt;
use better_erc::workspace::{FileHash, ProjectName, Snapshot, file_hash};
use egui::{Context, Id, Key, KeyboardShortcut, Modifiers, Response, Ui};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::JoinHandle;
use ve_dash::Message;
use ve_theme::settings::{Setting, SettingsUi};
use ve_theme::{Tone, UiExt};

/// Where the setting is kept, and its key in the Settings window
const SETTING: &str = "sheets.editing";

const OFF: &str = "Editing is off. Settings, Sheet editing turns it on.";

const WRITING: &str = "Writing the sheet";
const READING: &str = "Reading the sheet again";

/// The keys of undo and redo. A shortcut also fits with Shift held beside it, so the one with Shift is first.
const KEYS: [(KeyboardShortcut, Turn); 3] = [
    (
        KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z),
        Turn::Redo,
    ),
    (
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Y),
        Turn::Redo,
    ),
    (
        KeyboardShortcut::new(Modifiers::COMMAND, Key::Z),
        Turn::Undo,
    ),
];

/// Whether the person lets the app change sheet files; off until the setting is turned on
fn is_on(ctx: &Context) -> bool {
    let kept = ctx.data_mut(|d| d.get_persisted::<bool>(Id::unique(SETTING)));
    kept.unwrap_or(false)
}

/// The page of the Settings window that turns editing on
pub(super) fn settings(s: &mut SettingsUi<'_>, ctx: &Context) {
    let about = "Whether the Sheets page changes schematics";
    s.category("sheets", "Sheet editing", about, |s| {
        let setting = Setting::new(SETTING, "Tools that change sheets")
            .description(
                "Each change is written into the .kicad_sch file at once, and Undo takes it back. Close the sheet in \
                 KiCad first.",
            )
            .keywords(&["edit", "write", "move", "wire", "label", "undo", "kicad_sch"])
            .default_text("Off");
        let was = is_on(ctx);
        let mut on = was;
        s.value(setting, &mut on, &false, |ui, on| {
            ui.switch(on, "Write into .kicad_sch files")
        });
        if on != was {
            ctx.data_mut(|d| d.insert_persisted(Id::unique(SETTING), on));
        }
    });
}

/// A kind of change that a tool makes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    MovedFields,
    MovedItems,
    NewItems,
}

/// The changes a sheet file takes, as its document says
static TAKEN: LazyLock<Vec<Change>> = LazyLock::new(|| {
    let all = [Change::MovedFields, Change::MovedItems, Change::NewItems];
    all.into_iter().filter(|c| c.is_taken()).collect()
});

impl Change {
    /// Why no sheet file takes it; `None` when they do
    pub(super) fn off(self) -> Option<String> {
        if TAKEN.contains(&self) {
            return None;
        }
        let taken: Vec<_> = TAKEN.iter().map(|c| c.words()).collect();
        Some(match taken.is_empty() {
            true => "A .kicad_sch file takes no changes so far".to_owned(),
            false => format!(
                "A .kicad_sch file only takes {} so far",
                taken.join(" and ")
            ),
        })
    }

    fn words(self) -> &'static str {
        match self {
            Change::MovedFields => "moved fields",
            Change::MovedItems => "moved items",
            Change::NewItems => "new items",
        }
    }

    /// Asks a document without a file, with an operation that changes nothing: any other refusal than
    /// [`Refusal::Unsupported`] is about the missing file
    fn is_taken(self) -> bool {
        let nowhere = Pt::new(0, 0);
        let operation = match self {
            Change::MovedFields => Operation::MoveField {
                symbol: ItemId(String::new()),
                field: String::new(),
                by: nowhere,
            },
            Change::MovedItems => Operation::Move {
                items: Vec::new(),
                by: nowhere,
            },
            Change::NewItems => Operation::Add(Vec::new()),
        };
        let answer = KicadSheet::new("", "").apply(&operation);
        !matches!(answer, Err(Refusal::Unsupported(_)))
    }
}

/// A way through the undo list
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    Undo,
    Redo,
}

impl Turn {
    pub(super) const BOTH: [Turn; 2] = [Turn::Undo, Turn::Redo];

    pub(super) fn label(self) -> &'static str {
        match self {
            Turn::Undo => "Undo",
            Turn::Redo => "Redo",
        }
    }

    pub(super) fn help(self) -> &'static str {
        match self {
            Turn::Undo => "Take back the last change of this sheet file",
            Turn::Redo => "Do the change again that was taken back last",
        }
    }

    /// The first of its keys
    pub(super) fn shortcut(self) -> KeyboardShortcut {
        let mut keys = KEYS.iter().filter(|(_, turn)| *turn == self);
        let (keys, _) = keys.next().expect("each way has keys");
        *keys
    }

    fn nothing(self) -> &'static str {
        match self {
            Turn::Undo => "There is nothing to undo in this sheet file",
            Turn::Redo => "There is nothing to redo in this sheet file",
        }
    }

    /// What the next step this way is called
    fn name(self, history: &History) -> Option<&str> {
        match self {
            Turn::Undo => history.undo_name(),
            Turn::Redo => history.redo_name(),
        }
    }

    fn run(self, history: &mut History, on: &mut dyn Document) -> Result<Option<String>, Refusal> {
        match self {
            Turn::Undo => history.undo(on),
            Turn::Redo => history.redo(on),
        }
    }
}

/// Why the sheet on screen cannot be changed
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Off {
    /// Until the person does something about it
    Cannot(String),
    /// Until the sheet on screen shows the file as it was written last
    Wait(String),
}

impl Off {
    pub(super) fn why(&self) -> &str {
        match self {
            Off::Cannot(why) | Off::Wait(why) => why,
        }
    }
}

/// What a view knows of the sheet on screen, to say whether its tools can change it
#[derive(Debug, Default)]
pub(super) struct Editing {
    is_on: bool,
    shown: Option<Shown>,
    /// The session's, the same in every view
    files: SheetFiles,
    /// Why the design cannot be read again, after a load that failed
    failed: Option<String>,
    /// The design, by its generation, whose other contents of the file were looked into
    looked: Option<u64>,
}

/// The sheet on screen
#[derive(Debug)]
struct Shown {
    scene: Weak<SheetScene>,
    /// Of the newest design
    generation: Option<u64>,
    /// Its file, or why that cannot be changed
    sheet: Result<OnFile, String>,
}

/// A sheet with its file
#[derive(Clone, Debug)]
struct OnFile {
    file: PathBuf,
    /// The root schematic of its design, whose lock KiCad holds for all the sheets
    root: PathBuf,
    /// The file as the newest design was read from it
    hash: FileHash,
    /// Whether the drawing is of the newest design
    is_newest: bool,
}

impl Editing {
    /// Keeps up with the sheet on screen, and does what the keys say. Once in each frame, before the events of the
    /// tools.
    pub(super) fn follow(
        &mut self,
        ui: &Ui,
        response: &Response,
        (session, scene): (&Session, &Arc<SheetScene>),
        out: &mut Vec<Request>,
    ) {
        self.is_on = is_on(ui.ctx());
        self.files = session.sheet_files().clone();
        let project = &scene.drawing.sheet.item.project;
        let newest = session.workspace().snapshot(project);
        let generation = newest.as_ref().map(|s| s.generation);
        let is_same = |s: &Shown| {
            std::ptr::eq(s.scene.as_ptr(), Arc::as_ptr(scene)) && s.generation == generation
        };
        if !self.shown.as_ref().is_some_and(is_same) {
            self.shown = Some(Shown {
                scene: Arc::downgrade(scene),
                generation,
                sheet: on_file(newest.as_deref(), scene),
            });
        }
        self.look(session);
        self.failed = match self.is_behind() {
            true => failure(session, project),
            false => None,
        };
        self.keys(ui, response, session, out);
    }

    /// Does what a tool asked for; `name` is what the undo list calls it
    pub(super) fn apply(
        &mut self,
        session: &Session,
        (name, operation): (&str, &Operation),
        out: &mut Vec<Request>,
    ) {
        let step = Step::Do {
            name: name.to_owned(),
            operation: operation.clone(),
        };
        let started = match self.off() {
            Some(off) => Err(off.why().to_owned()),
            None => self.start(session, step),
        };
        out.extend(started.err().map(|why| refuse(name, &why)));
    }

    /// Why the sheet on screen cannot be changed now; `None` when it can
    pub(super) fn off(&self) -> Option<Off> {
        if !self.is_on {
            return Some(Off::Cannot(OFF.to_owned()));
        }
        let Some(shown) = &self.shown else {
            return Some(Off::Cannot("No sheet is shown".to_owned()));
        };
        if let Err(why) = &shown.sheet {
            return Some(Off::Cannot(why.clone()));
        }
        let why = match self.files.running() {
            Some(Running::Change) => WRITING.to_owned(),
            Some(Running::Look) => READING.to_owned(),
            None if !self.is_behind() => return None,
            None => match &self.failed {
                Some(why) => format!("The design cannot be read again: {why}"),
                None => READING.to_owned(),
            },
        };
        Some(Off::Wait(why))
    }

    /// Why there is no step this way; `None` when there is one
    pub(super) fn turn_off(&self, turn: Turn) -> Option<String> {
        if let Some(off) = self.off() {
            return Some(off.why().to_owned());
        }
        match self.name(turn) {
            Some(_) => None,
            None => Some(turn.nothing().to_owned()),
        }
    }

    /// What the next step this way is called; `None` without one
    pub(super) fn name(&self, turn: Turn) -> Option<String> {
        self.files.name(&self.sheet()?.file, turn)
    }

    /// Takes the last change of the sheet file back, or does it again
    pub(super) fn turn(&mut self, turn: Turn, session: &Session, out: &mut Vec<Request>) {
        let started = match self.turn_off(turn) {
            Some(why) => Err(why),
            None => self.start(session, Step::Turn(turn)),
        };
        out.extend(started.err().map(|why| refuse(turn.label(), &why)));
    }

    /// The sheet on screen, when it has a file that can be changed
    fn sheet(&self) -> Option<&OnFile> {
        self.shown.as_ref()?.sheet.as_ref().ok()
    }

    /// Whether the sheet on screen is not the file as the last step left it
    fn is_behind(&self) -> bool {
        self.sheet().is_some_and(|sheet| {
            let left = self.files.left(&sheet.file);
            !sheet.is_newest || left.is_some_and(|left| left != sheet.hash)
        })
    }

    /// Looks at the file, once for each design that was read from other contents than the last step left: the design
    /// may be older than that step, or another program changed the file
    fn look(&mut self, session: &Session) {
        let generation = self.shown.as_ref().and_then(|s| s.generation);
        let Some(sheet) = self.sheet() else { return };
        let left = self.files.left(&sheet.file);
        let is_other = left.is_some_and(|left| left != sheet.hash);
        if !is_other || self.looked == generation || self.files.running().is_some() {
            return;
        }
        if let Err(why) = self.start(session, Step::Look) {
            log::warn!("no look at a sheet file: {why}");
        }
    }

    fn start(&mut self, session: &Session, step: Step) -> Result<(), String> {
        let sheet = self.sheet().cloned().ok_or("No sheet is shown")?;
        self.looked = self.shown.as_ref().and_then(|s| s.generation);
        self.files.start(session, sheet, step)
    }

    /// The keys count while the pointer is on the sheet; one typed into a field is the field's
    fn keys(&mut self, ui: &Ui, response: &Response, session: &Session, out: &mut Vec<Request>) {
        let is_typing = ui.memory(|m| m.focused()).is_some_and(|f| f != response.id);
        if !response.hovered() || is_typing {
            return;
        }
        for (keys, turn) in &KEYS {
            if ui.input_mut(|i| i.consume_shortcut(keys)) {
                self.turn(*turn, session, out);
            }
        }
    }
}

fn refuse(what: &str, why: &str) -> Request {
    Request::Refuse(format!("{what}: {why}"))
}

/// Why the last load of a project failed
fn failure(session: &Session, project: &ProjectName) -> Option<String> {
    let projects = session.workspace().projects();
    let project = projects.iter().find(|p| p.name == *project)?;
    Some(project.error.as_ref()?.to_string())
}

/// The file of a sheet in the newest design, or why it cannot be changed
fn on_file(newest: Option<&Snapshot>, scene: &SheetScene) -> Result<OnFile, String> {
    let sheet = &scene.drawing.sheet;
    let subject = newest.and_then(|s| Some((s, s.resolve(&sheet.item)?)));
    let Some((snapshot, subject)) = subject else {
        return Err(format!("{} is not in the design any more", sheet.name));
    };
    if !snapshot.is_own(subject.board()) {
        return Err(format!(
            "{} is on a linked board. Open the project of that board to change it.",
            sheet.name
        ));
    }
    let file = snapshot.dir.join(&scene.drawing.geometry().file);
    if file.extension().is_none_or(|e| e != "kicad_sch") {
        return Err(format!(
            "{} is not a KiCad sheet, and only those can be changed",
            file.display()
        ));
    }
    let Some(hash) = snapshot.file_hash(&file) else {
        return Err(format!(
            "{} is not among the files the design was read from",
            file.display()
        ));
    };
    Ok(OnFile {
        file,
        // The main file can be the `.kicad_pro`
        root: snapshot
            .dir
            .join(&snapshot.main)
            .with_extension("kicad_sch"),
        hash,
        is_newest: scene.drawing.is_of(snapshot),
    })
}

/// Writes changes into sheet files, one at a time, with an undo list for each file. The session has it, so that every
/// view knows what was written; a clone is the same one.
#[derive(Clone, Debug, Default)]
pub(crate) struct SheetFiles(Arc<Mutex<Files>>);

#[derive(Debug, Default)]
struct Files {
    /// By file; shared with the thread, which copies the one it works on
    pasts: BTreeMap<PathBuf, Arc<Past>>,
    /// The step under way
    running: Option<Running>,
    /// The thread of the last step
    thread: Option<JoinHandle<()>>,
}

/// What a step under way does
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Running {
    Change,
    Look,
}

/// What was done here to a file
#[derive(Clone, Debug)]
struct Past {
    history: History,
    /// The file as a document. It remembers what it wrote, to take that back exactly, so it lives as long as the
    /// undo list.
    sheet: KicadSheet,
    root: PathBuf,
    /// The file as the last step left it; `None` before the first
    left: Option<FileHash>,
}

/// What a thread does with a file
#[derive(Debug)]
enum Step {
    Do {
        name: String,
        operation: Operation,
    },
    Turn(Turn),
    /// Only looks whether another program changed the file
    Look,
}

impl SheetFiles {
    /// Waits for the change that is being written. The app calls it before a project or the window closes, so that
    /// the change is whole in the file.
    pub(crate) fn wait(&self) {
        let thread = self.lock().thread.take();
        if let Some(thread) = thread
            && thread.join().is_err()
        {
            log::error!("the thread that writes a sheet file panicked");
        }
    }

    /// The lock, also after a panic in another holder: every change under it is a single step
    fn lock(&self) -> MutexGuard<'_, Files> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn running(&self) -> Option<Running> {
        self.lock().running
    }

    fn left(&self, file: &Path) -> Option<FileHash> {
        self.lock().pasts.get(file)?.left
    }

    fn name(&self, file: &Path, turn: Turn) -> Option<String> {
        let files = self.lock();
        turn.name(&files.pasts.get(file)?.history)
            .map(str::to_owned)
    }

    /// Starts a step on a thread; why it does not. What comes of it is a message, also when the view is gone by then.
    fn start(&self, session: &Session, sheet: OnFile, step: Step) -> Result<(), String> {
        let past = {
            let mut files = self.lock();
            if files.running.is_some() {
                return Err(WRITING.to_owned());
            }
            files.running = Some(step.running());
            files.pasts.get(&sheet.file).cloned()
        };
        let past = past.unwrap_or_else(|| Arc::new(Past::new(&sheet)));
        let (files, weak) = (self.clone(), session.downgrade());
        let (speaker, wake) = (session.speaker(), session.repainter());
        let started = task::spawn("berc-sheet", move || {
            let is_change = step.running() == Running::Change;
            let work = AssertUnwindSafe(|| run(&sheet, (*past).clone(), step));
            let done = catch_unwind(work);
            let said = {
                let mut files = files.lock();
                files.running = None;
                match done {
                    Ok((past, said)) => {
                        files.pasts.insert(sheet.file.clone(), Arc::new(past));
                        said
                    }
                    // The undo list stays as it was; if the file was changed, the next step finds that
                    Err(_panic) => Some(format!(
                        "{}: the change stopped with an error of the app",
                        sheet.file.display()
                    )),
                }
            };
            // After a refusal too: the file may be another one than the one shown
            if is_change && let Some(session) = weak.upgrade() {
                session.workspace().files_changed(&[sheet.file]);
            }
            if let Some(said) = said {
                speaker.say(Message::new(Tone::Warn, said));
            }
            if let Some(wake) = wake {
                wake.repaint();
            }
        });
        let mut files = self.lock();
        match started {
            Ok(thread) => {
                files.thread = Some(thread);
                Ok(())
            }
            Err(e) => {
                files.running = None;
                Err(format!("not done: {e}"))
            }
        }
    }
}

impl Past {
    fn new(sheet: &OnFile) -> Past {
        Past {
            history: History::default(),
            sheet: KicadSheet::new(&sheet.file, &sheet.root),
            root: sheet.root.clone(),
            left: None,
        }
    }

    /// Forgets every step, as the inverses no longer fit the file; whether there was one
    fn clear(&mut self, sheet: &OnFile) -> bool {
        let mut names = Turn::BOTH.iter().map(|t| t.name(&self.history));
        let is_lost = names.any(|n| n.is_some());
        *self = Past::new(sheet);
        is_lost
    }
}

impl Step {
    fn running(&self) -> Running {
        match self {
            Step::Look => Running::Look,
            Step::Do { .. } | Step::Turn(_) => Running::Change,
        }
    }

    /// What it is called in a message
    fn name(&self, history: &History) -> String {
        match self {
            Step::Do { name, .. } => name.clone(),
            Step::Turn(turn) => match turn.name(history) {
                Some(name) => format!("{} {name}", turn.label()),
                None => turn.label().to_owned(),
            },
            Step::Look => "Look for changes by other programs".to_owned(),
        }
    }
}

/// Does a step on the file, on a thread: the undo list after it, and what the person is told. The file is only changed
/// while it is the one on screen.
fn run(on: &OnFile, mut past: Past, step: Step) -> (Past, Option<String>) {
    let file = on.file.display();
    let what = step.name(&past.history);
    let now = match std::fs::read(&on.file) {
        Ok(bytes) => file_hash(&bytes),
        // The load that follows says it too
        Err(e) => return (past, Some(format!("{what}: {file} cannot be read: {e}"))),
    };
    if past.root != on.root {
        // Another project has the sheet too: its own root can be locked
        past.sheet = KicadSheet::new(&on.file, &on.root);
        past.root.clone_from(&on.root);
    }
    let is_lost = past.left.is_some_and(|left| left != now) && past.clear(on);
    past.left = Some(now);
    let other = match is_lost {
        true => format!("{file} was changed by another program: its undo list is cleared"),
        false => format!("{file} was changed by another program and is read again"),
    };
    let result = match step {
        Step::Look => return (past, is_lost.then_some(other)),
        _ if now != on.hash => return (past, Some(format!("{what}: not done. {other}"))),
        Step::Do { name, operation } => past.history.apply(&mut past.sheet, name, &operation),
        Step::Turn(turn) => match turn.run(&mut past.history, &mut past.sheet) {
            Ok(Some(_)) => Ok(()),
            Ok(None) => return (past, Some(turn.nothing().to_owned())),
            Err(why) => Err(why),
        },
    };
    let said =
        result.err().map(
            |why| match matches!(why, Refusal::Changed { .. }) && past.clear(on) {
                true => format!("{what}: {why}. The undo list is cleared."),
                false => format!("{what}: {why}"),
            },
        );
    match std::fs::read(&on.file) {
        Ok(bytes) => {
            past.left = Some(file_hash(&bytes));
            (past, said)
        }
        Err(e) => {
            past.clear(on);
            let said = said.unwrap_or_else(|| format!("{what} is written"));
            let lost = format!("{said}, but {file} cannot be read: {e}. Its undo list is cleared.");
            (past, Some(lost))
        }
    }
}
