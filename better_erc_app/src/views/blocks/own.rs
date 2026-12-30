//! The blocks a person names in the project file (VIEW-62), in the page's panel: each to select, to hide or show, and
//! to give or take the selected parts and sheets. The dialog names a new one, and changes or deletes one there is.
//!
//! A block that a linked board brings along from its own project file is listed too. A change of it goes to the file
//! of the project, where the block of the same name stands in its place: the board's own file stays as it is.

use super::panel::block_kind;
use crate::draw::PanelRow;
use crate::session::{Focus, Request, Session};
use better_erc::checks::internals::apply::part_by_key;
use better_erc::checks::project_file::blocks::{
    BlockDef, SeenPart, linked_name, of_linked, sheet_key, sheet_place,
};
use better_erc::checks::project_file::edit::Edit;
use better_erc::model::system::designator;
use better_erc::model::{BoardId, PartId, SheetId, Subject, natural_cmp};
use better_erc::workspace::query::{Block, BlockDiagram, BlockKind, LeftoverReason, Named};
use better_erc::workspace::{Item, ItemRef, ProjectName, Snapshot};
use egui::{Align, Button, Context, Id, Key, Layout, Modifiers, ScrollArea, Ui};
use egui::{WidgetInfo, WidgetType};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ve_theme::icons::ph;
use ve_theme::props::{TextField, TextFieldResponse};
use ve_theme::{ActionButton, ConfirmButton, Dialog, DialogOutcome, Tone, UiExt};

const WIDTH: f32 = 460.0;
const LIST_HEIGHT_MAX: f32 = 280.0;

const WRITING: &str = "The project file is being written: wait until the design is read again";
const HOLDS_NOTHING: &str =
    "It holds nothing: its parts and sheets are in other blocks of the project file";
const NOTHING_SELECTED: &str = "Select a block, a sheet or parts first";

/// The named blocks of the diagrams' projects with their controls
pub(super) fn section(
    ui: &mut Ui,
    session: &Session,
    focus: &Focus,
    diagrams: &[BlockDiagram],
    out: &mut Vec<Request>,
) {
    let snapshots = diagrams.iter().filter_map(|d| {
        let snapshot = session.workspace().snapshot(&d.project)?;
        Some((d, snapshot))
    });
    let snapshots: Vec<(&BlockDiagram, Arc<Snapshot>)> = snapshots.collect();
    let known: Vec<Known<'_>> = snapshots
        .iter()
        .map(|(diagram, snapshot)| Known::of(diagram, snapshot))
        .collect();
    ui.section_header(
        "Named blocks",
        "The blocks that the project file names. A click on one selects its parts.",
    );
    let mut asked = None;
    for of in &known {
        if known.len() > 1 {
            ui.muted_label(of.project().as_str());
        }
        let draft = ui.push_id(of.project(), |ui| of.show(ui, focus, out));
        asked = asked.or(draft.inner);
    }
    dialog(ui, &known, asked, out);
}

/// Shows the dialog of the draft that was `asked` for, or of the one that is open
fn dialog(ui: &Ui, known: &[Known<'_>], asked: Option<Draft>, out: &mut Vec<Request>) {
    let id = Id::new("block of the project file");
    let openings = id.with("openings");
    let draft = match asked {
        Some(draft) => {
            let opening = ui.data_mut(|d| {
                let count = d.get_temp_mut_or_default::<u64>(openings);
                *count += 1;
                *count
            });
            Some(Draft { opening, ..draft })
        }
        None => ui.data(|d| d.get_temp::<Draft>(id)),
    };
    let Some(draft) = draft else {
        return;
    };
    // A project closed meanwhile takes the dialog with it
    let of = known.iter().find(|k| *k.project() == draft.project);
    let kept = of.and_then(|of| draft.show(ui.ctx(), of, out));
    ui.data_mut(|d| match kept {
        Some(draft) => {
            d.insert_temp(id, draft);
        }
        None => {
            d.remove::<Draft>(id);
        }
    });
}

/// A named block with where it is written
struct Entry<'a> {
    name: Cow<'a, str>,
    /// As the project's file says it, or would
    def: Cow<'a, BlockDef>,
    /// The own project file of the linked board that brings it; `None` for the project's file
    file: Option<&'a str>,
}

