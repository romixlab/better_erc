//! Which database entry the parts of a design get

use super::{Fields, Part, design, schematic};
use erc_model::View;
use erc_model::part_data::{Level, OutputType, PartData};
use erc_parts::db::{BoardParts, ProjectParts};
use std::collections::BTreeMap;

fn part<'a>(reference: &'a str, fields: Fields<'a>) -> Part<'a> {
    Part {
        reference,
        fields,
        dnp: false,
        variants: &[],
    }
}

/// The entry of each part that has one, by reference
fn entries(parts: &[Part], project: &ProjectParts) -> (BTreeMap<String, String>, Vec<String>) {
    let design = design(&schematic(parts));
    let board = &design.boards[0];
    let found = BoardParts::of(View::base(board), project);
    let entries = found
        .entries
        .iter()
        .map(|(id, e)| (board.part(*id).designator.clone(), e.entry.clone()))
        .collect();
    let errors = found.errors.iter().map(ToString::to_string).collect();
    (entries, errors)
}

fn owned(expected: &[(&str, &str)]) -> BTreeMap<String, String> {
    expected
        .iter()
        .map(|(r, e)| ((*r).to_owned(), (*e).to_owned()))
        .collect()
}

#[test]
fn entries_by_mpn_of_fitted_parts() {
    let dnp = Part {
        dnp: true,
        ..part("R4", &[("Mpn1", "TLV70233DBVR")])
    };
    let (entries, errors) = entries(
        &[
            part("R1", &[("Mpn1", "TLV70233DBVR")]),
            // The first MPN an entry matches
            part("R2", &[("Mpn1", "EX-UNKNOWN"), ("Mpn2", "BSS138BKW,115")]),
            part("R3", &[("Mpn1", "EX-UNKNOWN")]),
            dnp,
        ],
        &ProjectParts::default(),
    );
    assert_eq!(errors, Vec::<String>::new());
    assert_eq!(entries, owned(&[("R1", "TLV702"), ("R2", "BSS138BKW")]));
}

#[test]
fn figures_of_the_matched_variant() {
    let design = design(&schematic(&[part("R1", &[("Mpn1", "TLV70233DBVR")])]));
    let found = BoardParts::of(View::base(&design.boards[0]), &ProjectParts::default());
    let entry = found.entries.values().next().unwrap();
    assert_eq!(entry.file, "builtin:ti/tlv702.toml");
    assert_eq!(entry.data.figures["vout"].typ, Some(3.3));
    assert_eq!(entry.data.figures["vin"].max, Some(5.5));
}

#[test]
fn a_project_file_adds_entries_and_reports_its_mistakes() {
    let project = ProjectParts::from([(
        "own.toml".to_owned(),
        r#"
[docs]
DS1 = "Example"

[[part]]
name = "EX100"
match = ["EX100*"]

[[part]]
name = "EX200"
match = ["EX200*"]
figures.vim = { max = 5.5, doc = "DS1 p. 1" }
"#
        .to_owned(),
    )]);
    let (entries, errors) = entries(
        &[
            part("R1", &[("Mpn1", "EX100A")]),
            part("R2", &[("Mpn1", "EX200A")]),
        ],
        &project,
    );
    assert_eq!(entries, owned(&[("R1", "EX100")]));
    assert_eq!(errors, ["own.toml: part.EX200.figures.vim: unknown figure"]);
}

#[test]
fn can_transceivers_apart_by_grade_and_suffix() {
    let (entries, errors) = entries(
        &[
            part("R1", &[("Mpn1", "TCAN1042HGVDR")]),
            part("R2", &[("Mpn1", "TCAN1042HGVDRQ1")]),
            part("R3", &[("Mpn1", "TCAN1042DRBT")]),
            part("R4", &[("Mpn1", "TCAN1044AVDDFRQ1")]),
            part("R5", &[("Mpn1", "TCAN1044ADRQ1")]),
        ],
        &ProjectParts::default(),
    );
    assert_eq!(errors, Vec::<String>::new());
    let automotive = entries["R2"].clone();
    assert!(automotive.ends_with("Q1"), "{automotive}");
    assert_eq!(
        entries,
        owned(&[
            ("R1", "TCAN1042HV"),
            ("R2", &automotive),
            ("R3", "TCAN1042"),
            ("R4", "TCAN1044AV-Q1"),
            ("R5", "TCAN1044A-Q1"),
        ])
    );
}

/// The data of the only part of a design with this part number
fn data(number: &str) -> PartData {
    let design = design(&schematic(&[part("R1", &[("Mpn1", number)])]));
    let found = BoardParts::of(View::base(&design.boards[0]), &ProjectParts::default());
    let entry = found.entries.into_values().next();
    entry.unwrap_or_else(|| panic!("no entry of {number}")).data
}

#[test]
fn the_fast_can_transceivers_have_a_rate_of_their_own() {
    let rate = |number: &str| data(number).figures["data_rate_max"].max;
    assert_eq!(rate("TCAN1042HVDR"), Some(2e6));
    assert_eq!(rate("TCAN1042HGVDR"), Some(5e6));
}

#[test]
fn an_erratum_of_some_packages() {
    let errata = |number: &str| data(number).errata.len();
    assert_eq!(errata("STM32H753VIT6"), 4);
    assert_eq!(errata("STM32H753VIH6"), 3, "a ball grid array");
    assert_eq!(errata("STM32H742VIT6"), 4);
    assert_eq!(errata("STM32H742VIH6"), 3, "a ball grid array");
    assert_eq!(errata("STM32H743VIT6"), 4);
    assert_eq!(errata("STM32G474RET6"), 4);
    assert_eq!(errata("STM32G474PEI6"), 3, "a ball grid array");
    assert_eq!(errata("STM32G071CBT6"), 1);
}

