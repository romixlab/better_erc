//! The tree, the sheet it opens, and a design without drawings.

use super::{REPEATED, click, open, page, place, selected, sheet};
use crate::support::{schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc_app::session::Request;
use egui_kittest::kittest::Queryable;
use std::path::Path;

#[test]
fn the_page_shows_the_root_sheet_and_the_tree() {
    let mut h = page(schematic(REPEATED));
    for name in ["Switch A", "Ladder B", "Clamp B"] {
        assert!(h.query_all_by_label(name).next().is_some(), "no {name}");
    }
    h.snapshot("sheets");
}

/// The parts of the second place have references of their own: the picture shows R601
#[test]
fn a_click_in_the_tree_shows_that_place_of_the_file() {
    let mut h = sheet(REPEATED, "Clamp A");
    h.get_by_label("Sheet Clamp A");
    open(&mut h, "Clamp B");
    h.get_by_label("Sheet Clamp B");
    h.snapshot("sheets_second_place");
}

#[test]
fn a_sheet_shows_in_the_light_theme() {
    let mut h = page(schematic(REPEATED));
    h.ctx.set_theme(egui::Theme::Light);
    open(&mut h, "Clamp A");
    h.snapshot("sheets_light");
}

/// Selects a part as another page does it
fn select_elsewhere(h: &mut super::App, part: &str) {
    let session = h.state().session().clone();
    let on = session.workspace().select(&session.focus().scope);
    let parts = on.parts();
    let found = parts.iter().find(|p| p.part.name == part);
    let item = found
        .unwrap_or_else(|| panic!("no {part}"))
        .part
        .item
        .clone();
    session.apply([Request::Select(vec![item])]);
    settle(h);
}

#[test]
fn a_selection_made_elsewhere_opens_its_sheet_once() {
    let mut h = sheet(REPEATED, "Clamp A");
    select_elsewhere(&mut h, "R601");
    h.get_by_label("Sheet Clamp B");
    // The selection stays, and so does the sheet chosen after it
    open(&mut h, "Clamp A");
    h.get_by_label("Sheet Clamp A");
    assert!(selected(&h)[0].ends_with("/R601"));
    // The same part selected again is a new wish to see it
    select_elsewhere(&mut h, "R601");
    h.get_by_label("Sheet Clamp B");
}

/// The sheet symbol stands for a sheet that is not the shown one
#[test]
fn a_click_on_a_sheet_symbol_stays_on_the_sheet() {
    let root = "draw-57_repeated_circuit";
    let mut h = page(schematic(REPEATED));
    let at = place(&h, root, (ItemKind::Sheet, "Clamp B"));
    click(&mut h, at);
    settle(&mut h);
    assert_eq!(selected(&h).len(), 1);
    h.get_by_label(&format!("Sheet {root}"));
}

#[test]
fn a_design_without_drawings_says_so() {
    let netlist = "../erc_kicad/tests/fixtures/hierarchy.kicad10.net";
    let h = page(Path::new(env!("CARGO_MANIFEST_DIR")).join(netlist));
    h.get_by_label("There is no drawing to show");
}
