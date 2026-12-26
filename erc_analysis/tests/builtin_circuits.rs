//! Every circuit of the built-in part files reduces to edges, on a board with one part that has all its pins. A stop is
//! listed here with its reason, or fails: an element that the reduction does not follow is a gap somebody has to know.

use erc_analysis::class::PartClasses;
use erc_analysis::conduction::Conduction;
use erc_analysis::pins::Pins;
use erc_analysis::power::Power;
use erc_analysis::value::Values;
use erc_model::part_data::McuPins;
use erc_parts::db::{BoardParts, ProjectParts, builtin_circuits, entries_of};
use std::fmt::Write;

/// Part and element, with why its stop, or its condition that is not known, is right. A way of several elements is named
/// by all of them: `switch S1 and resistor R2`.
const STOPS: &[(&str, &str, &str)] = &[
    (
        "CD74HC4067",
        "switch",
        "the datasheet does not say what a gate passes without a supply",
    ),
    ("RT5760", "part Power stage", "a converter, no contact"),
    ("TLV702", "part Pass element", "a regulator, no contact"),
    ("TLV702P", "part Pass element", "a regulator, no contact"),
    (
        "TS3A5223",
        "switch",
        "the datasheet does not say what a switch passes without a supply",
    ),
];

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

#[test]
fn every_builtin_circuit_becomes_edges() {
    let names = builtin_circuits();
    assert!(names.len() >= 3, "{names:?}");
    let mut wrong = Vec::new();
    for name in names {
        let entry = entries_of(&ProjectParts::new(), &[name]).pop().flatten();
        let entry = entry.unwrap_or_else(|| panic!("no entry matches its own name {name}"));
        let circuit = entry.data.circuit.expect("listed for its circuit");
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
        if graph.inner.edges.is_empty() {
            wrong.push(format!("{name}: no edge"));
        }
        let is_listed = |element: &str| {
            let mut listed = STOPS.iter();
            listed.any(|(part, e, _)| (*part, *e) == (name, element))
        };
        for stop in &graph.inner.stopped {
            let element = stop.element.name.as_str();
            if !is_listed(element) {
                wrong.push(format!("{name}: {element}: {}", stop.why));
            }
        }
        for inner in graph.inner.edges.values() {
            if let Some(why) = inner.when.not_known()
                && !is_listed(&inner.names())
            {
                wrong.push(format!("{name}: {}: {why}", inner.names()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
