//! The marks of the sheets that show the selection.

use super::{App, REPEATED, page};
use crate::support::{schematic, settle};
use better_erc_app::session::Request;
use egui::{Pos2, Shape};
use egui_kittest::kittest::Queryable;
use ve_theme::icons::ph;

/// Two sheets joined by global labels
const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";

/// The page of a design with items of its board selected (`net:/SCL`, `U1`)
fn selecting(design: &str, items: &[&str]) -> App {
    let mut h = page(schematic(design));
    select(&mut h, design, items);
    h
}

fn select(h: &mut App, design: &str, items: &[&str]) {
    let board = design.rsplit('/').next().unwrap();
    let items = items.iter().map(|i| format!("{board}:{board}/{i}"));
    let items = items.map(|i| i.parse().unwrap()).collect();
    h.state().session().apply([Request::Select(items)]);
    settle(h);
}

/// Where the icon of a mark is on the screen
fn marks(h: &App) -> Vec<Pos2> {
    fn add(shape: &Shape, to: &mut Vec<Pos2>) {
        match shape {
            Shape::Text(text) if text.galley.text() == ph::CROSSHAIR => {
                to.push(shape.visual_bounding_rect().center());
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|s| add(s, to)),
            _ => {}
        }
    }
    let mut marks = Vec::new();
    for clipped in &h.output().shapes {
        add(&clipped.shape, &mut marks);
    }
    marks
}

/// Those of `sheets` whose row in the tree has a mark
fn marked<'a>(h: &App, sheets: &[&'a str]) -> Vec<&'a str> {
    let marks = marks(h);
    let is_marked = |sheet: &&&str| {
        // The name stands over the canvas too, where no mark is
        let named = h.query_all_by_label(**sheet).map(|n| n.rect());
        let named: Vec<_> = named.collect();
        assert!(!named.is_empty(), "no row {sheet}");
        named.iter().any(|r| marks.iter().any(|m| r.contains(*m)))
    };
    sheets.iter().filter(is_marked).copied().collect()
}

#[test]
fn the_sheets_of_a_net_through_a_sheet_pin_are_marked() {
    let root = "draw-57_repeated_circuit";
    let sheets = [root, "Switch A", "Ladder B", "Clamp A", "Clamp B"];
    let mut h = page(schematic(REPEATED));
    assert!(marked(&h, &sheets).is_empty(), "nothing is selected");
    select(&mut h, REPEATED, &["net:/CL_A_IN"]);
    assert_eq!(marked(&h, &sheets), [root, "Clamp A"]);
    select(&mut h, REPEATED, &[]);
    assert!(marked(&h, &sheets).is_empty(), "the selection is cleared");
}

#[test]
fn the_sheets_of_a_net_joined_by_global_labels_are_marked() {
    let root = "i2c-11_sensors_on_second_sheet";
    let sheets = [root, "Sensors"];
    let mut h = selecting(SENSORS, &["net:A_SCL"]);
    assert_eq!(marked(&h, &sheets), sheets);
    // Both its labels are on the root
    select(&mut h, SENSORS, &["net:SENS_EN"]);
    assert_eq!(marked(&h, &sheets), [root]);
}

#[test]
fn the_sheet_of_a_part_is_marked_in_its_own_place_of_the_file() {
    let h = selecting(REPEATED, &["R601"]);
    assert_eq!(marked(&h, &["Clamp A", "Clamp B"]), ["Clamp B"]);
}
