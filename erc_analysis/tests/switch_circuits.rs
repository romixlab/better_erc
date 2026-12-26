//! The circuits of power and signal switches against the truth tables and figures of their datasheets, each on a board
//! with one part that has all pins of its circuit.

use erc_analysis::class::PartClasses;
use erc_analysis::conduction::Conduction;
use erc_analysis::conduction::inner::{Kind, When};
use erc_analysis::pins::Pins;
use erc_analysis::power::Power;
use erc_analysis::value::Values;
use erc_model::part_data::{McuPins, PartData, PullSide};
use erc_model::{Board, PinId};
use erc_parts::db::{BoardParts, ProjectParts, entries_of};
use std::collections::BTreeSet;
use std::fmt::Write;

/// A netlist with one part, each pin on a net of its own
fn netlist(name: &str, pins: &[String]) -> String {
    let (mut own, mut nets) = (String::new(), String::new());
    for (i, pin) in pins.iter().enumerate() {
        let n = i + 1;
        write!(own, r#"(pin (num "{n}") (name "{pin}") (type "passive"))"#).unwrap();
        let net = if pin.contains("GND") {
            "GND".to_owned()
        } else {
            format!("/{pin}")
        };
        write!(
            nets,
            r#"(net (code "{n}") (name "{net}") (node (ref "U1") (pin "{n}") (pintype "passive")))"#
        )
        .unwrap();
    }
    format!(
        r#"(export (version "E") (design (source "t.kicad_sch") (tool "Eeschema 8.0.9"))
        (components (comp (ref "U1") (value "{name}") (libsource (lib "T") (part "{name}") (description "IC"))
        (sheetpath (names "/") (tstamps "/")) (tstamps "1")))
        (libparts (libpart (lib "T") (part "{name}") (description "IC") (pins {own}))) (nets {nets}))"#
    )
}

/// What the entry of `name` says
fn data_of(name: &str) -> PartData {
    let entry = entries_of(&ProjectParts::new(), &[name]).pop().flatten();
    entry
        .unwrap_or_else(|| panic!("no entry matches {name}"))
        .data
}

/// A board with one part `name` that has all pins of its circuit, and what conducts on it
fn reduced(name: &str) -> (Board, Conduction) {
    let circuit = data_of(name).circuit.expect("the entry has a circuit");
    let mut pins: Vec<String> = circuit.flat().pins().map(|(o, _)| o.name.clone()).collect();
    pins.sort();
    let board = erc_kicad::netlist::read(&netlist(name, &pins), "t.net")
        .unwrap()
        .0;
    let view = board.view(None);
    let classes = PartClasses::of(&board);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let data = BoardParts::of(view, &ProjectParts::new()).entries;
    let own = Pins::of(view, &classes, &power, &data, &McuPins::default());
    let graph = Conduction::with_circuits(view, &classes, &values, &power, &own, &data);
    (board, graph)
}

/// The ways of `kind` in the part `name`, each `A-B: what must hold`, sorted; a diode conducts from A to B
fn ways(name: &str, kind: Kind) -> BTreeSet<String> {
    let (board, graph) = reduced(name);
    let pin = |id: PinId| board.pin(id).name.clone();
    let ways = graph.inner.edges.iter().filter(|(_, i)| i.kind == kind);
    ways.map(|(edge, inner)| {
        let (a, b) = graph.edges[*edge].pins;
        let mut ends = [pin(a), pin(b)];
        if matches!(kind, Kind::Contact | Kind::Resistor) {
            ends.sort();
        }
        let mut terms = Vec::new();
        inner.when.each(&mut |term| {
            terms.push(match term {
                When::High(p) => format!("{} high", pin(*p)),
                When::Low(p) => format!("{} low", pin(*p)),
                When::Powered(p) => format!("{} powered", pin(*p)),
                other => format!("{other:?}"),
            });
        });
        terms.sort();
        format!("{}-{}: {}", ends[0], ends[1], terms.join(", "))
    })
    .collect()
}

fn set(lines: &[&str]) -> BTreeSet<String> {
    lines.iter().map(|l| (*l).to_owned()).collect()
}

