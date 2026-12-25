//! The selected net on every sheet.

use super::{REPEATED, click, drawn, open, page, place, selected};
use crate::support::{schematic, settle};
use better_erc::analysis::scene::ItemKind;
use better_erc_app::session::Request;

/// Two sheets joined by global labels at the pins, without wires
const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";

#[test]
fn a_net_selected_on_one_sheet_is_lit_on_the_next() {
    let mut h = page(schematic(REPEATED));
    assert_eq!(drawn(&mut h, "net"), 0, "nothing is selected");
    let root = "draw-57_repeated_circuit";
    let at = place(&h, root, (ItemKind::Wire, "/CL_A_IN"));
    click(&mut h, at);
    settle(&mut h);
    let selection = selected(&h);
    assert_eq!(selection.len(), 2, "{selection:?}");
    assert!(selection[0].ends_with("/net:/CL_A_IN"), "{selection:?}");
    // The segment that was clicked
    assert!(selection[1].contains("/drawn:/:wire:"), "{selection:?}");
    let on_root = drawn(&mut h, "net");
    assert!(on_root > 0);

    open(&mut h, "Clamp A");
    let on_both = drawn(&mut h, "net");
    assert!(on_both > on_root);
    h.snapshot("sheets_net");

    // The net is not on this sheet
    open(&mut h, "Switch A");
    assert_eq!(drawn(&mut h, "net"), on_both);
}

#[test]
fn a_net_selected_elsewhere_is_lit_on_both_its_sheets() {
    let mut h = page(schematic(SENSORS));
    let board = "i2c-11_sensors_on_second_sheet";
    let net = format!("{board}:{board}/net:A_SCL").parse().unwrap();
    h.state().session().apply([Request::Select(vec![net])]);
    settle(&mut h);
    let on_root = drawn(&mut h, "net");
    assert!(on_root > 0);
    open(&mut h, "Sensors");
    assert!(drawn(&mut h, "net") > on_root);
}