/// The named blocks of a project, as its last load read them
struct Known<'a> {
    diagram: &'a BlockDiagram,
    snapshot: &'a Snapshot,
    /// Those of the project's file, then those the linked boards bring
    entries: Vec<Entry<'a>>,
    /// The block of the project's file that each part and sheet it names is in
    held: BTreeMap<&'a str, &'a str>,
}

impl<'a> Known<'a> {
    fn of(diagram: &'a BlockDiagram, snapshot: &'a Snapshot) -> Known<'a> {
        let mut known = Known {
            diagram,
            snapshot,
            entries: Vec::new(),
            held: BTreeMap::new(),
        };
        let Some(file) = &snapshot.project_file else {
            return known;
        };
        for (name, def) in &file.config.blocks {
            let holds = def.parts.keys().chain(&def.sheets);
            let holds = holds.map(|key| (key.as_str(), name.as_str()));
            known.held.extend(holds);
            known.entries.push(Entry {
                name: Cow::Borrowed(name),
                def: Cow::Borrowed(def),
                file: None,
            });
        }
        let design = &snapshot.design;
        for (at, board) in design.boards.iter().enumerate() {
            let id = BoardId::from_index(at);
            let Some(config) = of_linked(&file.config, design, id) else {
                continue;
            };
            for (name, def) in &config.blocks {
                let name = linked_name(&board.name, name);
                if file.config.blocks.contains_key(&name) {
                    continue;
                }
                let mut def = def.of_linked(&board.name);
                // Those of the project's file go first
                def.parts
                    .retain(|key, _| !known.held.contains_key(key.as_str()));
                def.sheets
                    .retain(|key| !known.held.contains_key(key.as_str()));
                known.entries.push(Entry {
                    name: Cow::Owned(name),
                    def: Cow::Owned(def),
                    file: Some(config.file.as_deref().unwrap_or_default()),
                });
            }
        }
        known
    }

    fn project(&self) -> &'a ProjectName {
        &self.diagram.project
    }

    fn entry(&self, name: &str) -> Option<&Entry<'a>> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// The named block in the diagram; `None` for a hidden one and one without a part there
    fn drawn(&self, name: &str) -> Option<&'a Block> {
        let mut blocks = self.diagram.blocks.iter();
        blocks.find(|b| b.own_name.as_deref() == Some(name))
    }

    /// The parts of a named block on the boards shown, also of a hidden one
    fn parts(&self, name: &str) -> Vec<&'a Named> {
        if let Some(block) = self.drawn(name) {
            return block.parts.iter().collect();
        }
        let hidden = self.diagram.leftovers.iter().filter(
            |l| matches!(&l.reason, LeftoverReason::Hidden(block) if block.as_str() == name),
        );
        hidden.map(|l| &l.part).collect()
    }

    /// Where the generation of the project is kept that the last edit was asked for
    fn sent(&self) -> Id {
        Id::new(("block sent", self.project()))
    }

    /// Asks for `edits` of the project file, and has every control off until it is read again
    fn write(&self, ui: &Ui, edits: Vec<Edit>, out: &mut Vec<Request>) {
        ui.data_mut(|d| d.insert_temp(self.sent(), self.snapshot.generation));
        out.push(Request::Edit(self.project().clone(), edits));
    }

    /// Why nothing more can be written now
    fn why_writing(&self, ctx: &Context) -> Option<String> {
        let sent = ctx.data(|d| d.get_temp::<u64>(self.sent()));
        (sent == Some(self.snapshot.generation)).then(|| WRITING.to_owned())
    }

    /// What is selected, looked up again only for another selection or load
    fn picked(&self, ctx: &Context, focus: &Focus) -> Arc<Picked> {
        type Kept = (Arc<BTreeSet<ItemRef>>, u64, Arc<Picked>);
        let id = Id::new(("block picked", self.project()));
        let generation = self.snapshot.generation;
        if let Some((selection, of, picked)) = ctx.data(|d| d.get_temp::<Kept>(id))
            && Arc::ptr_eq(&selection, &focus.selection)
            && of == generation
        {
            return picked;
        }
        let picked = Arc::new(Picked::of(self.snapshot, focus));
        let kept: Kept = (focus.selection.clone(), generation, picked.clone());
        ctx.data_mut(|d| d.insert_temp(id, kept));
        picked
    }

    /// Draws the blocks and the button for a new one; the block to write in the dialog, when a person asks for it
    fn show(&self, ui: &mut Ui, focus: &Focus, out: &mut Vec<Request>) -> Option<Draft> {
        let picked = self.picked(ui.ctx(), focus);
        if self.entries.is_empty() {
            ui.muted_label(
                "The project file names no block yet: select parts or a block, and name them.",
            );
        }
        let mut draft = None;
        for entry in &self.entries {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let edit = ActionButton::icon(
                        ph::PENCIL_SIMPLE,
                        format!("Edit {}…", entry.name),
                        "Changes or deletes the block in the project file",
                    );
                    if ui.add(edit).clicked() {
                        draft = Some(Draft::of(self.project(), entry));
                    }
                    self.quick(ui, entry, &picked, out);
                    self.row(ui, focus, entry, out);
                });
            });
        }
        let name = ActionButton::new(
            "Name the selection…",
            "Makes one block of the selected parts and sheets in the project file",
        );
        let why_not = self.why_writing(ui.ctx()).or_else(|| picked.why_none());
        if ui.add(name.disabled_because(why_not)).clicked() {
            draft = Some(Draft::new(self.project(), &picked));
        }
        draft
    }

    /// The buttons that write at once: give and take the selection, hide and show. From the right.
    fn quick(&self, ui: &mut Ui, entry: &Entry<'_>, picked: &Picked, out: &mut Vec<Request>) {
        let name = &entry.name;
        let is_writing = self.why_writing(ui.ctx());
        let mut wanted = None;
        let (icon, verb, help) = match entry.def.hide {
            true => (
                ph::EYE_SLASH,
                "Show",
                "Shows the block in the diagram again",
            ),
            false => (
                ph::EYE,
                "Hide",
                "Leaves the block out of the diagram; its parts are listed as not in a block",
            ),
        };
        let hide = ActionButton::icon(icon, format!("{verb} {name}"), help);
        let is_empty = entry.def.parts.is_empty() && entry.def.sheets.is_empty();
        let why_not = is_writing
            .clone()
            .or_else(|| (is_empty && !entry.def.hide).then(|| HOLDS_NOTHING.to_owned()));
        if ui.add(hide.disabled_because(why_not)).clicked() {
            wanted = Some(BlockDef {
                hide: !entry.def.hide,
                ..entry.def.clone().into_owned()
            });
        }
        let without = picked.taken_from(&entry.def);
        let take = ActionButton::icon(
            ph::MINUS,
            format!("Take the selection out of {name}"),
            "The block no longer names the selected parts and sheets",
        );
        let why_not = is_writing
            .clone()
            .or_else(|| without.as_ref().err().cloned());
        if ui.add(take.disabled_because(why_not)).clicked() {
            wanted = without.ok();
        }
        let with = picked.added_to(&entry.def, |key| self.is_elsewhere(key, name));
        let add = ActionButton::icon(
            ph::PLUS,
            format!("Add the selection to {name}"),
            "The block holds the selected parts and sheets too",
        );
        let why_not = is_writing.or_else(|| with.as_ref().err().cloned());
        if ui.add(add.disabled_because(why_not)).clicked() {
            wanted = with.ok();
        }
        if let Some(block) = wanted {
            let edit = Edit::Block {
                name: name.to_string(),
                block: Some(block),
            };
            self.write(ui, vec![edit], out);
        }
    }

    /// The block's name, to select its parts
    fn row(&self, ui: &mut Ui, focus: &Focus, entry: &Entry<'_>, out: &mut Vec<Request>) {
        let parts = self.parts(&entry.name);
        let by_parts = || self.drawn(&entry.name).map(|b| b.kind);
        let kind = entry.def.kind.or_else(by_parts).unwrap_or(BlockKind::Other);
        let row = PanelRow {
            icon: match entry.def.hide {
                true => ph::EYE_SLASH.into(),
                false => block_kind(kind).0.into(),
            },
            label: &entry.name,
            count: &parts.len().to_string(),
            depth: 0,
            is_on: !parts.is_empty(),
            is_current: !parts.is_empty()
                && parts.iter().all(|p| focus.selection.contains(&p.item)),
            about: None,
        };
        let response = row
            .show(ui)
            .on_hover_ui(|ui| {
                ui.strong(&*entry.name);
                if let Some(text) = &entry.def.text {
                    ui.label(text);
                }
                if entry.def.hide {
                    ui.label("Hidden: its parts are listed as not in a block");
                }
                if let Some(file) = entry.file {
                    ui.label(format!(
                        "Named in {file}, the linked board's own project file"
                    ));
                }
                ui.muted_label("Click: select its parts");
            })
            .on_disabled_hover_text(format!(
                "{}: no part of it is on the boards shown",
                entry.name
            ));
        if response.clicked() {
            let items = parts.iter().map(|p| p.item.clone()).collect();
            out.push(Request::Select(items));
        }
    }

    /// Why the block `name` cannot hold a part or sheet: another block of the project's file names it
    fn is_elsewhere(&self, key: &str, name: &str) -> Option<String> {
        let other = self.held.get(key).filter(|other| **other != name)?;
        Some(format!(
            "{key} is in the block {other} already: take it out there first"
        ))
    }

    /// Why a block cannot get this name; `was` is the one it has
    fn name_problem(&self, name: &str, was: Option<&str>) -> Option<String> {
        if name.trim().is_empty() {
            return Some("The block needs a name".to_owned());
        }
        if was == Some(name) {
            return None;
        }
        Some(match self.entry(name)?.file {
            None => format!("The project file has a block {name} already"),
            Some(file) => format!("{file} names a block {name} already: edit that one"),
        })
    }

    /// The part a key of the project file names
    fn part(&self, key: &str) -> Option<(BoardId, PartId)> {
        part_by_key(&self.snapshot.design, key)
    }

    fn has_sheet(&self, key: &str) -> bool {
        let snapshot = self.snapshot;
        let Some((on, path)) = sheet_place(&snapshot.design, key) else {
            return false;
        };
        let has = |board: BoardId| {
            let board = snapshot.design.board(board);
            let mut sheets = (0..board.sheets.len()).map(SheetId::from_index);
            sheets.any(|s| board.sheet_path(s) == path)
        };
        match on {
            Some(board) => has(board),
            None => (0..snapshot.own_boards).map(BoardId::from_index).any(has),
        }
    }
}

