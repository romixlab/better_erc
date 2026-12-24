//! From a connector to the board it is linked to.

use super::{App, click, page, place, selected};
use crate::support::{schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc::workspace::Scope;
use better_erc_app::session::Request;
use egui_kittest::kittest::Queryable;

/// A host with its sensor board in `J1` and nothing in `J2`
const DESIGN: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
/// The board's only sheet has its name
const HOST: &str = "i2c-1_pull_ups_on_linked_board";
const SENSOR: &str = "sensor";

fn host() -> App {
    let h = page(schematic(DESIGN));
    // A step of the harness is longer than the time between two clicks
    h.ctx
        .options_mut(|o| o.input_options.max_double_click_delay = 2.0);
    h
}

fn double_click(h: &mut App, sheet: &str, pin: &str) {
    // Long enough after the click before, else this is the third
    h.run_steps(20);
    let at = place(h, sheet, (ItemKind::Pin, pin));
    click(h, at);
    h.step();
    click(h, at);
    settle(h);
}

fn is_said(h: &App, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn a_double_click_on_a_connector_pin_opens_the_other_board_with_its_pin_selected() {
    let mut h = host();
    h.get_by_label(&format!("Sheet {HOST}"));
    double_click(&mut h, HOST, "J1.3");
    h.get_by_label(&format!("Sheet {SENSOR}"));
    assert_eq!(selected(&h), [format!("{HOST}:{SENSOR}/J1.3")]);

    // And back
    double_click(&mut h, SENSOR, "J1.3");
    h.get_by_label(&format!("Sheet {HOST}"));
    assert_eq!(selected(&h), [format!("{HOST}:{HOST}/J1.3")]);
}

#[test]
fn a_double_click_on_a_pin_without_a_link_stays_on_the_sheet() {
    let mut h = host();
    double_click(&mut h, HOST, "J2.3");
    h.get_by_label(&format!("Sheet {HOST}"));
    assert_eq!(selected(&h), [format!("{HOST}:{HOST}/J2.3")]);
    for refusal in ["J2.3 meets", "J2.3: the links"] {
        assert!(!is_said(&h, refusal), "{refusal}");
    }
}

#[test]
fn a_link_to_a_board_out_of_the_scope_is_refused_with_the_reason() {
    let mut h = host();
    let session = h.state().session().clone();
    let project = session.focus().scope.project().unwrap().clone();
    session.apply([Request::Scope(Scope::Project(project))]);
    settle(&mut h);
    let why = "J1.3 meets J1.3 of sensor.";
    assert!(!is_said(&h, why));
    double_click(&mut h, HOST, "J1.3");
    assert!(is_said(&h, why), "nothing is said");
    h.get_by_label(&format!("Sheet {HOST}"));
}
