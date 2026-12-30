//! The boards of a design with linked boards in the tree of the sheets.

use super::{App, page};
use crate::support::{schematic, settle};
use egui::Rect;
use egui_kittest::kittest::Queryable;

const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
const HOST: &str = "i2c-1_pull_ups_on_linked_board";
/// The linked board, and the name of its only sheet
const SENSOR: &str = "sensor";

/// All that has the name of the linked board: the row over its sheets, then its sheet
fn sensor(h: &App) -> Vec<Rect> {
    let named = h.query_all_by_label(SENSOR).map(|n| n.rect());
    let mut named: Vec<Rect> = named.collect();
    named.sort_by(|a, b| a.top().total_cmp(&b.top()));
    named
}

/// Clicks the row over the sheets of the linked board
fn click_heading(h: &mut App) {
    let rows = h.get_all_by_label(SENSOR);
    let top = rows.min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
    top.unwrap().click();
    settle(h);
}

#[test]
fn a_click_on_a_board_folds_its_sheets_away() {
    let mut h = page(schematic(LINKED));
    let open = sensor(&h);
    assert_eq!(open.len(), 2, "the board and its sheet");
    click_heading(&mut h);
    assert_eq!(sensor(&h), open[..1], "the row of the board stays");
    // What the page shows has not changed
    h.get_by_label(&format!("Sheet {HOST}"));
    click_heading(&mut h);
    assert_eq!(sensor(&h), open);
}

#[test]
fn the_toolbar_names_the_board_of_the_sheet_with_its_mark() {
    let h = page(schematic(LINKED));
    h.get_by_label(&format!("Colour of board {HOST}"));
}

#[test]
fn one_board_has_no_row_of_its_own() {
    let h = page(schematic(super::PARTS));
    // The sheet in the tree and in the toolbar, and the project's tab
    assert_eq!(h.query_all_by_label_contains("Colour of board").count(), 0);
    assert_eq!(h.query_all_by_label("1 sheet").count(), 0);
}
