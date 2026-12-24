//! The tree, the sheet it opens, and a design without drawings.

use super::{REPEATED, open, page, sheet};
use crate::support::schematic;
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

#[test]
fn a_design_without_drawings_says_so() {
    let netlist = "../erc_kicad/tests/fixtures/hierarchy.kicad10.net";
    let h = page(Path::new(env!("CARGO_MANIFEST_DIR")).join(netlist));
    h.get_by_label("There is no drawing to show");
}
