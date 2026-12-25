//! `berc blocks`: the diagram as text and JSON

use super::berc;
use better_erc::blocks::BlocksReport;
use std::path::Path;

/// A design of four sheets, a bus between them
const SHEETS: &str = "wire-16_bus_members/wire-16_bus_members";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";

fn design(name: &str) -> String {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let path = sources.join(name).with_extension("kicad_sch");
    path.to_str().unwrap().to_owned()
}

fn shown(args: &[&str]) -> String {
    let out = berc(args);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{args:?}: {stderr}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_sheets_are_listed_with_their_harnesses() {
    let text = shown(&["blocks", &design(SHEETS)]);
    for part in ["Blocks", "MCU", "Memory", "Latch", "Sensor", "Harnesses"] {
        assert!(text.contains(part), "{part} in:\n{text}");
    }
}

#[test]
fn json_has_what_the_page_has() {
    let json = shown(&["blocks", &design(SHEETS), "--format", "json"]);
    let report: BlocksReport = serde_json::from_str(&json).unwrap();
    assert!(!report.diagram.harnesses.is_empty());
    let opened = shown(&[
        "blocks",
        &design(SHEETS),
        "--open",
        "MCU",
        "--format",
        "json",
    ]);
    let opened: BlocksReport = serde_json::from_str(&opened).unwrap();
    let mcu = opened.diagram.blocks.iter().find(|b| b.title == "MCU");
    let mcu = mcu.unwrap();
    assert!(mcu.is_open);
    let is_inside = |b: &better_erc::workspace::query::Block| b.parent.as_ref() == Some(&mcu.id);
    assert!(opened.diagram.blocks.iter().any(is_inside));
}

#[test]
fn linked_boards_are_in_it() {
    let json = shown(&[
        "blocks",
        &design(LINKED),
        "--level",
        "functions",
        "--format",
        "json",
    ]);
    let report: BlocksReport = serde_json::from_str(&json).unwrap();
    assert_eq!(report.diagram.boards.len(), 2);
}

#[test]
fn a_block_that_is_not_there_is_refused_with_those_there_are() {
    let out = berc(&["blocks", &design(SHEETS), "--open", "Radio"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("Radio") && stderr.contains("Memory"),
        "{stderr}"
    );
}
