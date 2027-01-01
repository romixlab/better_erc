//! Go back and Go forward over the sheets, each with what was selected and how it was looked at.

use super::{App, REPEATED, click, open, place, selected, sheet, zoom};
use crate::history::click_with;
use crate::support::settle;
use better_erc::analysis::scene::ItemKind;
use better_erc_app::session::Request;
use egui::{Event, PointerButton, vec2};
use egui_kittest::kittest::Queryable;

const FIRST: &str = "Clamp A";
const SECOND: &str = "Clamp B";
const PART: (ItemKind, &str) = (ItemKind::Field, "R501");

fn back(h: &mut App) {
    click_with(h, PointerButton::Extra1);
}

fn forward(h: &mut App) {
    click_with(h, PointerButton::Extra2);
}

fn zoom_in(h: &mut App) {
    h.event(Event::PointerMoved(place(h, FIRST, PART)));
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, 50.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    settle(h);
}

#[test]
fn a_step_leads_to_the_sheet_before_and_after() {
    let mut h = sheet(REPEATED, FIRST);
    open(&mut h, SECOND);
    back(&mut h);
    h.get_by_label(&format!("Sheet {FIRST}"));
    forward(&mut h);
    h.get_by_label(&format!("Sheet {SECOND}"));
}

#[test]
fn a_sheet_comes_back_as_it_was_looked_at() {
    let mut h = sheet(REPEATED, FIRST);
    zoom_in(&mut h);
    let (left, was) = (zoom(&h), place(&h, FIRST, PART));
    open(&mut h, SECOND);
    open(&mut h, FIRST);
    h.get_by_label("Fit").click();
    settle(&mut h);
    assert!(zoom(&h) < left);
    // Neither the zoom nor the fit is a step
    back(&mut h);
    h.get_by_label(&format!("Sheet {SECOND}"));
    back(&mut h);
    h.get_by_label(&format!("Sheet {FIRST}"));
    assert_eq!(zoom(&h), left);
    assert_eq!(place(&h, FIRST, PART), was);
}

/// A selection opens its sheet when another page makes it, but not when the history brings it back
#[test]
fn a_sheet_without_the_selection_stays_when_it_comes_back() {
    let mut h = sheet(REPEATED, FIRST);
    let at = place(&h, FIRST, PART);
    click(&mut h, at);
    settle(&mut h);
    let part = selected(&h);
    assert!(!part.is_empty());
    open(&mut h, SECOND);
    let session = h.state().session().clone();
    session.apply([Request::Select(Vec::new())]);
    settle(&mut h);

    back(&mut h);
    h.get_by_label(&format!("Sheet {SECOND}"));
    assert_eq!(selected(&h), part);
    back(&mut h);
    h.get_by_label(&format!("Sheet {FIRST}"));
    assert_eq!(selected(&h), part);
    back(&mut h);
    h.get_by_label(&format!("Sheet {FIRST}"));
    assert!(selected(&h).is_empty());
    for _ in 0..3 {
        forward(&mut h);
    }
    h.get_by_label(&format!("Sheet {SECOND}"));
    assert!(selected(&h).is_empty(), "every later step is still there");
}

/// The sheet that opens for a selection is no step of its own
#[test]
fn a_selection_and_the_sheet_it_opens_are_one_step() {
    let mut h = sheet(REPEATED, FIRST);
    let at = place(&h, FIRST, PART);
    click(&mut h, at);
    settle(&mut h);
    let session = h.state().session().clone();
    let part: Vec<_> = session.focus().selection.iter().cloned().collect();
    session.apply([Request::Select(Vec::new())]);
    settle(&mut h);
    open(&mut h, SECOND);
    session.apply([Request::Select(part)]);
    settle(&mut h);
    h.get_by_label(&format!("Sheet {FIRST}"));
    back(&mut h);
    h.get_by_label(&format!("Sheet {SECOND}"));
    assert!(selected(&h).is_empty());
}
