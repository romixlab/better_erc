use super::*;
use crate::testing::design;
use crate::{RunOptions, engine};
use erc_model::PartId;

/// Its 74LVC1G125 have the pins `1 ~{OE}`, `2 A`, `3 GND`, `4 Y`, `5 VCC`
const CASE: &str = "io-12_output_enables";

/// Part data that names the pads of a 74LVC1G125, one unlike the symbol does
const PADS: &str = r#"
[docs]
DS1 = "Example"

[[part]]
name = "GATE"
match = ["74LVC1G125*"]

[part.pads]
names = { 1 = "~{OE}", 2 = "A", 3 = "MASS", 4 = "Y" }
doc = "DS1 p. 3"
"#;

fn options(file: Option<&str>) -> RunOptions {
    let mut opts = RunOptions::default();
    if let Some(text) = file {
        opts.config
            .part_files
            .insert("gate.toml".to_owned(), text.to_owned());
    }
    opts
}

fn gates(board: &Board) -> Vec<PartId> {
    let is_gate = |p: &PartId| board.part(*p).lib_id.ends_with(":74LVC1G125");
    board.view(None).components().filter(is_gate).collect()
}

/// The test schematic with symbols that name only the supply pins of the gates
fn unnamed_gates(blank: &str) -> Design {
    let mut design = design(CASE);
    let board = &mut design.boards[0];
    let pins: Vec<PinId> = gates(board)
        .iter()
        .flat_map(|p| board.part(*p).pins.clone())
        .collect();
    assert!(!pins.is_empty());
    for pin in pins {
        let pin = &mut board.pins[pin.index()];
        if matches!(pin.number.as_str(), "1" | "2" | "4") {
            blank.clone_into(&mut pin.name);
        }
    }
    design
}

fn names(design: &Design) -> Vec<Vec<String>> {
    let board = &design.boards[0];
    gates(board)
        .iter()
        .map(|p| {
            let pins = board.part(*p).pins.iter().map(|p| board.pin(*p));
            let mut names: Vec<String> = pins.map(|p| format!("{} {}", p.number, p.name)).collect();
            names.sort();
            names
        })
        .collect()
}

fn found(design: &Design, opts: &RunOptions) -> Vec<String> {
    let mut checks = crate::registered();
    checks.retain(|c| c.meta().id == "IO-12");
    let report = engine::run_with(&checks, design, opts).unwrap();
    let mut out: Vec<String> = report
        .findings
        .iter()
        .map(|f| f.fingerprint_names().to_owned())
        .collect();
    out.sort();
    out
}

#[test]
fn part_data_names_the_unnamed_pins_alone() {
    let opts = options(Some(PADS));
    for blank in ["", "~"] {
        let design = unnamed_gates(blank);
        let applied = apply(&design, &opts.config, None);
        for gate in names(&applied) {
            // The symbol's own GND stays, and a pad the data leaves out stays as it is
            assert_eq!(gate, ["1 ~{OE}", "2 A", "3 GND", "4 Y", "5 VCC"]);
        }
    }
}

#[test]
fn a_design_without_a_pin_to_name_is_not_copied() {
    let named = design(CASE);
    let config = options(Some(PADS)).config;
    assert!(matches!(apply(&named, &config, None), Cow::Borrowed(_)));
    let unknown = unnamed_gates("");
    let config = options(None).config;
    assert!(matches!(apply(&unknown, &config, None), Cow::Borrowed(_)));
}

#[test]
fn a_check_finds_the_fault_at_an_unnamed_output_enable() {
    let named = found(&design(CASE), &options(None));
    let at_gate = named.iter().filter(|f| f.contains("U7")).count();
    assert!(at_gate > 0, "{named:?}");
    let unnamed = unnamed_gates("");
    assert_ne!(found(&unnamed, &options(None)), named);
    assert_eq!(found(&unnamed, &options(Some(PADS))), named);
}
