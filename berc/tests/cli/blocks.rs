//! `berc blocks`: the diagram as text and JSON

use super::berc;
use better_erc::blocks::BlocksReport;
use std::path::Path;

/// A design of four sheets, a bus between them
const SHEETS: &str = "wire-16_bus_members/wire-16_bus_members";
const REGULATORS: &str = "rate-6_regulator_current";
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
fn the_sheets_are_listed_with_what_they_are_connected_to() {
    let text = shown(&["blocks", &design(SHEETS)]);
    for part in ["MCU", "Memory", "Latch", "Sensor"] {
        assert!(text.contains(part), "{part} in:\n{text}");
    }
    let mut lines = text.lines().map(str::trim);
    let at = lines.find(|line| line.starts_with("Memory"));
    assert!(at.is_some(), "{text}");
    let about = lines.next().unwrap();
    assert!(about.contains("to "), "{text}");
    assert!(!text.contains("Harnesses"), "{text}");
}

#[test]
fn the_harnesses_are_listed_with_their_nets_when_asked() {
    let text = shown(&["blocks", &design(SHEETS), "--harnesses"]);
    let (_, harnesses) = text.split_once("Harnesses\n").unwrap();
    assert!(harnesses.lines().any(|l| l.contains("MCU")), "{text}");
}

#[test]
fn blocks_stand_under_their_kind_with_their_line() {
    let text = shown(&["blocks", &design(REGULATORS), "--level", "functions"]);
    let (_, supplies) = text.split_once("Supplies (").unwrap();
    let supplies = supplies.split("\n\n").next().unwrap();
    assert!(supplies.contains("LDO 5 V to 3.3 V, 300 mA"), "{text}");
    assert!(supplies.contains("takes +5V"), "{text}");
    let at = |heading: &str| text.find(heading).unwrap();
    assert!(at("Supplies (") < at("Connectors ("), "{text}");
}

#[test]
fn an_opened_sheet_has_its_blocks_below_it() {
    let text = shown(&["blocks", &design(SHEETS), "--open", "MCU"]);
    let mut lines = text.lines().skip_while(|l| !l.starts_with("  MCU"));
    assert!(lines.next().is_some(), "{text}");
    let inner = lines.find(|l| l.starts_with("    ") && !l.starts_with("      "));
    assert!(inner.is_some(), "{text}");
}

#[test]
fn a_linked_board_has_a_part_of_its_own() {
    let text = shown(&["blocks", &design(LINKED), "--level", "functions"]);
    let boards = text
        .lines()
        .filter(|l| *l == "sensor" || l.starts_with("i2c-1"));
    assert_eq!(boards.count(), 2, "{text}");
    assert!(text.contains("To sensor"), "{text}");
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

#[test]
fn a_part_of_a_linked_board_is_named_with_the_board() {
    let args = ["blocks", &design(LINKED), "--level", "functions"];
    let text = shown(&args);
    assert!(text.contains(" sensor/J1 ("), "{text}");
    let left = text.split_once("Not in a block").map_or("", |(_, l)| l);
    let mut names: Vec<&str> = left
        .split([',', ':', '\n'])
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count, "a name twice in:\n{text}");
    let text = shown(&[&args[..], &["--harnesses"]].concat());
    let (_, harnesses) = text.split_once("Harnesses\n").unwrap();
    assert!(harnesses.contains("sensor/J1 "), "{text}");
}

#[test]
fn a_block_that_holds_nothing_more_is_not_opened() {
    let title = "R1 10k";
    let out = berc(&[
        "blocks",
        &design(SHEETS),
        "--level",
        "parts",
        "--open",
        title,
    ]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("holds nothing more to show"), "{stderr}");
    assert!(
        stderr.contains("no block of this diagram opens"),
        "{stderr}"
    );
}
