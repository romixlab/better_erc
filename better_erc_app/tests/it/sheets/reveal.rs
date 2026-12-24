//! What another page selected comes into view.

use super::{App, PARTS, REPEATED, canvas, click, drawing, on_screen, open, page, place};
use super::{selected, sheet, sheets_view, zoom};
use crate::support::{app, options, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc::workspace::Scope;
use better_erc_app::session::Request;
use egui::{Event, Modifiers, PointerButton, Pos2, Vec2, vec2};
use egui_kittest::kittest::Queryable;

const SHEET: &str = PARTS;
const PART: (ItemKind, &str) = (ItemKind::Body, "R501");
/// The symbols of the repeated sheets have no body
const REPEATED_PART: (ItemKind, &str) = (ItemKind::Field, "R501");

/// Selects an item of a sheet as another page does
fn select_outside(h: &mut App, sheet: &str, (kind, name): (ItemKind, &str)) {
    let drawing = drawing(h, sheet);
    let mut items = drawing.items().iter();
    let item = items.find(|i| i.kind == kind && i.name == name);
    let item = item.unwrap_or_else(|| panic!("no {kind:?} {name}"));
    let request = Request::Select(item.items.to_vec());
    h.state().session().apply([request]);
    settle(h);
}

/// Moves the sheet with the middle button, which pans with every tool
fn pan(h: &mut App, from: Pos2, by: Vec2) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Middle,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(Event::PointerMoved(from));
    h.event(button(from, true));
    h.step();
    h.event(Event::PointerMoved(from + by));
    h.step();
    h.event(button(from + by, false));
    h.event(Event::PointerGone);
    settle(h);
}

/// Moves the whole sheet off the canvas to the right
fn pan_away(h: &mut App, sheet: &str) {
    let on = canvas(h, sheet);
    let from = on.left_center() + vec2(0.1 * on.width(), 0.0);
    for _ in 0..2 {
        pan(h, from, vec2(0.8 * on.width(), 0.0));
    }
}

/// Whether all of an item is on the canvas
fn is_in_view(h: &App, sheet: &str, what: (ItemKind, &str)) -> bool {
    canvas(h, sheet).contains_rect(on_screen(h, sheet, what))
}

#[test]
fn a_part_selected_elsewhere_comes_into_view_once() {
    let mut h = page(schematic(PARTS));
    pan_away(&mut h, SHEET);
    assert!(!is_in_view(&h, SHEET, PART));
    let before = zoom(&h);
    select_outside(&mut h, SHEET, PART);
    assert!(is_in_view(&h, SHEET, PART));
    assert_eq!(zoom(&h), before, "a part that fits needs no other zoom");

    // The person can leave it again
    pan_away(&mut h, SHEET);
    assert!(!is_in_view(&h, SHEET, PART));

    // And the same part selected again brings it back
    select_outside(&mut h, SHEET, PART);
    assert!(is_in_view(&h, SHEET, PART));
}

#[test]
fn a_part_selected_again_opens_its_sheet_again() {
    let mut h = sheet(REPEATED, "Clamp B");
    for _ in 0..2 {
        select_outside(&mut h, "Clamp A", REPEATED_PART);
        h.get_by_label("Sheet Clamp A");
        open(&mut h, "Clamp B");
        h.get_by_label("Sheet Clamp B");
    }
}

/// The page shows another project when the part is selected
#[test]
fn a_part_of_another_project_opens_its_sheet_when_the_page_shows_that_project() {
    let mut h = app(options(
        vec![schematic(REPEATED), schematic(PARTS)],
        sheets_view,
    ));
    let session = h.state().session().clone();
    let projects = session.workspace().projects();
    let named = |design: &str| {
        let mut projects = projects.iter().map(|p| p.name.clone());
        let found = projects.find(|n| design.ends_with(&n.to_string()));
        Request::Scope(Scope::System(found.expect("the project is open")))
    };
    session.apply([named(REPEATED)]);
    settle(&mut h);
    let clamp = drawing(&h, "Clamp B");
    let mut fields = clamp.items().iter().filter(|i| i.kind == ItemKind::Field);
    let field = fields.find(|i| i.name == "R601");
    let part = field.expect("the sheet has R601").items.to_vec();

    session.apply([named(PARTS)]);
    settle(&mut h);
    session.apply([Request::Select(part)]);
    settle(&mut h);
    h.get_by_label(&format!("Sheet {SHEET}"));
    session.apply([named(REPEATED)]);
    settle(&mut h);
    h.get_by_label("Sheet Clamp B");
}

#[test]
fn a_part_that_is_in_view_moves_nothing() {
    let mut h = page(schematic(PARTS));
    let before = place(&h, SHEET, PART);
    select_outside(&mut h, SHEET, PART);
    assert_eq!(selected(&h).len(), 1);
    assert_eq!(place(&h, SHEET, PART), before);
}

#[test]
fn a_click_on_the_sheet_moves_nothing() {
    let mut h = page(schematic(PARTS));
    // The part hangs over the right edge: selected elsewhere it would be brought in
    let (on, at) = (canvas(&h, SHEET), place(&h, SHEET, PART));
    let edge = on.right() - 2.0;
    pan(&mut h, on.center(), vec2(0.5 * (edge - at.x), 0.0));
    let rest = edge - place(&h, SHEET, PART).x;
    pan(&mut h, on.center(), vec2(rest, 0.0));
    assert!(!is_in_view(&h, SHEET, PART));
    let before = place(&h, SHEET, PART);
    click(&mut h, before);
    settle(&mut h);
    let selection = selected(&h);
    assert!(
        selection.len() == 1 && selection[0].ends_with("/R501"),
        "{selection:?}"
    );
    assert_eq!(place(&h, SHEET, PART), before);
}

#[test]
fn a_part_on_another_sheet_is_in_view_when_its_sheet_opens() {
    const PART: (ItemKind, &str) = REPEATED_PART;
    let mut h = sheet(REPEATED, "Clamp A");
    pan_away(&mut h, "Clamp A");
    assert!(!is_in_view(&h, "Clamp A", PART));
    open(&mut h, "Clamp B");
    select_outside(&mut h, "Clamp A", PART);
    h.get_by_label("Sheet Clamp A");
    assert!(is_in_view(&h, "Clamp A", PART));
}
