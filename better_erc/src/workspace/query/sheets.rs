//! The sheets view: the tree of sheets, and one sheet as drawn with the names it has in its place in the tree.
//!
//! A sheet file placed twice is one drawing and two sheets, each with its own references. A [`SheetDrawing`] is one
//! of them: the drawing of the file, shared and not copied, and beside it what differs from place to place.

use super::sheet_items::{self, Pick, Room, SheetItem};
use super::{Named, Selected, Selection};
use crate::workspace::{ItemRef, Snapshot};
use erc_analysis::scene::ItemKind;
use erc_kicad::wks::{SheetPage, lay, title_block};
use erc_model::drawing_sheet::LaidSheet;
use erc_model::geometry::{DrawnField, DrawnSymbol, SheetGeometry};
use erc_model::{
    Board, BoardId, Design, PartId, PinId, Pt, SheetId, Subject, UnitPlacement, natural_cmp,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// The field whose text differs between the places of one sheet file
const REFERENCE: &str = "Reference";

/// The sheets of one board
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetTree {
    /// `main`, by its board
    pub board: Named,
    /// A sheet stands before those in it, which come by page
    pub sheets: Vec<SheetRow>,
}

/// A sheet in the tree
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetRow {
    /// By its name in the parent (`MCU`); the root by its board's name
    pub sheet: Named,
    /// The sheet it is in
    pub parent: Option<ItemRef>,
    /// How many sheets it is in, one in the other
    pub depth: usize,
    /// The page number shown in KiCad
    pub page: Option<String>,
    /// The sheet file, relative to the project directory
    pub file: String,
    /// Whether the design has its drawing: a netlist and a PDF have none
    pub is_drawn: bool,
}

/// One sheet as drawn
#[derive(Clone, Debug)]
pub struct SheetDrawing {
    pub sheet: Named,
    design: Arc<Design>,
    board: BoardId,
    id: SheetId,
    /// The place of its file among the board's drawings
    drawing: usize,
    /// By symbol of the drawing
    symbols: Vec<SymbolOf>,
    items: Vec<SheetItem>,
    rooms: Vec<Room>,
}

/// What a drawn symbol is in this place of its sheet file
#[derive(Clone, Debug, Default, PartialEq)]
struct SymbolOf {
    /// The part's own reference; `None` for a power symbol and for one that is no part
    reference: Option<String>,
    /// Whether the checked variant leaves it out
    is_left_out: bool,
}

impl Selection {
    /// The sheets of the selected boards, as a tree each
    pub fn sheets(&self) -> Vec<SheetTree> {
        let projects = self.projects.iter();
        projects
            .flat_map(|s| s.boards.iter().map(|b| s.sheet_tree(*b)))
            .collect()
    }

    /// A sheet as drawn; `None` for an item that is no sheet of a selected board, and for a sheet without a drawing
    pub fn sheet(&self, item: &ItemRef) -> Option<SheetDrawing> {
        let (selected, Subject::Sheet(board, sheet)) = self.find(item)? else {
            return None;
        };
        let drawing = selected.sheet_drawn((board, sheet))?;
        Some(SheetDrawing::clone(&drawing))
    }

    /// The sheets that show one of `items`, each once: those of a part's units, of a net's pins and labels, a
    /// sheet itself, and the one a drawn thing is on
    pub fn sheets_showing(&self, items: &[ItemRef]) -> Vec<ItemRef> {
        let mut out: Vec<ItemRef> = Vec::new();
        let found = |i| self.find(i).or_else(|| self.sheet_of_drawn(i));
        for (selected, subject) in items.iter().filter_map(found) {
            let board = subject.board();
            let sheets = sheets_of(selected.snapshot.design.board(board), subject);
            let sheets = sheets.into_iter().map(|s| Subject::Sheet(board, s));
            for sheet in sheets.filter_map(|s| selected.snapshot.item(s)) {
                if !out.contains(&sheet) {
                    out.push(sheet);
                }
            }
        }
        out
    }
}

/// The sheets an item of a board is drawn on
fn sheets_of(b: &Board, subject: Subject) -> BTreeSet<SheetId> {
    match subject {
        Subject::Sheet(_, sheet) => [sheet].into(),
        Subject::Pin(_, pin) => sheets_of_pin(b, pin),
        Subject::Part(_, part) => {
            let part = b.part(part);
            let units = part.units.iter().map(|u| u.sheet);
            units.chain([part.sheet]).collect()
        }
        Subject::Net(_, net) => {
            let net = b.net(net);
            let labels = net.labels.iter().map(|l| b.label(*l).sheet);
            // A hidden pin joins the net and shows nothing of it
            let shown = net.pins.iter().filter(|p| !b.pin(**p).hidden);
            shown
                .flat_map(|p| sheets_of_pin(b, *p))
                .chain(labels)
                .collect()
        }
        Subject::Label(_, label) => [b.label(label).sheet].into(),
        _ => BTreeSet::new(),
    }
}

/// The sheets of the units a pin is drawn at: several for one common to all units. Without a drawing that of its unit.
pub(super) fn sheets_of_pin(b: &Board, id: PinId) -> BTreeSet<SheetId> {
    let pin = b.pin(id);
    let part = b.part(pin.part);
    let is_at = |u: &&UnitPlacement| {
        let sheets = b.geometry.as_ref().map(|g| &g.sheets);
        let drawing = sheets.zip(drawing_of(b, u.sheet)).map(|(s, i)| &s[i]);
        let mut symbols = drawing.into_iter().flat_map(|d| &d.symbols);
        let symbol = symbols.find(|s| s.uuid == u.uuid);
        symbol.is_some_and(|s| s.pins.iter().any(|p| p.numbers().contains(&pin.number)))
    };
    let drawn: BTreeSet<SheetId> = part.units.iter().filter(is_at).map(|u| u.sheet).collect();
    if !drawn.is_empty() {
        return drawn;
    }
    let unit = part.units.iter().find(|u| u.unit == pin.unit);
    [unit.map_or(part.sheet, |u| u.sheet)].into()
}

/// The sheets of a snapshot that were asked for, each worked out once: the page of a sheet and the details of what is
/// clicked on it have the same one
#[derive(Clone, Debug, Default)]
pub(in crate::workspace) struct Drawings(Arc<Mutex<DrawnSheets>>);

type DrawnSheets = BTreeMap<(BoardId, SheetId), Arc<SheetDrawing>>;

impl Selected {
    /// A sheet as drawn, `None` without a drawing
    pub(super) fn sheet_drawn(&self, id: (BoardId, SheetId)) -> Option<Arc<SheetDrawing>> {
        let kept = || {
            let drawings = &self.snapshot.drawings.0;
            drawings
                .lock()
                .expect("no reader panics with the lock held")
        };
        if let Some(drawing) = kept().get(&id) {
            return Some(Arc::clone(drawing));
        }
        // Without the lock, so that other sheets do not wait
        let drawing = Arc::new(SheetDrawing::of(self, id)?);
        Some(Arc::clone(kept().entry(id).or_insert(drawing)))
    }

    fn sheet_tree(&self, board: BoardId) -> SheetTree {
        let b = self.snapshot.design.board(board);
        let mut inside: BTreeMap<Option<SheetId>, Vec<SheetId>> = BTreeMap::new();
        for (i, sheet) in b.sheets.iter().enumerate() {
            let of = inside.entry(sheet.parent).or_default();
            of.push(SheetId::from_index(i));
        }
        for siblings in inside.values_mut() {
            siblings.sort_by(|x, y| in_order(b, *x, *y));
        }
        let mut sheets = Vec::with_capacity(b.sheets.len());
        // Taken from the end, so what comes first goes on last
        let mut open: Vec<(SheetId, usize)> = Vec::new();
        let mut enter = |parent: Option<SheetId>, depth, open: &mut Vec<(SheetId, usize)>| {
            let children = inside.remove(&parent).unwrap_or_default();
            open.extend(children.into_iter().rev().map(|c| (c, depth)));
        };
        enter(None, 0, &mut open);
        while let Some((id, depth)) = open.pop() {
            sheets.push(self.sheet_row((board, id), depth));
            enter(Some(id), depth + 1, &mut open);
        }
        SheetTree {
            board: self.item_named(Subject::Board(board), &b.name),
            sheets,
        }
    }

    fn sheet_row(&self, (board, id): (BoardId, SheetId), depth: usize) -> SheetRow {
        let b = self.snapshot.design.board(board);
        let sheet = b.sheet(id);
        SheetRow {
            sheet: self.sheet_named((board, id)),
            parent: sheet
                .parent
                .and_then(|p| self.snapshot.item(Subject::Sheet(board, p))),
            depth,
            page: sheet.page.clone(),
            file: sheet.file.clone(),
            is_drawn: drawing_of(b, id).is_some(),
        }
    }

    pub(super) fn sheet_named(&self, (board, id): (BoardId, SheetId)) -> Named {
        let b = self.snapshot.design.board(board);
        let sheet = b.sheet(id);
        let name = match sheet.name.as_str() {
            "" => &b.name,
            name => name,
        };
        self.item_named(Subject::Sheet(board, id), name)
    }

    pub(super) fn item_named(&self, subject: Subject, name: &str) -> Named {
        Named {
            item: self
                .snapshot
                .item(subject)
                .expect("the subject is of the snapshot's design"),
            name: name.to_owned(),
        }
    }
}

/// By page, those without one last, then by name
fn in_order(b: &Board, x: SheetId, y: SheetId) -> std::cmp::Ordering {
    let (x, y) = (b.sheet(x), b.sheet(y));
    let page = |s: &erc_model::Sheet| s.page.clone().unwrap_or_default();
    x.page
        .is_none()
        .cmp(&y.page.is_none())
        .then_with(|| natural_cmp(&page(x), &page(y)))
        .then_with(|| natural_cmp(&x.name, &y.name))
}

/// The page number that KiCad prints: a root without one of its own is page 1. Empty for another sheet without one.
fn page_number(sheet: &erc_model::Sheet) -> &str {
    let of_root = if sheet.parent.is_none() { "1" } else { "" };
    sheet.page.as_deref().unwrap_or(of_root)
}

/// The place of a sheet's file among the board's drawings
pub(super) fn drawing_of(b: &Board, sheet: SheetId) -> Option<usize> {
    let drawings = &b.geometry.as_ref()?.sheets;
    let file = &b.sheet(sheet).file;
    drawings.iter().position(|d| d.file == *file)
}

/// What the drawing sheet of a page says of its place in the tree
pub(super) fn page_of(b: &Board, id: SheetId, geometry: &SheetGeometry, today: &str) -> SheetPage {
    let sheet = b.sheet(id);
    let sheets = || (0..b.sheets.len()).map(SheetId::from_index);
    let number = |id: SheetId| page_number(b.sheet(id));
    let numbered = sheets().filter(|id| !number(*id).is_empty());
    let first = numbered.min_by(|x, y| natural_cmp(number(*x), number(*y)));
    let variables = b.settings.text_vars.iter();
    let variables = variables.filter_map(|v| Some((v.key.clone(), v.value.get()?.clone())));
    SheetPage {
        paper_size: geometry.paper_size,
        paper: geometry.paper.clone(),
        number: number(id).to_owned(),
        count: b.sheets.len(),
        is_first: first == Some(id),
        name: sheet.name.clone(),
        path: path_of(b, id),
        file: sheet.file.clone(),
        title_block: geometry.title_block.clone(),
        tool: tool_of(b),
        today: today.to_owned(),
        variables: variables.collect(),
    }
}

/// The path KiCad shows for a sheet: `/` for the root, `/MCU/Clock/` further in
fn path_of(b: &Board, sheet: SheetId) -> String {
    let up = std::iter::successors(Some(sheet), |s| b.sheet(*s).parent);
    let mut names: Vec<&str> = up.map(|s| b.sheet(s).name.as_str()).collect();
    // The root is the first `/`
    names.pop();
    let names = names.iter().rev().map(|name| format!("{name}/"));
    std::iter::once("/".to_owned()).chain(names).collect()
}

/// The program that wrote a board, as KiCad fills in `${KICAD_VERSION}`; empty for another program
fn tool_of(b: &Board) -> String {
    match &b.source.version {
        Some(version) if b.source.tool == "kicad" => format!("KiCad E.D.A. {version}"),
        _ => String::new(),
    }
}

/// The parts with a unit on a sheet, by the UUID of the unit's symbol
pub(super) fn parts_on(b: &Board, sheet: SheetId) -> BTreeMap<&str, PartId> {
    let placed = b.parts.iter().enumerate().flat_map(|(i, part)| {
        let here = part.units.iter().filter(move |u| u.sheet == sheet);
        here.map(move |u| (u.uuid.as_str(), PartId::from_index(i)))
    });
    placed.collect()
}

/// Whether a kind is none that the checks place their findings at
fn is_beside_scene(kind: ItemKind) -> bool {
    matches!(
        kind,
        ItemKind::Junction | ItemKind::NoConnect | ItemKind::Graphic | ItemKind::Title
    )
}

impl SheetDrawing {
    fn of(selected: &Selected, (board, sheet): (BoardId, SheetId)) -> Option<SheetDrawing> {
        let design = selected.snapshot.design.clone();
        let b = design.board(board);
        let drawing = drawing_of(b, sheet)?;
        let geometry = &b.geometry.as_ref()?.sheets[drawing];
        let parts = parts_on(b, sheet);
        let circuit = selected.snapshot.circuit(board);
        let symbol = |s: &DrawnSymbol| {
            let Some(part) = parts.get(s.uuid.as_str()) else {
                return SymbolOf::default();
            };
            let fitted = circuit.and_then(|c| Some(c.view().fitted(c.part(board, *part)?)));
            SymbolOf {
                reference: Some(b.part(*part).designator.clone()),
                is_left_out: fitted == Some(false),
            }
        };
        let symbols = geometry.symbols.iter().map(symbol).collect();
        let mut on = SheetDrawing {
            rooms: Vec::new(),
            items: Vec::new(),
            sheet: selected.sheet_named((board, sheet)),
            board,
            id: sheet,
            drawing,
            symbols,
            design: design.clone(),
        };
        // The box is the template's, which is laid out for the page the drawing is on. It is the same on every day.
        let template = geometry.template.as_ref();
        let title = template.and_then(|t| title_block(&t.sheet, &on.page("")));
        on.items = sheet_items::of(selected, (board, sheet), (geometry, title));
        on.rooms = sheet_items::rooms(&on.items);
        Some(on)
    }

    /// Whether it was drawn from this snapshot, not from an earlier one
    pub fn is_of(&self, snapshot: &Snapshot) -> bool {
        Arc::ptr_eq(&self.design, &snapshot.design)
    }

    /// The drawing of its file, with the references of the file's first place: [`SheetDrawing::field_text`] has those
    /// of this one
    pub fn geometry(&self) -> &SheetGeometry {
        let geometry = self.design.board(self.board).geometry.as_ref();
        let geometry = geometry.expect("a drawing is only made of a board with geometry");
        &geometry.sheets[self.drawing]
    }

    /// The drawing sheet around it: the frame, the title block and its pictures, laid out for this page. Empty for a
    /// source that has none. `today` is what a template shows as the current date (`2026-12-25`).
    pub fn drawing_sheet(&self, today: &str) -> LaidSheet {
        let geometry = self.geometry();
        let template = geometry.template.as_ref();
        template
            .map(|template| lay(template, &self.page(today)))
            .unwrap_or_default()
    }

    /// What its drawing sheet says of this place in the tree
    fn page(&self, today: &str) -> SheetPage {
        let board = self.design.board(self.board);
        page_of(board, self.id, self.geometry(), today)
    }

    /// What can be pointed at, the smallest first
    pub fn items(&self) -> &[SheetItem] {
        &self.items
    }

    /// The item of the circuit or the text at a point: the smallest of `candidates`, places in [`SheetDrawing::items`], no further away than
    /// `reach` nanometres
    pub fn hit(
        &self,
        candidates: impl IntoIterator<Item = usize>,
        at: Pt,
        reach: i64,
    ) -> Option<usize> {
        let touched = candidates
            .into_iter()
            .filter(|i| !is_beside_scene(self.items[*i].kind))
            .filter(|i| self.items[*i].touches(at, reach));
        touched.min()
    }

    /// What a click at a point takes: the first click the first of them, each further
    /// click the next. What the point is on comes before what is only near, which is the nearest of `candidates` no
    /// further away than `reach` nanometres. [`SheetDrawing::hit`] is the smallest there, without regard to that.
    pub fn pile(
        &self,
        candidates: impl IntoIterator<Item = usize>,
        at: Pt,
        reach: i64,
    ) -> Vec<Pick> {
        sheet_items::pile((&self.items, &self.rooms), candidates, (at, reach))
    }

    /// The symbols without a body, with the room each takes
    pub fn rooms(&self) -> &[Room] {
        &self.rooms
    }

    /// The text of a field of symbol `symbol`, a reference as it is on this sheet
    pub fn field_text(&self, symbol: usize, field: &DrawnField) -> String {
        let text = &field.text.text;
        let drawn = &self.geometry().symbols[symbol].reference;
        match &self.symbols[symbol].reference {
            Some(own) if field.name == REFERENCE && own != drawn => match drawn.is_empty() {
                true => own.clone(),
                // The unit's letter and the field's name around it stay
                false => text.replacen(drawn.as_str(), own, 1),
            },
            _ => text.clone(),
        }
    }

    /// As [`SheetDrawing::field_text`], with the markup of the file (`~{RESET}`) where it has any
    pub fn field_markup(&self, symbol: usize, field: &DrawnField) -> String {
        let text = self.field_text(symbol, field);
        match field.text.markup.is_empty() || text != field.text.text {
            true => text,
            false => field.text.markup.clone(),
        }
    }

    /// Whether the checked variant leaves the part of symbol `symbol` out
    pub fn is_left_out(&self, symbol: usize) -> bool {
        self.symbols[symbol].is_left_out
    }
}
