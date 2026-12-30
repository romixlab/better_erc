//! The Sheets page on the test schematics: a file for each thing it does. This one has what they share.

mod boards;
mod canvas;
mod changes;
mod details;
mod drawn;
mod editing;
mod findings;
mod follow;
mod glow;
mod history;
mod net;
mod page;
mod power;
mod reveal;
mod select;
mod tooltip;
mod tree_marks;

use crate::support::{app, options, painted, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc::model::geometry::Rect;
use better_erc::workspace::query::SheetDrawing;
use better_erc_app::BetterErcApp;
use better_erc_app::views::SheetsView;
use egui::{Pos2, Rect as Frame};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use paint_list::kurbo::{Point, Rect as World};
use std::path::PathBuf;
use ve_app::Layout;

/// A root with six sheets, `Clamp A` and `Clamp B` of one file
const REPEATED: &str = "draw-57_repeated_circuit/draw-57_repeated_circuit";

/// One sheet with parts of many shapes
const PARTS: &str = "i2c-2_multiple_pull_ups";

type App = Harness<'static, BetterErcApp>;

fn sheets_view() -> Layout {
    Layout::tabs_of(vec![Box::<SheetsView>::default()])
}

/// The Sheets page with its panel
fn page(path: PathBuf) -> App {
    let mut options = options(vec![path], sheets_view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    // Dots that move would be somewhere else in each picture
    glow::set_flow(&h, false);
    h.get_by_label("Sheets").click();
    settle(&mut h);
    h
}

/// The page with a sheet of a test schematic open, by its name in the tree
fn sheet(design: &str, name: &str) -> App {
    let mut h = page(schematic(design));
    // The root is open already, and its project has the same name in the panel
    if h.query_by_label(&format!("Sheet {name}")).is_none() {
        open(&mut h, name);
    }
    h
}

/// Shows a sheet by a click in the tree
fn open(h: &mut App, name: &str) {
    h.get_by_label(name).click();
    settle(h);
}

/// The canvas on the screen; it has the sheet's name
fn canvas(h: &App, sheet: &str) -> Frame {
    h.get_by_label(&format!("Sheet {sheet}")).rect()
}

/// The drawing of a sheet by its name
fn drawing(h: &App, sheet: &str) -> SheetDrawing {
    let session = h.state().session();
    let on = session.workspace().select(&session.focus().scope);
    let trees = on.sheets();
    let rows = trees.iter().flat_map(|t| &t.sheets);
    let mut found = rows.filter(|r| r.sheet.name == sheet);
    let row = found.next().unwrap_or_else(|| panic!("no sheet {sheet}"));
    on.sheet(&row.sheet.item).expect("the sheet has a drawing")
}

/// The box of an item on a sheet, nanometres: the body of `R501`, the wire of `GND`
fn item(h: &App, sheet: &str, (kind, name): (ItemKind, &str)) -> Rect {
    let drawing = drawing(h, sheet);
    let mut items = drawing.items().iter();
    let found = items.find(|i| i.kind == kind && i.name == name);
    found.unwrap_or_else(|| panic!("no {kind:?} {name}")).rect
}

/// Where an item is on the screen in the last frame
fn on_screen(h: &App, sheet: &str, what: (ItemKind, &str)) -> Frame {
    let r = item(h, sheet, what);
    let at = |p: better_erc::model::Pt| Point::new(p.x as f64, p.y as f64);
    let sight = paint_canvas::last_sight(&h.ctx).expect("a sheet was drawn");
    sight.rect_to_screen(World::from_points(at(r.min), at(r.max)))
}

/// The middle of an item on the screen
fn place(h: &App, sheet: &str, what: (ItemKind, &str)) -> Pos2 {
    on_screen(h, sheet, what).center()
}

/// The names of the selected items, sorted
fn selected(h: &App) -> Vec<String> {
    let selection = h.state().session().focus().selection;
    selection.iter().map(|i| i.to_string()).collect()
}

/// How often each layer was drawn since the start, with the frame on the screen now
fn drawn(h: &mut App, layer: &str) -> u64 {
    h.render().expect("a GPU or its emulation");
    let layers = paint_canvas::drawn(&h.ctx);
    layers.get(layer).map_or(0, |d| d.count)
}

/// The texts of the page beside the sheet, whose own are in its picture
fn texts(h: &App) -> Vec<String> {
    painted(h).iter().map(|g| g.text().to_owned()).collect()
}

/// The zoom as the canvas says it, percent
fn zoom(h: &App) -> f32 {
    let texts = texts(h);
    let zoom = texts
        .iter()
        .find_map(|t| t.strip_suffix(" %")?.parse().ok());
    zoom.unwrap_or_else(|| panic!("no zoom in {texts:?}"))
}

/// Rests the pointer at a place until the tooltip is there
fn rest(h: &mut App, at: Pos2) {
    h.hover_at(at);
    settle(h);
}

/// Presses and lets go of the left button at a place
fn click(h: &mut App, at: Pos2) {
    h.drag_at(at);
    h.drop_at(at);
}
