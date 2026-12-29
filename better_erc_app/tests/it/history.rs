//! Go back and Go forward with the keys, the mouse and the actions.

use crate::support::{app, nets_view, options, schematic, settle};
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use better_erc_app::session::Request;
use better_erc_app::views::NetsFilter;
use egui::{Event, Key, Modifiers, PointerButton, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";
const OTHER: &str = "i2c-10_non_equal_pull_ups";
const NET: &str = "/A_SDA";

type App = Harness<'static, BetterErcApp>;

/// The app with its panels, on the Nets page after the first one
fn nets_page(paths: Vec<PathBuf>) -> App {
    let mut options = options(paths, nets_view);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num3);
    settle(&mut h);
    h
}

fn press(h: &mut App, key: Key) {
    h.key_press_modifiers(Modifiers::ALT, key);
    settle(h);
}

/// Presses a button of the mouse and lets go of it
pub fn click_with(h: &mut App, button: PointerButton) {
    let pos = pos2(650.0, 400.0);
    h.event(Event::PointerMoved(pos));
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.event(Event::PointerGone);
    settle(h);
}

fn ask(h: &mut App, request: Request) {
    h.state().session().apply([request]);
    settle(h);
}

/// The page, and how many items are selected
fn shown(h: &App) -> (String, usize) {
    let page = h.state().shell().page().to_owned();
    (page, h.state().session().focus().selection.len())
}

fn at(page: Page, selected: usize) -> (String, usize) {
    (page.key().to_owned(), selected)
}

fn front(h: &App) -> String {
    let scope = h.state().session().focus().scope;
    scope.project().map(ToString::to_string).unwrap_or_default()
}

/// Goes over pages and a selection, then all the way back and forward again
fn walk(mut go: impl FnMut(&mut App, bool)) {
    let mut h = nets_page(vec![schematic(DESIGN)]);
    h.get_by_label(NET).click();
    settle(&mut h);
    let selected = shown(&h).1;
    assert!(selected > 0, "the click selects the net");
    ask(&mut h, Request::ShowPage(Page::Parts));

    let places = [
        at(Page::Findings, 0),
        at(Page::Nets, 0),
        at(Page::Nets, selected),
        at(Page::Parts, selected),
    ];
    assert_eq!(shown(&h), places[3]);
    for place in places[..3].iter().rev() {
        go(&mut h, true);
        assert_eq!(shown(&h), *place);
    }
    for place in &places[1..] {
        go(&mut h, false);
        assert_eq!(shown(&h), *place);
    }
}

#[test]
fn the_keys_go_back_and_forward_over_pages_and_selections() {
    walk(|h, is_back| {
        press(
            h,
            if is_back {
                Key::ArrowLeft
            } else {
                Key::ArrowRight
            },
        );
    });
}

#[test]
fn the_side_buttons_of_the_mouse_do_the_same() {
    walk(|h, is_back| {
        click_with(
            h,
            if is_back {
                PointerButton::Extra1
            } else {
                PointerButton::Extra2
            },
        );
    });
}

#[test]
fn at_either_end_the_reason_is_said() {
    let mut h = nets_page(vec![schematic(DESIGN)]);
    let is_said = |h: &App, text: &str| h.query_all_by_label_contains(text).next().is_some();
    assert!(!is_said(&h, "There is no later place"));
    press(&mut h, Key::ArrowRight);
    assert!(is_said(&h, "There is no later place"));
    press(&mut h, Key::ArrowLeft);
    assert_eq!(shown(&h), at(Page::Findings, 0));
    click_with(&mut h, PointerButton::Extra1);
    assert!(is_said(&h, "There is no earlier place"));
    assert_eq!(shown(&h), at(Page::Findings, 0));
}

#[test]
fn a_new_step_after_a_step_back_drops_the_later_ones() {
    let mut h = nets_page(vec![schematic(DESIGN)]);
    ask(&mut h, Request::ShowPage(Page::Parts));
    press(&mut h, Key::ArrowLeft);
    assert_eq!(shown(&h), at(Page::Nets, 0));
    ask(&mut h, Request::ShowPage(Page::Buses));
    press(&mut h, Key::ArrowRight);
    assert_eq!(shown(&h), at(Page::Buses, 0), "nothing is later");
    press(&mut h, Key::ArrowLeft);
    assert_eq!(shown(&h), at(Page::Nets, 0));
}

#[test]
fn a_page_filter_is_a_step() {
    let mut h = nets_page(vec![schematic(DESIGN)]);
    let session = h.state().session().clone();
    let scope = session.focus().scope;
    let filter = |h: &App| {
        let session = h.state().session();
        session.filters(&session.focus().scope).nets
    };
    for filter in [NetsFilter::Rails, NetsFilter::OnePin] {
        ask(&mut h, Request::Filter(scope.clone(), filter.into()));
    }
    press(&mut h, Key::ArrowLeft);
    assert_eq!(filter(&h), Some(NetsFilter::Rails));
    press(&mut h, Key::ArrowLeft);
    assert_eq!(filter(&h), None);
    assert_eq!(shown(&h), at(Page::Nets, 0));
    press(&mut h, Key::ArrowRight);
    assert_eq!(filter(&h), Some(NetsFilter::Rails));
}

#[test]
fn the_places_of_a_closed_project_are_skipped() {
    let mut h = nets_page(vec![schematic(DESIGN), schematic(OTHER)]);
    assert_eq!(front(&h), OTHER, "the one opened last");
    h.get_by_label(DESIGN).click();
    settle(&mut h);
    h.get_by_label(NET).click();
    settle(&mut h);
    h.get_by_label(OTHER).click();
    settle(&mut h);
    ask(&mut h, Request::ShowPage(Page::Parts));

    // The tab is a step like the others
    press(&mut h, Key::ArrowLeft);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(front(&h), DESIGN);
    assert!(shown(&h).1 > 0);
    press(&mut h, Key::ArrowRight);
    press(&mut h, Key::ArrowRight);
    assert_eq!(front(&h), OTHER);

    let session = h.state().session().clone();
    let projects = session.workspace().projects();
    let design = projects.iter().find(|p| p.name.to_string() == DESIGN);
    session.close(&design.expect("the project is open").name);
    settle(&mut h);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(shown(&h), at(Page::Nets, 0));
    assert_eq!(front(&h), OTHER);
    press(&mut h, Key::ArrowLeft);
    assert_eq!(shown(&h), at(Page::Findings, 0));
    assert_eq!(front(&h), OTHER);
}
