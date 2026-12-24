//! What happens to the operations of the tools: a thread writes them into the sheet file, and each can be undone.
//!
//! A step at a time runs, on a copy of the undo list of its file. The list that comes back takes the place of the old
//! one, so that a step that fails halfway leaves the old one.

use super::scene::SheetScene;
use crate::session::{Request, Session};
use crate::task;
use better_erc::edit::{Document, History, ItemId, KicadSheet, Operation, Refusal};
use better_erc::model::Pt;
use egui::{Context, Id, Key, KeyboardShortcut, Modifiers, Response, Ui};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::sync::{Arc, LazyLock, Weak};
use ve_theme::UiExt;
use ve_theme::settings::{Setting, SettingsUi};

/// Where the setting is kept, and its key in the Settings window
const SETTING: &str = "sheets.editing";

const OFF: &str = "Editing is off. Settings, Sheet editing turns it on.";

/// How many steps can wait for the one that is written
const WAITING_MAX: usize = 100;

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
    let kept = ctx.data_mut(|d| d.get_persisted::<bool>(Id::new(SETTING)));
    kept.unwrap_or(false)
}

/// The page of the Settings window that turns editing on
pub(crate) fn settings(s: &mut SettingsUi<'_>, ctx: &Context) {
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
            ctx.data_mut(|d| d.insert_persisted(Id::new(SETTING), on));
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
        let answer = KicadSheet::new("").apply(&operation);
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

/// Writes what the tools change into the sheet files, with an undo list for each file
#[derive(Debug, Default)]
pub(super) struct Editing {
    is_on: bool,
    shown: Option<Shown>,
    /// By file; shared with the thread, which copies the one it works on
    pasts: BTreeMap<PathBuf, Arc<Past>>,
    /// The steps to come, each with its file
    waiting: VecDeque<(PathBuf, Step)>,
    running: Option<Running>,
}

/// The sheet on screen
#[derive(Debug)]
struct Shown {
    scene: Weak<SheetScene>,
    /// Its file, or why that cannot be changed
    file: Result<PathBuf, String>,
}

/// What was done here to a file
#[derive(Clone, Debug)]
struct Past {
    history: History,
    /// The file as a document. It remembers what it wrote, to take that back exactly, so it lives as long as the
    /// undo list.
    sheet: KicadSheet,
    /// The file as the last step left it; `None` before the first
    left: Option<Arc<Vec<u8>>>,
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

/// The step under way
#[derive(Debug)]
struct Running {
    file: PathBuf,
    is_change: bool,
    from: Receiver<Done>,
}

/// What a step ends with
#[derive(Debug)]
struct Done {
    past: Past,
    /// Whether the undo list was cleared, so that what waits to be undone is not in it any more
    is_cleared: bool,
    /// What the person is told
    said: Vec<String>,
}

impl Editing {
    /// Keeps up with the sheet on screen, takes what the thread did, and does what the keys say. Once in each frame,
    /// before the events of the tools.
    pub(super) fn follow(
        &mut self,
        ui: &Ui,
        response: &Response,
        (session, scene): (&Session, &Arc<SheetScene>),
        out: &mut Vec<Request>,
    ) {
        self.is_on = is_on(ui.ctx());
        let is_same = |s: &Shown| std::ptr::eq(s.scene.as_ptr(), Arc::as_ptr(scene));
        if !self.shown.as_ref().is_some_and(is_same) {
            let file = file_of(session, scene);
            // The design was read again, maybe for a change by another program
            if let Ok(file) = &file
                && self.pasts.contains_key(file)
            {
                self.push(file.clone(), Step::Look, out);
            }
            self.shown = Some(Shown {
                scene: Arc::downgrade(scene),
                file,
            });
        }
        // A key is about the undo list that was on screen, so it comes before a list the thread cleared
        self.keys(ui, response, out);
        self.take_done(session, out);
        self.start(session, out);
    }

    /// Does what a tool asked for; `name` is what the undo list calls it
    pub(super) fn apply(
        &mut self,
        (session, scene): (&Session, &SheetScene),
        (name, operation): (&str, &Operation),
        out: &mut Vec<Request>,
    ) {
        let file = match self.is_on {
            true => file_of(session, scene),
            false => Err(OFF.to_owned()),
        };
        match file {
            Ok(file) => {
                let step = Step::Do {
                    name: name.to_owned(),
                    operation: operation.clone(),
                };
                self.push(file, step, out);
                self.start(session, out);
            }
            Err(why) => out.push(Request::Refuse(format!("{name}: {why}"))),
        }
    }

    /// Why the sheet on screen cannot be changed; `None` when it can
    pub(super) fn off(&self) -> Option<String> {
        if !self.is_on {
            return Some(OFF.to_owned());
        }
        match &self.shown {
            Some(shown) => shown.file.as_ref().err().cloned(),
            None => Some("No sheet is shown".to_owned()),
        }
    }

    /// Why there is no step this way; `None` when there is one
    pub(super) fn turn_off(&self, turn: Turn) -> Option<String> {
        let off = self.off();
        if off.is_some() || self.name(turn).is_some() || self.is_changing() {
            return off;
        }
        Some(turn.nothing().to_owned())
    }

    /// What the next step this way is called; `None` without one
    pub(super) fn name(&self, turn: Turn) -> Option<&str> {
        turn.name(&self.pasts.get(self.file()?)?.history)
    }

    /// Takes the last change of the sheet file back, or does it again
    pub(super) fn turn(&mut self, turn: Turn, out: &mut Vec<Request>) {
        let file = self.file().map(Path::to_path_buf);
        match (self.turn_off(turn), file) {
            (None, Some(file)) => self.push(file, Step::Turn(turn), out),
            (why, _) => out.extend(why.map(Request::Refuse)),
        }
    }

    /// The file of the sheet on screen, when it can be changed
    fn file(&self) -> Option<&Path> {
        self.shown.as_ref()?.file.as_deref().ok()
    }

    /// Whether a change of the sheet on screen is not written yet: what can be undone then is not known
    fn is_changing(&self) -> bool {
        let shown = self.file();
        let running = self.running.iter().map(|r| (&r.file, r.is_change));
        let waiting = self.waiting.iter().map(|(f, s)| (f, s.is_change()));
        running
            .chain(waiting)
            .any(|(file, is_change)| is_change && Some(file.as_path()) == shown)
    }

    /// The keys count while the pointer is on the sheet; one typed into a field is the field's
    fn keys(&mut self, ui: &Ui, response: &Response, out: &mut Vec<Request>) {
        let is_typing = ui.memory(|m| m.focused()).is_some_and(|f| f != response.id);
        if !response.hovered() || is_typing {
            return;
        }
        for (keys, turn) in &KEYS {
            if ui.input_mut(|i| i.consume_shortcut(keys)) {
                self.turn(*turn, out);
            }
        }
    }

    fn push(&mut self, file: PathBuf, step: Step, out: &mut Vec<Request>) {
        if self.waiting.len() < WAITING_MAX {
            self.waiting.push_back((file, step));
            return;
        }
        let what = step.name(&History::default());
        out.push(Request::Refuse(format!(
            "{what}: {WAITING_MAX} changes wait to be written already"
        )));
    }

    /// Starts the next step on a thread, when none is under way
    fn start(&mut self, session: &Session, out: &mut Vec<Request>) {
        if self.running.is_some() {
            return;
        }
        let Some((file, step)) = self.waiting.pop_front() else {
            return;
        };
        let past = self.pasts.get(&file).cloned();
        let past = past.unwrap_or_else(|| Arc::new(Past::new(&file)));
        let what = step.name(&past.history);
        let (to, from) = sync_channel(1);
        let running = Running {
            file: file.clone(),
            is_change: step.is_change(),
            from,
        };
        let wake = session.repainter();
        let started = task::spawn("berc-sheet", move || {
            // Without a view there is nobody to tell, and the file has the change
            to.send(run(&file, (*past).clone(), step)).ok();
            if let Some(wake) = wake {
                wake.repaint();
            }
        });
        match started {
            Ok(_thread) => self.running = Some(running),
            Err(e) => out.push(Request::Refuse(format!("{what}: not done: {e}"))),
        }
    }

    /// Takes what the thread did, and has a changed file read again
    fn take_done(&mut self, session: &Session, out: &mut Vec<Request>) {
        let Some(running) = self.running.take() else {
            return;
        };
        match running.from.try_recv() {
            Ok(done) => {
                if done.is_cleared {
                    self.waiting.retain(|(file, step)| {
                        *file != running.file || !matches!(step, Step::Turn(_))
                    });
                }
                out.extend(done.said.into_iter().map(Request::Refuse));
                self.pasts.insert(running.file.clone(), Arc::new(done.past));
            }
            Err(TryRecvError::Empty) => {
                self.running = Some(running);
                return;
            }
            // The undo list stays as it was; if the file was changed, the next step finds that and clears it
            Err(TryRecvError::Disconnected) => out.push(Request::Refuse(format!(
                "{}: the change stopped with an error of the app",
                running.file.display()
            ))),
        }
        if running.is_change {
            // After a refusal too: the file may be another one than the one shown
            session.workspace().files_changed(&[running.file]);
        }
    }
}

impl Past {
    fn new(file: &Path) -> Past {
        Past {
            history: History::default(),
            sheet: KicadSheet::new(file),
            left: None,
        }
    }

    /// Forgets every step, as the inverses no longer fit the file; whether there was one
    fn clear(&mut self, file: &Path) -> bool {
        let is_lost = !self.is_empty();
        *self = Past::new(file);
        is_lost
    }

    fn is_empty(&self) -> bool {
        let mut names = Turn::BOTH.iter().map(|t| t.name(&self.history));
        names.all(|n| n.is_none())
    }
}

impl Step {
    fn is_change(&self) -> bool {
        !matches!(self, Step::Look)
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

/// The file of a sheet, or why it cannot be changed
fn file_of(session: &Session, scene: &SheetScene) -> Result<PathBuf, String> {
    let sheet = &scene.drawing.sheet;
    let Some((snapshot, subject)) = session.workspace().resolve(&sheet.item) else {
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
    Ok(file)
}

/// Does a step on the file, on a thread
fn run(file: &Path, mut past: Past, step: Step) -> Done {
    let mut said = Vec::new();
    let mut is_cleared = false;
    let is_other = past.left.is_some() && std::fs::read(file).ok().as_ref() != past.left.as_deref();
    if is_other && past.clear(file) {
        is_cleared = true;
        said.push(format!(
            "{} was changed by another program: its undo list is cleared",
            file.display()
        ));
        if matches!(step, Step::Turn(_)) {
            return Done {
                past,
                is_cleared,
                said,
            };
        }
    }
    let what = step.name(&past.history);
    let Past { history, sheet, .. } = &mut past;
    let result = match step {
        Step::Look => {
            return Done {
                past,
                is_cleared,
                said,
            };
        }
        Step::Do { name, operation } => history.apply(sheet, name, &operation),
        Step::Turn(turn) => match turn.run(history, sheet) {
            Ok(Some(_)) => Ok(()),
            Ok(None) => {
                said.push(turn.nothing().to_owned());
                return Done {
                    past,
                    is_cleared,
                    said,
                };
            }
            Err(why) => Err(why),
        },
    };
    if let Err(why) = result {
        let is_lost = matches!(why, Refusal::Changed { .. }) && past.clear(file);
        is_cleared |= is_lost;
        said.push(match is_lost {
            true => format!("{what}: {why}. The undo list is cleared."),
            false => format!("{what}: {why}"),
        });
        return Done {
            past,
            is_cleared,
            said,
        };
    }
    match std::fs::read(file) {
        Ok(bytes) => past.left = Some(Arc::new(bytes)),
        Err(e) => {
            is_cleared |= past.clear(file);
            said.push(format!(
                "{what} is written, but {} cannot be read: {e}. Its undo list is cleared.",
                file.display()
            ));
        }
    }
    Done {
        past,
        is_cleared,
        said,
    }
}
