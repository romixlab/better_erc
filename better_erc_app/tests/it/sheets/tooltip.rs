//! What the pointer is on: lit over the sheet, and in words.

use super::{App, PARTS, canvas, drawing, drawn, page, place, sheet, texts};
use crate::support::{app, options, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc_app::views::{PartsView, SheetsView};
use egui::{Pos2, vec2};
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

const SHEET: &str = PARTS;

/// Rests the pointer at a place until the tooltip is there
fn rest(h: &mut App, at: Pos2) {
    h.hover_at(at);
    settle(h);
}

fn says(h: &App, text: &str) -> bool {
    texts(h).iter().any(|t| t == text)
}

#[test]
fn the_pointer_on_a_part_lights_and_names_it_without_drawing_the_sheet_again() {
    let mut h = page(schematic(PARTS));
    let sheet = drawn(&mut h, "sheet");
    assert_eq!(drawn(&mut h, "hover"), 0, "the pointer is on nothing");
    assert!(!says(&h, "R501"));

    let at = place(&h, SHEET, (ItemKind::Body, "R501"));
    rest(&mut h, at);
    assert!(says(&h, "R501") && says(&h, "Part"), "{:?}", texts(&h));
    let hover = drawn(&mut h, "hover");
    assert!(hover > 0);
    assert_eq!(drawn(&mut h, "sheet"), sheet);

    // Still on the part, away from its texts
    rest(&mut h, at - vec2(1.0, 0.0));
    assert_eq!(drawn(&mut h, "hover"), hover);

    let corner = canvas(&h, SHEET).left_bottom() + vec2(3.0, -3.0);
    rest(&mut h, corner);
    assert!(!says(&h, "R501"), "{:?}", texts(&h));
    let lit = h.state().session().focus().hover;
    assert!(lit.is_empty(), "{lit:?}");
    assert_eq!(drawn(&mut h, "sheet"), sheet);
}

#[test]
fn a_drag_closes_the_tooltip() {
    let mut h = page(schematic(PARTS));
    let at = place(&h, SHEET, (ItemKind::Body, "R501"));
    rest(&mut h, at);
    assert!(says(&h, "R501"), "{:?}", texts(&h));
    h.drag_at(at);
    // The sheet moves along, so the pointer stays on the part
    rest(&mut h, at + vec2(0.0, 40.0));
    let on = place(&h, SHEET, (ItemKind::Body, "R501"));
    assert!(on.distance(at + vec2(0.0, 40.0)) < 2.0, "{on:?}");
    assert!(!says(&h, "R501"), "{:?}", texts(&h));
}

#[test]
fn a_part_that_is_off_or_in_doubt_says_why() {
    // +1V8, which R3 is on, waits for an enable loop that never starts
    const LOOPS: &str = "seq-2_enable_loops";
    let is_said = |h: &App| {
        let texts = texts(h);
        let mut lines = texts.iter().filter(|t| t.starts_with("Off: "));
        lines.any(|t| t.ends_with("which is off"))
    };
    let mut h = page(schematic(LOOPS));
    assert!(!is_said(&h), "only the tooltip says it");
    let at = place(&h, LOOPS, (ItemKind::Body, "R3"));
    rest(&mut h, at);
    assert!(says(&h, "R3") && is_said(&h), "{:?}", texts(&h));

    // Nothing in this design feeds VCC_3V3
    let mut h = page(schematic(PARTS));
    let why = "berc cannot tell whether it is on: no source is known to feed it";
    assert!(!says(&h, why), "only the tooltip says it");
    let at = place(&h, SHEET, (ItemKind::Body, "R501"));
    rest(&mut h, at);
    assert!(says(&h, "R501") && says(&h, why), "{:?}", texts(&h));
}

#[test]
fn a_part_with_its_supply_says_no_reason() {
    let sensors = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
    let mut h = sheet(sensors, "Sensors");
    let before = texts(&h);
    let at = place(&h, "Sensors", (ItemKind::Body, "R4"));
    rest(&mut h, at);
    let mut said = texts(&h);
    said.retain(|t| !before.contains(t));
    said.sort();
    assert_eq!(said, ["Part", "R4"]);
}

#[test]
fn the_pointer_on_a_label_names_the_net() {
    let mut h = page(schematic(PARTS));
    let drawing = drawing(&h, SHEET);
    let mut items = drawing.items().iter();
    let label = items.find(|i| i.kind == ItemKind::Label && !i.items.is_empty());
    let net = label.expect("a label on a net").name.as_str();
    let at = place(&h, SHEET, (ItemKind::Label, net));
    rest(&mut h, at);
    assert!(says(&h, net) && says(&h, "Net"), "{:?}", texts(&h));
}

fn parts_beside_the_sheet() -> Layout {
    Layout::Horizontal(vec![
        (0.5, Layout::Widget(Box::<PartsView>::default())),
        (0.5, Layout::Widget(Box::<SheetsView>::default())),
    ])
}

#[test]
fn the_pointer_on_a_part_in_another_view_lights_it_on_the_sheet() {
    let mut h = app(options(vec![schematic(PARTS)], parts_beside_the_sheet));
    let sheet = drawn(&mut h, "sheet");
    assert!(sheet > 0, "the sheet shows beside the parts");
    assert_eq!(drawn(&mut h, "hover"), 0, "the pointer is on nothing");
    h.get_by_label("R501").hover();
    settle(&mut h);
    assert!(drawn(&mut h, "hover") > 0);
    assert_eq!(drawn(&mut h, "sheet"), sheet);
}
