//! The glow of the nets with power and the charge along their wires (VIEW-66).

use super::{App, drawn, open, page, place, rest, texts};
use crate::support::settle;
use better_erc::analysis::scene::ItemKind;
use egui::{Id, Pos2, Shape};
use egui_kittest::kittest::Queryable;
use std::path::Path;

/// The root sheet of the fixture: a port with a regulator behind it, a second supply, and a rail in doubt
const ROOT: &str = "charge";

const MOVES: &str =
    "On. The dots go from the source to the loads. Their speed says nothing about the current.";

/// Turns the movement on or off without the Settings window
pub(super) fn set_flow(h: &App, is_on: bool) {
    let key = Id::unique("sheets.flow");
    h.ctx.data_mut(|d| d.insert_persisted(key, is_on));
}

fn charge() -> App {
    let fixture = "../better_erc/tests/fixtures/charge/charge.kicad_sch";
    page(Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture))
}

fn moving() -> App {
    let mut h = charge();
    set_flow(&h, true);
    settle(&mut h);
    h
}

/// The middles of the filled circles on the screen
fn circles(h: &App) -> Vec<Pos2> {
    fn add(shape: &Shape, to: &mut Vec<Pos2>) {
        match shape {
            Shape::Circle(circle) => to.push(circle.center),
            Shape::Vec(shapes) => shapes.iter().for_each(|s| add(s, to)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &h.output().shapes {
        add(&clipped.shape, &mut found);
    }
    found
}

/// Whether the dots asked for the frame on the screen
fn is_drawn_for_dots(h: &mut App) -> bool {
    h.run_steps(3);
    let causes = h.ctx.repaint_causes();
    causes.iter().any(|c| c.file.ends_with("charge.rs"))
}

/// Chooses a state in the bar, which shows `now`
fn choose(h: &mut App, now: &str, state: &str) {
    h.get_by_label(now).click();
    settle(h);
    h.get_by(|n| n.toggled().is_some() && n.label().as_deref() == Some(state))
        .click();
    settle(h);
}

/// Flips a switch as a person does, in the Settings window
fn flip(h: &mut App, switch: &str) {
    for label in ["Settings…", "Power on the sheets", switch, "Settings…"] {
        let found = h.get_all_by_label(label).next();
        found.unwrap_or_else(|| panic!("no {label}")).click();
        settle(h);
        // The tooltip of a button says its name again
        h.remove_cursor();
        settle(h);
    }
}

fn says(h: &App, text: &str) -> bool {
    texts(h).iter().any(|t| t == text)
}

#[test]
fn another_state_changes_what_glows() {
    let mut h = moving();
    let on = drawn(&mut h, "glow");
    assert!(on > 0);
    let wire = place(&h, ROOT, (ItemKind::Wire, "+5V"));
    rest(&mut h, wire);
    assert!(says(&h, "+5V") && says(&h, MOVES), "{:?}", texts(&h));
    h.remove_cursor();
    settle(&mut h);

    choose(&mut h, "All on", "Off");
    rest(&mut h, wire);
    assert!(says(&h, "+5V") && !says(&h, MOVES), "{:?}", texts(&h));
    assert!(!is_drawn_for_dots(&mut h), "nothing has power");
}

#[test]
fn a_net_in_doubt_says_so() {
    let mut h = moving();
    let wire = place(&h, ROOT, (ItemKind::Wire, "+1V8"));
    rest(&mut h, wire);
    let doubt = "berc cannot tell whether it is on";
    assert!(says(&h, doubt), "{:?}", texts(&h));
}

#[test]
fn the_dots_move_and_no_layer_is_drawn_again_for_them() {
    let mut h = moving();
    let layers = ["sheet", "glow", "power"];
    let before = layers.map(|layer| drawn(&mut h, layer));
    let first = circles(&h);
    assert!(is_drawn_for_dots(&mut h));
    // Three steps are 18 points, and a dot is 14 from the next
    assert_ne!(circles(&h), first);
    assert_eq!(layers.map(|layer| drawn(&mut h, layer)), before);
}

#[test]
fn without_movement_the_page_rests() {
    let mut h = charge();
    assert!(drawn(&mut h, "glow") > 0, "the glow stays");
    assert!(!is_drawn_for_dots(&mut h));
    let still = circles(&h).len();
    set_flow(&h, true);
    settle(&mut h);
    assert!(circles(&h).len() > still);
}

#[test]
fn the_settings_turn_off_the_glow_and_the_movement_each_on_its_own() {
    let mut h = moving();
    flip(&mut h, "Light the nets that are on");
    let glow = drawn(&mut h, "glow");
    open(&mut h, "Loads");
    assert_eq!(drawn(&mut h, "glow"), glow, "there is no glow to draw");
    assert!(is_drawn_for_dots(&mut h), "the dots stay");

    flip(&mut h, "Move dots along the wires");
    assert!(!is_drawn_for_dots(&mut h));
    flip(&mut h, "Light the nets that are on");
    assert!(drawn(&mut h, "glow") > glow, "the glow is back");
    assert!(!is_drawn_for_dots(&mut h));
}
