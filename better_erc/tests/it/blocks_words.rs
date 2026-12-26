//! What the block diagram says of each block (VIEW-9): its kind and its line, from the analyses before the
//! description

use crate::workspace::{HOST, sources};
use better_erc::blocks::Blocks;
use better_erc::workspace::query::{Block, BlockDiagram, BlockKind, BlockOptions, Level};
use std::path::PathBuf;

const SENSORS: &str = "i2c-11_sensors_on_second_sheet";

/// The schematic of a fixture, in a directory of its own or not
fn schematic(name: &str) -> PathBuf {
    let file = format!("{name}.kicad_sch");
    let flat = sources().join(&file);
    if flat.exists() {
        return flat;
    }
    sources().join(name).join(file)
}

fn diagram(name: &str, level: Level) -> BlockDiagram {
    let blocks = Blocks::open(&schematic(name), None).unwrap();
    let options = BlockOptions {
        level,
        ..BlockOptions::default()
    };
    blocks.report(&options).diagram
}

/// The block of a part, or of the parts it is counted with
fn of<'d>(diagram: &'d BlockDiagram, part: &str) -> &'d Block {
    let mut blocks = diagram.blocks.iter();
    let found = blocks.find(|b| {
        let mains = b.main.iter().chain(&b.alike);
        mains.into_iter().any(|m| m.name == part)
    });
    found.unwrap_or_else(|| panic!("no block of {part}"))
}

/// Each part of a fixture with the kind and the line of its block
fn check(name: &str, wanted: &[(&str, BlockKind, Option<&str>)]) {
    let diagram = diagram(name, Level::Functions);
    let found: Vec<_> = wanted
        .iter()
        .map(|(part, ..)| {
            let block = of(&diagram, part);
            (*part, block.kind, block.text.as_deref())
        })
        .collect();
    assert_eq!(found, wanted, "{name}");
}

fn sheet<'d>(diagram: &'d BlockDiagram, title: &str) -> &'d Block {
    let found = diagram.blocks.iter().find(|b| b.title == title);
    let titles: Vec<&str> = diagram.blocks.iter().map(|b| b.title.as_str()).collect();
    found.unwrap_or_else(|| panic!("no {title} in {titles:?}"))
}

#[test]
fn a_converter_says_its_volts_and_its_rated_current() {
    check(
        "rate-6_regulator_current",
        &[
            ("U1", BlockKind::Supply, Some("LDO 5 V to 3.3 V, 300 mA")),
            ("U3", BlockKind::Supply, Some("LDO 5 V to 3.3 V, 600 mA")),
            // No part data, so no current
            ("U5", BlockKind::Supply, Some("LDO 5 V to 3.3 V")),
            ("J1", BlockKind::Connector, Some("5 V in")),
        ],
    );
}

#[test]
fn isolators_translators_and_sensors_say_their_bus() {
    check(
        "i2c-18_isolated_segment",
        &[
            ("U1", BlockKind::Mcu, Some("STM32 controller with I2C")),
            (
                "U2",
                BlockKind::Interface,
                Some("I2C isolator between 3.3 V and 5 V"),
            ),
            ("U3", BlockKind::Sensor, Some("Humidity sensor on I2C")),
            (
                "U4",
                BlockKind::Interface,
                Some("I2C level translator between 1.8 V and 3.3 V"),
            ),
            ("U5", BlockKind::Sensor, Some("Humidity sensor on I2C")),
        ],
    );
}

#[test]
fn a_controller_says_its_interfaces() {
    check(
        "clk-1_usb_can_without_crystal",
        &[
            ("U1", BlockKind::Mcu, Some("STM32 controller with USB")),
            ("U3", BlockKind::Mcu, Some("STM32 controller with CAN")),
        ],
    );
}

#[test]
fn a_memory_says_its_bus() {
    check(
        "mem-11_eeprom_write_protect",
        &[
            ("U1", BlockKind::Mcu, Some("STM32 controller with I2C")),
            ("U2", BlockKind::Memory, Some("EEPROM on I2C")),
        ],
    );
}

#[test]
fn a_connector_is_named_by_its_plug() {
    let diagram = diagram("hs-8_line_capacitance", Level::Functions);
    let usb = of(&diagram, "J1");
    assert_eq!(usb.kind, BlockKind::Connector);
    let text = usb.text.as_deref().unwrap();
    assert!(text.starts_with("Micro-USB"), "{text}");
    assert_eq!(text.matches("USB").count(), 1, "{text}");
}

#[test]
fn a_linked_connector_names_the_other_board() {
    let diagram = diagram(HOST, Level::Functions);
    let host = of(&diagram, "J1").text.as_deref().unwrap();
    assert!(host.starts_with("To sensor: I2C"), "{host}");
    assert!(host.ends_with("3.3 V out"), "{host}");
    // Both boards have a J1
    let mut blocks = diagram.blocks.iter();
    let sensor = blocks.find(|b| b.id.as_str() == "function sensor/J1");
    let sensor = sensor.unwrap().text.as_deref().unwrap();
    assert!(sensor.starts_with("To "), "{sensor}");
    assert!(sensor.ends_with("3.3 V in"), "{sensor}");
}

#[test]
fn a_sheet_is_what_its_main_parts_are() {
    let diagram = diagram(SENSORS, Level::Sheets);
    let main = diagram.blocks.iter().find(|b| b.kind == BlockKind::Mcu);
    let line = main.unwrap().text.as_deref().unwrap();
    // The two LDOs are the same thing, said once
    assert_eq!(
        line,
        "Controller with 2 I2C, 2 LDOs 5 V to 3.3 V, USB-C connector with 5 V in"
    );
}

#[test]
fn the_parts_of_a_sheet_are_said_without_their_references() {
    let blocks = diagram(SENSORS, Level::Sheets).blocks;
    let mut lines = blocks.iter().filter(|b| b.kind != BlockKind::Mcu);
    let line = lines.find_map(|b| b.text.as_deref()).unwrap();
    // The other power monitor of the sheet is not fitted
    assert!(line.to_lowercase().contains("power monitor"), "{line}");
    assert!(!line.contains("U4") && !line.contains("INA226"), "{line}");
}

#[test]
fn a_block_of_which_nothing_is_known_has_no_line() {
    let diagram = diagram("wire-16_bus_members", Level::Sheets);
    for title in ["MCU", "Memory", "Latch", "Sensor"] {
        let block = sheet(&diagram, title);
        assert_eq!(
            (block.kind, &block.text),
            (BlockKind::Other, &None),
            "{title}"
        );
    }
}