#[test]
fn pads_of_a_gate_follow_its_package() {
    let pads = |number: &str| data(number).pads.expect("pad names").names;
    assert_eq!(pads("SN74LVC1G08DBVR")["1"], "A");
    assert_eq!(pads("SN74LVC1G08DPWR")["1"], "B");
    assert_eq!(pads("SN74LVC125APWR").len(), 14);
}

/// The inputs of the SN74LVC125A leak less than its outputs that are off, both up to 85 °C
#[test]
fn leakage_of_a_quad_buffer() {
    let leakage = |name: &str| {
        let pins = data("SN74LVC125APWR").pins;
        let mut named = pins
            .into_iter()
            .filter(|p| p.names.iter().any(|n| n == name));
        named.find_map(|p| p.leakage)
    };
    assert_eq!(leakage("1OE"), Some(5e-6));
    assert_eq!(leakage("1Y"), Some(10e-6));
}

/// The reference pin of the STM32G071 follows VDD, and the fault flag of the ADG7421F only pulls low
#[test]
fn limits_and_outputs_of_single_pins() {
    let pin = |number: &str, name: &str| {
        let pins = data(number).pins;
        let found = pins.into_iter().find(|p| p.names.iter().any(|n| n == name));
        found.expect("the pin")
    };
    let vref = pin("STM32G071CBT6", "VREF+");
    assert_eq!(vref.abs_max, Some(Level::AboveSupply(0.4)));
    assert_eq!(vref.supply.as_deref(), Some("VDD"));
    let flag = pin("ADG7421FBCPZ", "FF");
    assert_eq!(flag.output, Some(OutputType::OpenDrain));
}

#[test]
fn a_hub_without_mode_pins() {
    let hub = data("TUSB8041RGCR").usb_hub.expect("a hub");
    assert_eq!(hub.ports.len(), 4);
    assert_eq!((hub.mode.len(), hub.straps_when_low), (0, None));
}

#[test]
fn figures_of_passives_by_order_code() {
    let curve = data("CL21B106KPQNNNE").bias.expect("a bias curve").left;
    assert!(curve.contains(&[10.0, 0.22]), "{curve:?}");
    let inductor = data("SRP1265CC-6R8M");
    assert_eq!(inductor.passive["srf"].is.number(), Some(13e6));
}

/// A variant carries its own figures over those of the series
#[test]
fn figures_by_order_code() {
    for (number, figure, want) in [
        ("SMF4L5.0A", "clamp_voltage", 9.2),
        ("SMF4L5.0A", "clamp_pulse", 1e-3),
        ("CMZ5913B TR13", "power_max", 1.5),
        ("0603L002/60YR", "hold_current", 0.02),
        ("TLV70218DBVR", "vout", 1.8),
        ("TLV70218DBVR", "theta_ja", 249.2),
        ("TLV70233PDBVR", "output_discharge", 120.0),
        ("TLV75533PDBVR", "theta_ja", 231.1),
        ("TLV9001IDBVR", "supply_current", 60e-6),
        ("TLV9004IDR", "supply_current", 240e-6),
        ("REF5025AIDGKR", "vin", 2.7),
        ("INA181A2QDBVRQ1", "ref_ohms", 500e3),
        ("REF5025IDGKR", "vin", 2.7),
        ("RT3215-32.768-12.5-TR", "cap_load", 12.5e-12),
        ("PS2911-1-F3-AX", "ctr", 2.0),
    ] {
        let figure = &data(number).figures[figure];
        let stated = [figure.min, figure.typ, figure.max];
        assert!(stated.contains(&Some(want)), "{number}: {figure:?}");
    }
    assert!(
        !data("TLV70233DBVR")
            .figures
            .contains_key("output_discharge")
    );
}

/// The grade for cars has a sheet of its own, with a higher limit at the inputs
#[test]
fn a_grade_with_its_own_sheet() {
    let input = |number: &str| {
        let pins = data(number).pins;
        let found = pins
            .into_iter()
            .find(|p| p.names.iter().any(|n| n == "IN+"));
        found.expect("the input").abs_max
    };
    assert_eq!(input("INA181A2QDBVRQ1"), Some(Level::Volts(28.0)));
    assert_eq!(input("INA181A2IDBVR"), Some(Level::Volts(26.0)));
}

#[test]
fn a_relay_coil_by_its_voltage() {
    let coil = |number: &str| data(number).coils.remove(0);
    assert_eq!(coil("G5LE-1 DC5").ohms.typ, Some(63.0));
    assert_eq!(coil("G5LE-1 DC24").ohms.typ, Some(1440.0));
    assert_eq!(coil("G5LE-1 DC12").pads, ["2", "5"]);
}

/// The currents of an inductor come with the loss and the rise they are stated for
#[test]
fn currents_of_an_inductor() {
    let inductor = data("LMLP07A7MR22DTAS");
    let number = |key: &str| inductor.passive[key].is.number();
    assert_eq!(
        (number("isat"), number("isat_drop")),
        (Some(40.0), Some(25.0))
    );
    assert_eq!(
        (number("irms"), number("irms_rise")),
        (Some(23.0), Some(40.0))
    );
}