#[test]
fn signal_switches_close_by_their_truth_tables() {
    // SCDS277C table 7-1 p. 13
    assert_eq!(
        ways("TS3USB221A", Kind::Contact),
        set(&[
            "1D+-D+: OE low, S low, VCC powered",
            "1D--D-: OE low, S low, VCC powered",
            "2D+-D+: OE low, S high, VCC powered",
            "2D--D-: OE low, S high, VCC powered",
            "D+-D1+: OE low, S low, VCC powered",
            "D--D1-: OE low, S low, VCC powered",
            "D+-D2+: OE low, S high, VCC powered",
            "D--D2-: OE low, S high, VCC powered",
        ])
    );
    // SCDS339B table 1 p. 11
    assert_eq!(
        ways("TS3A5223", Kind::Contact),
        set(&[
            "COM1-NC1: SEL1 low, VCC powered",
            "COM1-NO1: SEL1 high, VCC powered",
            "COM2-NC2: SEL2 low, VCC powered",
            "COM2-NO2: SEL2 high, VCC powered",
        ])
    );
    // SCDS216E table 1 p. 18
    assert_eq!(
        ways("TS5A3160", Kind::Contact),
        set(&["COM-NC: IN low, V+ powered", "COM-NO: IN high, V+ powered"])
    );
    // SCDS214F table 8-1 p. 22
    assert_eq!(
        ways("TS5A3359", Kind::Contact),
        set(&[
            "COM-NO0: IN1 high, IN2 low, VCC powered",
            "COM-NO1: IN1 low, IN2 high, VCC powered",
            "COM-NO2: IN1 high, IN2 high, VCC powered",
        ])
    );
}

#[test]
fn an_analog_multiplexer_joins_the_channel_of_its_address() {
    // SCHS209D table 4-1 p. 5: S0 is the lowest bit
    let found = ways("CD74HC4067", Kind::Contact);
    assert_eq!(found.len(), 16, "{found:#?}");
    for line in [
        "COM-I0: E low, S0 low, S1 low, S2 low, S3 low, VCC powered",
        "COM-I5: E low, S0 high, S1 low, S2 high, S3 low, VCC powered",
        "COM-I8: E low, S0 low, S1 low, S2 low, S3 high, VCC powered",
        "COM-I15: E low, S0 high, S1 high, S2 high, S3 high, VCC powered",
    ] {
        assert!(found.contains(line), "{line} is not in {found:#?}");
    }
    let diodes = ways("CD74HC4067", Kind::Diode);
    for line in ["I0-VCC: Always", "COM-VCC: Always", "S3-VCC: Always"] {
        assert!(diodes.contains(line), "{line} is not in {diodes:#?}");
    }
}

#[test]
fn power_switches_follow_their_enable() {
    // DS41186 p. 2: AP22652 is on with EN low, AP22653 with EN high
    for (name, on, off) in [("AP22652", "low", "high"), ("AP22653", "high", "low")] {
        assert_eq!(
            ways(name, Kind::Contact),
            set(&[&format!("IN-OUT: EN {on}, IN powered")])
        );
        assert_eq!(
            ways(name, Kind::Resistor),
            set(&[&format!("GND-OUT: EN {off}")])
        );
        let data = data_of(name);
        assert!(data.reverse_blocked.is_some_and(|b| b.is), "{name}");
        // DS41186 p. 5
        assert_eq!(data.figures["output_discharge"].typ, Some(600.0), "{name}");
    }
    assert_eq!(
        ways("AOZ1376DI", Kind::Contact),
        set(&["VIN-VOUT: ENB low, VIN powered"])
    );
    let load_switch = data_of("AOZ1376DI");
    assert!(load_switch.reverse_blocked.is_some_and(|b| b.is));
    let enable = load_switch.pins.iter();
    let mut enable = enable.filter(|p| p.names.iter().any(|n| n == "ENB"));
    let pull = enable.find_map(|p| p.pull.as_ref());
    assert_eq!(pull.map(|p| p.side), Some(PullSide::Down));
}

#[test]
fn regulators_have_their_diodes_and_discharge() {
    // SLVSAG6D section 7.3.1 p. 11
    for name in ["TLV70233DBVR", "TLV70233PDBVR"] {
        assert_eq!(ways(name, Kind::Diode), set(&["OUT-IN: Always"]), "{name}");
        assert_eq!(data_of(name).figures["vout"].typ, Some(3.3), "{name}");
    }
    // Only TLV702P discharges its output, SLVSAG6D table 6.5 p. 5
    let discharge = |name| {
        let figure = data_of(name).figures.get("output_discharge").cloned();
        figure.and_then(|f| f.typ)
    };
    assert_eq!(discharge("TLV70233DBVR"), None);
    assert_eq!(discharge("TLV70233PDBVR"), Some(120.0));
    // DS5760-04 p. 11, through the SW pin p. 7
    assert_eq!(discharge("RT5760AHGQUF"), Some(150.0));
    assert_eq!(ways("RT5760", Kind::Resistor), set(&["GND-SW: EN low"]));
    assert_eq!(
        ways("RT5760", Kind::Diode),
        set(&["SW-VIN: Always", "GND-SW: Always"])
    );
}
