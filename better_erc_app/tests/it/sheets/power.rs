//! Parts without power (VIEW-14): from the state chosen in the bar to the layer over the sheet.

use super::{App, PARTS, canvas, drawn, open, page, place, zoom};
use crate::support::{copy, schematic, settle};
use better_erc::analysis::scene::ItemKind;
use egui::{Event, Modifiers, MouseWheelUnit, TouchPhase, vec2};
use egui_kittest::kittest::Queryable;

/// The MCU on the root sheet switches +3V3_SENS, which supplies some of the parts on the sheet `Sensors`
const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const SHEET: &str = "Sensors";
const SLEEP: &str = "[states.sleep]\noff = [\"+3V3_SENS\"]\nvoltages = { \"+3V3\" = 1.8 }\n";

/// `PARTS` has two rails: this leaves the parts on VCC_3V3 on
const NO_1V8: &str = "[states.sleep]\noff = [\"VCC_1V8\"]\nvoltages = { \"VCC_3V3\" = 3.3 }\n";

/// The sensors on their sheet, in a design whose project file has the state `sleep`
fn sensors(scratch: &str) -> App {
    let mut h = page(copy(SENSORS, scratch, SLEEP));
    open(&mut h, SHEET);
    h
}

/// Chooses a state in the bar, which shows `now`
fn choose(h: &mut App, now: &str, state: &str) {
    h.get_by_label(now).click();
    settle(h);
    h.get_by(|n| n.toggled().is_some() && n.label().as_deref() == Some(state))
        .click();
    settle(h);
}

/// Moves the sheet, so that each layer that shows something is drawn again
fn pan(h: &mut App) {
    let from = canvas(h, SHEET).center();
    let to = from + vec2(30.0, 20.0);
    h.drag_at(from);
    h.step();
    h.hover_at(to);
    h.step();
    h.drop_at(to);
    settle(h);
}

/// Brings a part of `PARTS` nearer
fn zoom_at(h: &mut App, part: &str) {
    let at = place(h, PARTS, (ItemKind::Body, part));
    h.event(Event::PointerMoved(at));
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, 50.0),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    settle(h);
}

#[test]
fn a_state_that_switches_a_rail_off_greys_its_parts() {
    let mut h = page(copy(PARTS, "sheets-power-off", NO_1V8));
    // With everything on its rails have no known source, so its parts are in doubt
    let in_doubt = drawn(&mut h, "power");
    assert!(in_doubt > 0);
    choose(&mut h, "All on", "sleep");
    assert!(drawn(&mut h, "power") > in_doubt, "the state changes it");
    let whole = zoom(&h);
    // Between the parts of both rails: U502 on the left stays on, U506 on the right is off
    zoom_at(&mut h, "Q504");
    assert!(zoom(&h) > 1.5 * whole);
    let before = drawn(&mut h, "power");
    assert!(before > 0);
    h.snapshot("sheets_power_state");

    let at = place(&h, PARTS, (ItemKind::Body, "R509"));
    h.hover_at(at);
    settle(&mut h);
    assert_eq!(drawn(&mut h, "power"), before, "the state is the same");
}

#[test]
fn with_everything_on_again_the_layer_is_empty() {
    let mut h = sensors("sheets-power-on");
    assert_eq!(drawn(&mut h, "power"), 0, "every rail is on");
    choose(&mut h, "All on", "sleep");
    assert!(drawn(&mut h, "power") > 0);
    choose(&mut h, "sleep", "All on");
    let (power, sheet) = (drawn(&mut h, "power"), drawn(&mut h, "sheet"));
    pan(&mut h);
    assert!(drawn(&mut h, "sheet") > sheet, "the sheet moved");
    assert_eq!(drawn(&mut h, "power"), power, "there is nothing to draw");
}

#[test]
fn with_everything_on_parts_that_are_off_or_in_doubt_show() {
    for design in ["seq-2_enable_loops", "rail-5_unsourced_rail"] {
        let mut h = page(schematic(design));
        assert!(drawn(&mut h, "power") > 0, "{design}");
    }
}
