//! Pan, zoom, fit, and what is drawn again in a frame.

use super::{App, REPEATED, canvas, click, drawn, open, place, sheet, zoom};
use crate::support::settle;
use better_erc::analysis::scene::ItemKind;
use egui::{Event, Pos2, Vec2, vec2};
use egui_kittest::kittest::Queryable;

const SHEET: &str = "Clamp A";
const PART: (ItemKind, &str) = (ItemKind::Field, "R501");

fn wheel(h: &mut App, at: Pos2, by: f32) {
    h.event(Event::PointerMoved(at));
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    settle(h);
}

fn drag(h: &mut App, from: Pos2, by: Vec2) {
    h.drag_at(from);
    h.step();
    h.hover_at(from + by);
    h.step();
    h.drop_at(from + by);
    settle(h);
}

#[test]
fn the_wheel_zooms_at_the_pointer_and_fit_shows_the_whole_sheet() {
    let mut h = sheet(REPEATED, SHEET);
    let whole = zoom(&h);
    let at = place(&h, SHEET, PART);
    wheel(&mut h, at, 50.0);
    assert!(zoom(&h) > 1.5 * whole, "{} after {whole}", zoom(&h));
    let after = place(&h, SHEET, PART);
    assert!(after.distance(at) < 0.1, "{at:?} went to {after:?}");
    h.get_by_label("Fit").click();
    settle(&mut h);
    assert_eq!(zoom(&h), whole);
}

#[test]
fn a_drag_moves_the_sheet_and_each_sheet_keeps_its_place() {
    let mut h = sheet(REPEATED, SHEET);
    let before = place(&h, SHEET, PART);
    let from = canvas(&h, SHEET).center();
    drag(&mut h, from, vec2(60.0, 40.0));
    let moved = place(&h, SHEET, PART);
    let by = moved - before;
    assert!((by - vec2(60.0, 40.0)).length() < 0.1, "{by:?}");
    open(&mut h, "Clamp B");
    open(&mut h, SHEET);
    assert_eq!(place(&h, SHEET, PART), moved);
}

#[test]
fn a_hover_and_a_selection_do_not_draw_the_sheet_again() {
    let mut h = sheet(REPEATED, SHEET);
    let before = drawn(&mut h, "sheet");
    assert!(before > 0);
    let at = place(&h, SHEET, PART);
    h.hover_at(at);
    settle(&mut h);
    assert_eq!(drawn(&mut h, "sheet"), before);
    click(&mut h, at);
    settle(&mut h);
    assert_eq!(drawn(&mut h, "sheet"), before);
    drag(&mut h, at, vec2(30.0, 0.0));
    assert!(drawn(&mut h, "sheet") > before);
}
