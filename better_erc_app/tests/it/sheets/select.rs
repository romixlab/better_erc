//! The select tool: from a click on the sheet to the selection, and to its layer over the sheet.

use super::{App, PARTS, REPEATED, canvas, click, drawn, page, place, selected, sheets_view};
use crate::support::{app_sized, options, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use egui::vec2;
use egui_kittest::kittest::Queryable;

const SHEET: &str = PARTS;

#[test]
fn a_click_on_a_part_selects_it_and_draws_its_outline() {
    let mut h = page(schematic(PARTS));
    assert_eq!(drawn(&mut h, "selection"), 0, "nothing is selected");
    let at = place(&h, SHEET, (ItemKind::Body, "R501"));
    click(&mut h, at);
    settle(&mut h);
    let selection = selected(&h);
    assert!(
        selection.len() == 1 && selection[0].ends_with("/R501"),
        "{selection:?}"
    );
    assert!(drawn(&mut h, "selection") > 0);
    h.snapshot("sheets_selected");

    let corner = canvas(&h, SHEET).left_bottom() + egui::vec2(3.0, -3.0);
    click(&mut h, corner);
    settle(&mut h);
    assert_eq!(selected(&h), Vec::<String>::new());
}

#[test]
fn a_double_click_on_a_sheet_symbol_opens_it() {
    let mut h = page(schematic(REPEATED));
    // A step of the harness is longer than the time between two clicks
    h.ctx
        .options_mut(|o| o.input_options.max_double_click_delay = 2.0);
    // Long enough after the click that opened the page, else this is the third
    h.run_steps(20);
    let root = "draw-57_repeated_circuit";
    let at = place(&h, root, (ItemKind::Sheet, "Clamp B"));
    click(&mut h, at);
    h.step();
    click(&mut h, at);
    settle(&mut h);
    h.get_by_label("Sheet Clamp B");
}

/// A test schematic on a screen with two pixels to the point, in a window so small that the sheet is seen from far:
/// both ends of a resistor are within the reach of a click at its middle
fn far(design: &str) -> App {
    let mut options = options(vec![schematic(design)], sheets_view);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app_sized(options, vec2(1000.0, 560.0), 2.0);
    h.get_by_label("Sheets").click();
    settle(&mut h);
    h
}

#[test]
fn a_narrow_page_has_no_part_of_the_sheet_under_the_inspector() {
    let h = far(PARTS);
    let inspector = h.get_by_label("Inspector").rect();
    let sheet = canvas(&h, SHEET);
    assert!(sheet.right() < inspector.left(), "{sheet:?}, {inspector:?}");
}
