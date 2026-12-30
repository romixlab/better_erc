//! The colours of the boards (VIEW-68) in the app.

use crate::support::{app, nets_view, no_views, options, painted, schematic};
use better_erc::workspace::{ItemRef, ProjectName};
use better_erc_app::BetterErcApp;
use egui::Color32;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

const LINKED: &str = "i2c-1_pull_ups_on_linked_board";
const ALONE: &str = "i2c-11_device_off_on_live_bus";
/// Two linked boards, the fan among them
const TWO_LINKS: &str = "conn-13_mirrored_mezzanine";

fn place(h: &Harness<'static, BetterErcApp>, board: &str) -> Option<usize> {
    let board: ItemRef = board.parse().unwrap();
    h.state().session().board_colours().place(&board)
}

#[test]
fn a_linked_board_has_its_colour_in_a_tab_of_its_own_too() {
    let paths = vec![
        schematic(&format!("{LINKED}/{LINKED}")),
        schematic(&format!("{LINKED}/boards/sensor")),
        schematic(&format!("{TWO_LINKS}/{TWO_LINKS}")),
    ];
    let h = app(options(paths, no_views));
    assert_eq!(place(&h, &format!("{LINKED}:{LINKED}")), Some(0));
    assert_eq!(place(&h, &format!("{LINKED}:sensor")), Some(1));
    let tab = ProjectName::new("sensor").unwrap();
    let colours = h.state().session().board_colours();
    assert_eq!(colours.of_project(&tab), Some(1));
    assert_eq!(place(&h, &format!("{TWO_LINKS}:{TWO_LINKS}")), Some(2));
}

#[test]
fn a_design_alone_has_no_colours() {
    let h = app(options(vec![schematic(ALONE)], nets_view));
    assert_eq!(place(&h, &format!("{ALONE}:{ALONE}")), None);
    assert_eq!(h.query_all_by_label_contains("Colour of board").count(), 0);
}

/// The colours of the first text on the screen with `part` in it, piece by piece
fn inks(h: &Harness<'static, BetterErcApp>, part: &str) -> Vec<Color32> {
    let texts = painted(h);
    let text = texts.iter().find(|t| t.text().contains(part));
    let text = text.unwrap_or_else(|| panic!("no text has {part}"));
    text.job.sections.iter().map(|s| s.format.color).collect()
}

#[test]
fn the_board_before_a_name_has_its_colour() {
    let path = schematic(&format!("{LINKED}/{LINKED}"));
    let h = app(options(vec![path], nets_view));
    // `/SCL = `, `sensor/`, `SCL`
    let inks = inks(&h, " = sensor/");
    assert_eq!(inks.len(), 3, "{inks:?}");
    assert_ne!(inks[1], inks[0]);
    assert_eq!(inks[2], inks[0]);
}