/// The value and footprint a part has now
fn seen(snapshot: &Snapshot, (board, part): (BoardId, PartId)) -> SeenPart {
    let part = snapshot.design.board(board).part(part);
    let field = |name: &str| {
        part.field(name)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    SeenPart {
        value: field("Value"),
        footprint: field("Footprint"),
    }
}

/// What of a project is selected, as the project file names it
#[derive(Debug, Default)]
struct Picked {
    parts: BTreeMap<String, SeenPart>,
    sheets: BTreeSet<String>,
    /// Why something selected cannot be named
    refused: Vec<String>,
}

impl Picked {
    fn of(snapshot: &Snapshot, focus: &Focus) -> Picked {
        let mut picked = Picked::default();
        for item in focus.selection.iter() {
            picked.add(snapshot, item);
        }
        picked
    }

    fn add(&mut self, snapshot: &Snapshot, item: &ItemRef) {
        if !matches!(item.item, Item::Part(_) | Item::Sheet(_) | Item::Board) {
            return;
        }
        let design = &snapshot.design;
        match snapshot.resolve(item) {
            Some(Subject::Part(board, part)) => self.add_part(snapshot, (board, part)),
            Some(Subject::Sheet(board, sheet)) => {
                let b = design.board(board);
                let is_root = b.sheet(sheet).parent.is_none();
                if !is_root || b.sheets.len() == 1 {
                    self.sheets.insert(sheet_key(design, board, sheet));
                    return;
                }
                // The path of the root means the whole board, and the block of the root is what is drawn on it itself
                for (at, part) in b.parts.iter().enumerate() {
                    if part.sheet == sheet {
                        self.add_part(snapshot, (board, PartId::from_index(at)));
                    }
                }
            }
            Some(Subject::Board(board)) if !snapshot.is_own(board) => {
                let b = design.board(board);
                let mut sheets = (0..b.sheets.len()).map(SheetId::from_index);
                let root = sheets.find(|s| b.sheet(*s).parent.is_none());
                self.sheets
                    .extend(root.map(|root| sheet_key(design, board, root)));
            }
            _ => {}
        }
    }

    fn add_part(&mut self, snapshot: &Snapshot, at: (BoardId, PartId)) {
        let (board, id) = at;
        let b = snapshot.design.board(board);
        let part = b.part(id);
        // A power symbol
        if part.designator.starts_with('#') {
            return;
        }
        let key = designator(&b.name, board.index() == 0, &part.designator);
        if part_by_key(&snapshot.design, &key) == Some(at) {
            self.parts.insert(key, seen(snapshot, at));
        } else {
            self.refused.push(format!(
                "Several parts are called {key}: annotate the schematic first"
            ));
        }
    }

    fn is_empty(&self) -> bool {
        self.parts.is_empty() && self.sheets.is_empty()
    }

    /// Why there is nothing to name
    fn why_none(&self) -> Option<String> {
        self.refused
            .first()
            .cloned()
            .or_else(|| self.is_empty().then(|| NOTHING_SELECTED.to_owned()))
    }

    fn keys(&self) -> impl Iterator<Item = &String> {
        self.parts.keys().chain(&self.sheets)
    }

    /// `def` with the selection in it, or why not; `is_elsewhere` tells why a part or sheet is not free
    fn added_to(
        &self,
        def: &BlockDef,
        is_elsewhere: impl Fn(&str) -> Option<String>,
    ) -> Result<BlockDef, String> {
        if let Some(why) = self.why_none() {
            return Err(why);
        }
        if let Some(why) = self.keys().find_map(|key| is_elsewhere(key)) {
            return Err(why);
        }
        let mut with = def.clone();
        for (key, seen) in &self.parts {
            // One that is there keeps what the file says of it
            let there = with.parts.entry(key.clone());
            there.or_insert_with(|| seen.clone());
        }
        with.sheets.extend(self.sheets.iter().cloned());
        match with == *def {
            true => Err("The block names the selection already".to_owned()),
            false => Ok(with),
        }
    }

    /// `def` without the selection, or why not
    fn taken_from(&self, def: &BlockDef) -> Result<BlockDef, String> {
        if self.is_empty() {
            return Err(NOTHING_SELECTED.to_owned());
        }
        let mut without = def.clone();
        without.parts.retain(|key, _| !self.parts.contains_key(key));
        without.sheets.retain(|key| !self.sheets.contains(key));
        if without == *def {
            return Err(
                "The block does not name the selection. What is on a sheet of it, or serves a part of it, \
                 comes along by itself."
                    .to_owned(),
            );
        }
        if without.parts.is_empty() && without.sheets.is_empty() {
            return Err("Nothing would be left in the block: delete it in its dialog".to_owned());
        }
        Ok(without)
    }
}

/// A block as a person writes it, before it is saved
#[derive(Clone, Debug)]
struct Draft {
    project: ProjectName,
    name: String,
    def: BlockDef,
    /// The entry of the project's file that the dialog began with; `None` for a new one
    given: Option<(String, BlockDef)>,
    /// The own project file of the linked board that names it, for a block the project's file does not have
    file: Option<String>,
    /// Tells the fields of this dialog apart from those of the dialogs before it, which may keep a text
    opening: u64,
    /// Save was asked for while a field had a text that is not set yet: it is saved once the field has given it
    is_saving: bool,
}

/// What a field of the dialog did
#[derive(Default)]
struct Typed {
    /// The field with a text that may not be set yet
    in_field: Option<Id>,
    /// Escape took the text back
    is_taken_back: bool,
}

impl Typed {
    fn of(field: &TextFieldResponse) -> Typed {
        let response = &field.response;
        Typed {
            in_field: response.has_focus().then_some(response.id),
            is_taken_back: field.taken_back,
        }
    }
}

#[derive(Clone, Copy)]
enum Answer {
    Cancel,
    Save,
}

impl Draft {
    /// A block without a name, of what is selected
    fn new(project: &ProjectName, picked: &Picked) -> Draft {
        Draft {
            project: project.clone(),
            name: String::new(),
            def: BlockDef {
                parts: picked.parts.clone(),
                sheets: picked.sheets.clone(),
                ..BlockDef::default()
            },
            given: None,
            file: None,
            opening: 0,
            is_saving: false,
        }
    }

    /// A block there is, to change it
    fn of(project: &ProjectName, entry: &Entry<'_>) -> Draft {
        let name = entry.name.to_string();
        let def = entry.def.clone().into_owned();
        Draft {
            project: project.clone(),
            given: entry.file.is_none().then(|| (name.clone(), def.clone())),
            file: entry.file.map(str::to_owned),
            name,
            def,
            opening: 0,
            is_saving: false,
        }
    }

    /// Draws the dialog over the window; `None` once it is answered
    fn show(mut self, ctx: &Context, known: &Known<'_>, out: &mut Vec<Request>) -> Option<Draft> {
        let title = match (&self.given, &self.file) {
            (Some((name, _)), _) => format!("Block {name} of {}", self.project),
            (None, Some(_)) => format!("Block {} of {}", self.name, self.project),
            (None, None) => format!("New block of {}", self.project),
        };
        let stale = known.why_writing(ctx).or_else(|| self.stale(known));
        let mut is_removed = false;
        let mut in_field = None;
        let dialog = Dialog::new(("block", self.opening), title).width(WIDTH);
        let asked = dialog.show(ctx, |ui, answers| {
            let (name, text) = (self.name_field(ui, known), self.text_field(ui));
            in_field = name.in_field.or(text.in_field);
            if name.is_taken_back || text.is_taken_back {
                // The dialog would close on the Escape that took a text back
                ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            }
            self.kinds(ui);
            ui.check(&mut self.def.hide, "Hide the block")
                .on_hover_text("The diagram leaves it out and lists its parts as not in a block");
            ui.add_space(8.0);
            self.held(ui, known);
            if let Some(why) = self.stale(known) {
                let help = "The project file was read again meanwhile";
                ui.badge("changed", Tone::Warn, help);
                ui.label(why);
            }
            if self.given.is_some() {
                ui.add_space(8.0);
                is_removed = self.delete_button(ui, stale.as_deref());
            }
            let cancel = ActionButton::new("Cancel", "Leaves the project file as it is");
            answers.button(cancel, Answer::Cancel);
            let save = ActionButton::new("Save", "Writes the block to the project file");
            // Not primary: Enter sets a field, and would save with it
            // A text in a field may be the change that is missing: the click that leaves the field saves it too
            let problem = || self.problem(known).filter(|_| in_field.is_none());
            let save = save.disabled_because(stale.clone().or_else(problem));
            answers.button(save, Answer::Save);
        });
        let edits = match asked {
            _ if is_removed => self.delete(),
            Some(DialogOutcome::Answer(Answer::Save)) => {
                return self.save(ctx, known, in_field, out);
            }
            None if self.is_saving && stale.is_none() => {
                return self.save(ctx, known, in_field, out);
            }
            None => return Some(self),
            Some(DialogOutcome::Answer(Answer::Cancel) | DialogOutcome::Dismissed) => return None,
        };
        self.send(ctx, known, edits, out)
    }

    /// Asks for the edits, which answers the dialog
    fn send(
        self,
        ctx: &Context,
        known: &Known<'_>,
        edits: Vec<Edit>,
        out: &mut Vec<Request>,
    ) -> Option<Draft> {
        ctx.data_mut(|d| d.insert_temp(known.sent(), known.snapshot.generation));
        out.push(Request::Edit(self.project, edits));
        None
    }

    /// Saves the block, after the field that still has the keyboard has set its text; the dialog stays when that text
    /// is a problem
    fn save(
        mut self,
        ctx: &Context,
        known: &Known<'_>,
        in_field: Option<Id>,
        out: &mut Vec<Request>,
    ) -> Option<Draft> {
        self.is_saving = in_field.is_some();
        if let Some(field) = in_field {
            ctx.memory_mut(|m| m.surrender_focus(field));
            ctx.request_repaint();
            return Some(self);
        }
        if self.problem(known).is_some() {
            return Some(self);
        }
        let edits = self.edits();
        self.send(ctx, known, edits, out)
    }

    /// The name the block has in the project's file
    fn was(&self) -> Option<&str> {
        self.given.as_ref().map(|(name, _)| name.as_str())
    }

    fn edits(&self) -> Vec<Edit> {
        let renamed = self.was().filter(|was| *was != self.name);
        let rename = renamed.map(|was| Edit::RenameBlock {
            from: was.to_owned(),
            to: self.name.clone(),
        });
        let block = Edit::Block {
            name: self.name.clone(),
            block: Some(self.def.clone()),
        };
        rename.into_iter().chain([block]).collect()
    }

    fn delete(&self) -> Vec<Edit> {
        let name = self.was().map(str::to_owned);
        name.map(|name| Edit::Block { name, block: None })
            .into_iter()
            .collect()
    }

    /// What the project file says of the block now, where that is not what the dialog began with
    fn stale(&self, known: &Known<'_>) -> Option<String> {
        let (name, given) = self.given.as_ref()?;
        match known.entry(name).filter(|e| e.file.is_none()) {
            Some(now) if *now.def == *given => None,
            Some(_) => Some(format!(
                "The project file says something else of {name} now: cancel, and edit it again"
            )),
            None => Some(format!("The project file has no block {name} now")),
        }
    }

    /// Why the block cannot have the name in the field
    fn name_problem(&self, known: &Known<'_>) -> Option<String> {
        match &self.file {
            // Its name says which block of the linked board it stands for
            Some(_) => {
                let now = known.entry(&self.name).filter(|e| e.file.is_none())?;
                Some(format!("The project file has a block {} already", now.name))
            }
            None => known.name_problem(&self.name, self.was()),
        }
    }

    /// Draws the field of the name
    fn name_field(&mut self, ui: &mut Ui, known: &Known<'_>) -> Typed {
        let fixed = self.file.as_ref().map(|file| {
            format!("{file}, a linked board's own project file, names it: the project file changes it by that name")
        });
        let field = TextField::new(&self.name)
            .id_salt(("block name", self.opening))
            .label("Name of the block")
            .hint("Motor driver")
            .tooltip("The title of the block in the diagram")
            .disabled_because(fixed)
            .trim()
            .show(ui);
        let typed = Typed::of(&field);
        if let Some(name) = field.committed {
            self.name = name;
        }
        if let Some(why) = self.name_problem(known) {
            ui.label(why);
        }
        typed
    }

    /// Draws the field of the text
    fn text_field(&mut self, ui: &mut Ui) -> Typed {
        let field = TextField::new(self.def.text.as_deref().unwrap_or_default())
            .id_salt(("block text", self.opening))
            .label("What the block does")
            .hint("what it does, in a line")
            .tooltip("Optional: a line under the title of the block")
            .trim()
            .show(ui);
        let typed = Typed::of(&field);
        if let Some(text) = field.committed {
            self.def.text = (!text.is_empty()).then_some(text);
        }
        typed
    }

    fn kinds(&mut self, ui: &mut Ui) {
        let by_parts = (None, "By its parts", "The kind of its largest IC");
        let kinds = BlockKind::ALL.map(|kind| {
            (
                Some(kind),
                block_kind(kind).1,
                "The colour and group of the block",
            )
        });
        ui.horizontal_wrapped(|ui| {
            ui.muted_label("Kind");
            for (kind, name, help) in [by_parts].into_iter().chain(kinds) {
                let is_chosen = self.def.kind == kind;
                let choice = ui.add(Button::selectable(is_chosen, name));
                // The panel under the dialog has rows of these names
                choice.widget_info(|| {
                    let name = format!("Kind: {name}");
                    WidgetInfo::selected(WidgetType::SelectableLabel, true, is_chosen, name)
                });
                if choice.on_hover_text(help).clicked() {
                    self.def.kind = kind;
                }
            }
        });
    }

    /// The parts and sheets it names, each to take out
    fn held(&mut self, ui: &mut Ui, known: &Known<'_>) {
        ui.muted_label("It holds these, with what serves each part. Add more from the panel: select them, then +.");
        let was = self.was().map(str::to_owned);
        let elsewhere = |key: &str| known.is_elsewhere(key, was.as_deref().unwrap_or_default());
        let mut gone: Option<String> = None;
        let mut confirmed: Option<(String, SeenPart)> = None;
        let scroll = ScrollArea::vertical().max_height(LIST_HEIGHT_MAX);
        scroll.show(ui, |ui| {
            for key in &self.def.sheets {
                let missing = (!known.has_sheet(key)).then(|| format!("The design has no sheet {key}"));
                let why = elsewhere(key).or(missing);
                if held_row(ui, key, "sheet", why.as_deref()) {
                    gone = Some(key.clone());
                }
            }
            let mut parts: Vec<(&String, &SeenPart)> = self.def.parts.iter().collect();
            parts.sort_by(|x, y| natural_cmp(x.0, y.0));
            for (key, was) in parts {
                let now = known.part(key).map(|at| seen(known.snapshot, at));
                let missing = now.is_none().then(|| format!("The design has no part {key}"));
                let value = now.as_ref().or(Some(was)).and_then(|s| s.value.as_deref());
                let why = elsewhere(key).or(missing);
                if held_row(ui, key, value.unwrap_or("part"), why.as_deref()) {
                    gone = Some(key.clone());
                }
                if let Some(now) = now
                    && let Some(why) = other_now(was, &now)
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.badge("changed", Tone::Warn, "Check that the part still belongs here");
                        ui.label(why);
                        let keep = ActionButton::icon(
                            ph::CHECK,
                            format!("Keep {key}"),
                            "It still belongs here: the project file gets its value and footprint of now",
                        );
                        if ui.add(keep).clicked() {
                            confirmed = Some((key.clone(), now));
                        }
                    });
                }
            }
        });
        if let Some((key, now)) = confirmed {
            self.def.parts.insert(key, now);
        }
        if let Some(key) = gone {
            self.def.parts.remove(&key);
            self.def.sheets.remove(&key);
        }
    }

    /// Whether the person confirmed to delete the entry; `why_off` tells why it cannot be deleted now
    fn delete_button(&self, ui: &mut Ui, why_off: Option<&str>) -> bool {
        let name = self.was().unwrap_or_default();
        let tooltip = "Takes the block out of the project file; its parts go back to the blocks found by themselves";
        let button = ConfirmButton::new("delete block", "Delete…", tooltip)
            .question(format!(
                "Delete {name}? The project file loses what it says."
            ))
            .confirm("Delete block", tooltip)
            .disabled_because(why_off);
        ui.horizontal(|ui| button.show(ui).confirmed).inner
    }

    /// Why the block cannot be saved as it is
    fn problem(&self, known: &Known<'_>) -> Option<String> {
        let was = self.was().unwrap_or_default();
        let keys = || self.def.parts.keys().chain(&self.def.sheets);
        let is_same = |(name, def): &(String, BlockDef)| *name == self.name && *def == self.def;
        self.name_problem(known)
            .or_else(|| keys().find_map(|key| known.is_elsewhere(key, was)))
            .or_else(|| {
                let is_empty = keys().next().is_none();
                is_empty.then(|| "The block holds nothing: cancel, and select its parts".to_owned())
            })
            .or_else(|| {
                let is_same = self.given.as_ref().is_some_and(is_same);
                is_same.then(|| "Nothing is changed".to_owned())
            })
    }
}

/// A part or sheet of a block with what is wrong with it; whether a person takes it out
fn held_row(ui: &mut Ui, key: &str, about: &str, why: Option<&str>) -> bool {
    ui.horizontal_wrapped(|ui| {
        let out = ActionButton::icon(
            ph::X,
            format!("Take {key} out"),
            "The block no longer names it",
        );
        let is_out = ui.add(out).clicked();
        ui.label(key);
        ui.muted_label(about);
        if let Some(why) = why {
            ui.badge("problem", Tone::Warn, "The block cannot hold it as it is");
            ui.label(why);
        }
        is_out
    })
    .inner
}

/// How a part is another one than when it was put into the block
fn other_now(was: &SeenPart, now: &SeenPart) -> Option<String> {
    let changed = |was: &Option<String>, now: &Option<String>| {
        let was = was.as_deref()?;
        let now = now.as_deref().unwrap_or_default();
        (was != now).then(|| format!("now {now:?}, not {was:?}"))
    };
    let value = changed(&was.value, &now.value);
    value.or_else(|| changed(&was.footprint, &now.footprint))
}
