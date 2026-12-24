//! What changed since the revision chosen on the Compare page, on the sheet and in the tree (VIEW-56).

use super::{App, REPEATED, canvas, drawn, open, page, place, rest, texts};
use crate::support::{app, copy, options, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc::diff::revision::Revision;
use better_erc_app::session::Request;
use better_erc_app::views::{CompareView, SheetsView};
use egui::{Pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use paint_list::kurbo::Point;
use std::path::{Path, PathBuf};
use ve_app::Layout;

/// One sheet with labels at the pins and no wires
const BUS: &str = "i2c-11_device_off_on_live_bus";
const SWITCH: &str = "Changes";
/// The wire from the sheet pin IN of Clamp B to its label
const WIRE: &str = "(wire (pts (xy 203.2 106.68) (xy 190.5 106.68))";

/// Changes the text of a sheet file; each place is there `count` times
fn edit(path: &Path, edits: &[(&str, &str, usize)]) {
    let mut text = std::fs::read_to_string(path).unwrap();
    for (from, to, count) in edits {
        assert_eq!(text.matches(from).count(), *count, "{from}");
        text = text.replace(from, to);
    }
    std::fs::write(path, text).unwrap();
}

/// Cuts the text from `from` to just before the next `to`
fn cut(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    let start = text.find(from).unwrap();
    let end = start + from.len() + text[start + from.len()..].find(to).unwrap();
    std::fs::write(path, [&text[..start], &text[end..]].concat()).unwrap();
}

/// R2 with another value, and the label at pin 2 of R4 with another name
fn edited(scratch: &str) -> PathBuf {
    let path = copy(BUS, scratch, "");
    let value = |v: &str| format!(r#"(property "Value" "{v}" (at 102.35 122.92 0)"#);
    let label = |l: &str| format!(r#"(label "{l}" (at 203.2 125.73 0)"#);
    let edits = [
        (&*value("4.7k"), &*value("10k"), 1),
        (&*label("B_SDA"), &*label("C_SDA"), 1),
    ];
    edit(&path, &edits);
    path
}

fn compare_with(h: &mut App, old: PathBuf) {
    let session = h.state().session().clone();
    let project = session.focus().scope.project().unwrap().clone();
    session.apply([Request::CompareWith(project, Some(Revision::Path(old)))]);
    settle(h);
}

/// The Sheets page with the design at `now`, compared with the one at `was`
fn compared(now: PathBuf, was: PathBuf) -> App {
    let mut h = page(now);
    compare_with(&mut h, was);
    h
}

/// The middle of a place in the drawing on the screen, millimetres
fn at(h: &App, x: f64, y: f64) -> Pos2 {
    let sight = paint_canvas::last_sight(&h.ctx).expect("a sheet was drawn");
    let p = Point::new(x * 1e6, y * 1e6);
    sight
        .rect_to_screen(paint_list::kurbo::Rect::from_points(p, p))
        .center()
}

/// Rests the pointer on a sheet of the tree
fn rest_on_row(h: &mut App, sheet: &str) {
    let at = h.get_by_label(sheet).rect().center();
    rest(h, at);
}

#[track_caller]
fn assert_says(h: &App, lines: &[&str]) {
    let texts = texts(h);
    for line in lines {
        assert!(texts.iter().any(|t| t == line), "no {line:?} in {texts:?}");
    }
}

/// The texts that name a change
fn named(h: &App) -> Vec<String> {
    let kinds = ["New: ", "Changed: ", "Gone: "];
    let mut texts = texts(h);
    texts.retain(|t| kinds.iter().any(|k| t.starts_with(k)));
    texts
}

fn is_off(h: &App) -> bool {
    let switch = h.get_by_label(SWITCH);
    switch.accesskit_node().is_disabled()
}

#[test]
fn a_value_and_a_net_are_marked_and_say_what_changed() {
    let mut h = compared(edited("sheets-changes-value"), schematic(BUS));
    assert!(!is_off(&h));
    assert!(drawn(&mut h, "changes") > 0);
    assert_says(&h, &["3 changes · 1"]);

    let part = place(&h, BUS, (ItemKind::Body, "R2"));
    rest(&mut h, part);
    assert_says(&h, &["Changed: R2", "Value: 4.7k to 10k"]);
    let part = place(&h, BUS, (ItemKind::Body, "R4"));
    rest(&mut h, part);
    assert_says(&h, &["Changed: R4", "Pin 2: /B_SDA to /C_SDA"]);
    let label = place(&h, BUS, (ItemKind::Label, "/C_SDA"));
    rest(&mut h, label);
    assert_says(&h, &["Changed: label C_SDA", "Name: B_SDA to C_SDA"]);

    // One that is as it was
    let part = place(&h, BUS, (ItemKind::Body, "U4"));
    rest(&mut h, part);
    assert_says(&h, &["U4"]);
    assert_eq!(named(&h), [""; 0]);
}

#[test]
fn without_a_revision_nothing_is_marked_and_the_switch_says_why() {
    let mut h = page(schematic(BUS));
    assert!(is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
    let switch = h.get_by_label(SWITCH).rect().center();
    rest(&mut h, switch);
    let why = "No revision is chosen. Choose one on the Compare page to see here what changed since then.";
    assert_says(&h, &[why]);
    assert!(!texts(&h).iter().any(|t| t.contains("change ·")));

    // The same design again has no changes either
    compare_with(&mut h, schematic(BUS));
    assert!(!is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
    assert!(!texts(&h).iter().any(|t| t.contains("changes ·")));
}

#[test]
fn the_switch_hides_the_marks_and_the_tree_keeps_the_count() {
    let mut h = compared(edited("sheets-changes-switch"), schematic(BUS));
    let sheet = drawn(&mut h, "sheet");
    h.get_by_label(SWITCH).click();
    settle(&mut h);
    let part = place(&h, BUS, (ItemKind::Body, "R2"));
    rest(&mut h, part);
    assert_says(&h, &["R2", "3 changes · 1"]);
    assert_eq!(named(&h), [""; 0]);

    h.get_by_label(SWITCH).click();
    settle(&mut h);
    rest(&mut h, part);
    assert_says(&h, &["Changed: R2"]);
    assert_eq!(drawn(&mut h, "sheet"), sheet, "the sheet itself stays");
}

#[test]
fn a_circuit_moved_with_its_connections_is_no_change() {
    let path = copy(BUS, "sheets-changes-moved", "");
    // R4 with its power symbol and its label
    edit(&path, &[("(at 203.2 1", "(at 215.9 1", 9)]);
    let mut h = compared(path, schematic(BUS));
    assert!(!is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
}

#[test]
fn a_part_that_is_gone_is_named_at_its_old_place_and_a_new_one_where_it_is() {
    let without = copy(BUS, "sheets-changes-part", "");
    let r4 = r#"	(symbol (lib_id "Device:R") (at 203.2 121.92 0)"#;
    cut(&without, r4, "	(symbol ");

    let mut h = compared(without.clone(), schematic(BUS));
    assert_says(&h, &["1 change · 1"]);
    let old = at(&h, 203.2, 121.92);
    rest(&mut h, old);
    assert_eq!(named(&h), ["Gone: R4"]);

    let mut h = compared(schematic(BUS), without);
    assert_says(&h, &["1 change · 1"]);
    let part = place(&h, BUS, (ItemKind::Body, "R4"));
    rest(&mut h, part);
    assert_eq!(named(&h), ["New: R4"]);
}

#[test]
fn a_wire_that_is_gone_is_marked_and_one_laid_another_way_is_not() {
    let without = copy(REPEATED, "sheets-changes-wire", "");
    cut(&without, WIRE, "(wire ");
    let mut h = compared(without, schematic(REPEATED));
    assert_says(&h, &["1 change · 1"]);
    let middle = at(&h, 196.85, 106.68);
    rest(&mut h, middle);
    assert_eq!(named(&h), ["Gone: wire of /CL_B_IN"]);

    let around = copy(REPEATED, "sheets-changes-rerouted", "");
    let pieces = [
        "(wire (pts (xy 203.2 106.68) (xy 196.85 106.68)) (stroke (width 0) (type default)))",
        "(wire (pts (xy 196.85 106.68) (xy 196.85 101.6)) (stroke (width 0) (type default)))",
        "(wire (pts (xy 196.85 101.6) (xy 190.5 101.6)) (stroke (width 0) (type default)))",
        "(wire (pts (xy 190.5 101.6) (xy 190.5 106.68))",
    ];
    edit(&around, &[(WIRE, &pieces.join("\n"), 1)]);
    let mut h = compared(around, schematic(REPEATED));
    assert!(!is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);
}

#[test]
fn a_change_in_one_file_counts_at_each_of_its_places_only() {
    let path = copy(REPEATED, "sheets-changes-places", "");
    let clamp = path.with_file_name("draw-57_repeated_circuit_clamp.kicad_sch");
    let value = |v: &str| format!(r#"(property "Value" "{v}" (at 43.18 52.07 0)"#);
    edit(&clamp, &[(&value("1k"), &value("2k"), 1)]);

    let mut h = compared(path, schematic(REPEATED));
    for (sheet, change) in [("Clamp A", "Changed: R501"), ("Clamp B", "Changed: R601")] {
        rest_on_row(&mut h, sheet);
        assert_eq!(named(&h), [change], "{sheet}");
    }
    rest_on_row(&mut h, "Ladder A");
    assert_says(&h, &["Ladder A"]);
    assert_eq!(named(&h), [""; 0]);
}

#[test]
fn a_sheet_that_is_gone_names_its_parts_and_a_new_one_is_new_as_a_whole() {
    let without = copy(REPEATED, "sheets-changes-sheet", "");
    cut(&without, "(sheet (at 203.2 99.06)", "(sheet_instances");

    let mut h = compared(without.clone(), schematic(REPEATED));
    assert_says(&h, &["1 change · 1"]);
    let middle = at(&h, 215.9, 106.68);
    rest(&mut h, middle);
    let parts = "With C601, C602, D601, D602, R601, R602";
    assert_says(&h, &["Gone: sheet Clamp B", parts]);

    let mut h = compared(schematic(REPEATED), without);
    let symbol = at(&h, 215.9, 106.68);
    rest(&mut h, symbol);
    assert_eq!(named(&h), ["New: sheet Clamp B"]);
    rest_on_row(&mut h, "Clamp B");
    assert_says(&h, &["New: R601", "New: C602"]);
    let all = named(&h);
    assert!(all.iter().all(|t| t.starts_with("New: ")), "{all:?}");
    rest_on_row(&mut h, "Clamp A");
    assert_eq!(named(&h), [""; 0]);
    open(&mut h, "Clamp B");
    assert!(drawn(&mut h, "changes") > 0);
}

#[test]
fn a_revision_that_cannot_be_read_says_so_over_the_sheet() {
    let missing = copy(BUS, "sheets-changes-missing", "").with_file_name("none.kicad_sch");
    let mut h = compared(schematic(BUS), missing);
    let is_told = |h: &App| {
        let mut texts = texts(h).into_iter();
        texts.any(|t| t.starts_with("What changed since ") && t.contains(" is not known. "))
    };
    assert!(is_told(&h), "{:?}", texts(&h));
    assert!(is_off(&h));
    assert_eq!(drawn(&mut h, "changes"), 0);

    compare_with(&mut h, schematic(BUS));
    assert!(!is_told(&h), "{:?}", texts(&h));
}

fn compare_beside_the_sheet() -> Layout {
    Layout::Horizontal(vec![
        (0.5, Layout::Widget(Box::<CompareView>::default())),
        (0.5, Layout::Widget(Box::<SheetsView>::default())),
    ])
}

#[test]
fn a_row_of_the_compare_page_opens_the_sheet_of_its_part() {
    let path = copy(REPEATED, "sheets-changes-row", "");
    let ladder = path.with_file_name("draw-57_repeated_circuit_ladder_a.kicad_sch");
    let value = |v: &str| format!(r#"(property "Value" "{v}" (at 43.18 52.07 0)"#);
    edit(&ladder, &[(&value("1k"), &value("2k"), 1)]);
    let mut h = app(options(vec![path], compare_beside_the_sheet));
    compare_with(&mut h, schematic(REPEATED));
    assert!(h.query_by_label("Sheet Ladder A").is_none());

    let rows = h.get_all_by_label("R301");
    let row = rows.min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()));
    row.unwrap().click();
    settle(&mut h);
    let sheet = canvas(&h, "Ladder A");
    let part = place(&h, "Ladder A", (ItemKind::Body, "R301"));
    assert!(sheet.contains(part), "{part:?} in {sheet:?}");
    rest(&mut h, part);
    assert_says(&h, &["Changed: R301", "Value: 1k to 2k"]);
    rest(&mut h, sheet.left_bottom() + vec2(3.0, -3.0));
    assert_eq!(named(&h), [""; 0]);
}
