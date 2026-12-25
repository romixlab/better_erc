//! Circuits of part files reduced to edges, on boards that each hold one part.

use super::*;
use crate::power_states::tests::{Bench, Row};

const P: &str = "passive";

/// The edges of U1 as text, `A -> B Kind [elements] when`, by pin names; then what stopped the reduction
fn shown(value: &str, pins: &[(&str, &str, &str)], files: &[(&str, &str)]) -> Vec<String> {
    let lib = format!("Test:{value}");
    let row: Row = ("U1", &lib, value, "IC", pins);
    let b = Bench::with_parts(&[row], files);
    let name = |pin: PinId| b.board.pin(pin).name.clone();
    let inner = &b.conduction.inner;
    let mut out: Vec<String> = inner
        .edges
        .iter()
        .map(|(i, inner)| {
            let e = &b.conduction.edges[*i];
            let (a, b) = (name(e.pins.0), name(e.pins.1));
            let ohms = inner.ohms.as_ref().and_then(|o| o.typ);
            let ohms = ohms.map_or(String::new(), |o| format!(" {o} ohm"));
            let when = text(&inner.when, &name);
            format!(
                "{a} -> {b} {:?} {:?}{ohms} [{}] {when}",
                inner.kind,
                e.element,
                inner.names()
            )
        })
        .collect();
    out.extend(inner.stopped.iter().map(|s| {
        let pins: Vec<String> = s.pins.iter().map(|p| name(*p)).collect();
        format!("stop {} at {}: {}", s.element.name, pins.join(","), s.why)
    }));
    out
}

fn text(when: &When, name: &dyn Fn(PinId) -> String) -> String {
    let list = |terms: &[When], word: &str| {
        let terms: Vec<String> = terms.iter().map(|t| text(t, name)).collect();
        format!("({})", terms.join(word))
    };
    match when {
        When::Always => "always".to_owned(),
        When::High(pin) => format!("{} high", name(*pin)),
        When::Low(pin) => format!("{} low", name(*pin)),
        When::Powered(pin) => format!("{} powered", name(*pin)),
        When::Unpowered(pin) => format!("{} unpowered", name(*pin)),
        When::Joined(pins) => {
            let names: Vec<String> = pins.iter().map(|p| name(*p)).collect();
            format!("{} joined", names.join("+"))
        }
        When::All(terms) => list(terms, " and "),
        When::Any(terms) => list(terms, " or "),
        When::NotKnown(why) => format!("not known: {why}"),
    }
}

/// A part file with pins A, B, C, D and G and a circuit
fn file(circuit: &str) -> String {
    format!(
        "[docs]\nD = \"Test part, Rev. A\"\n[[part]]\nname = \"OWN1\"\nmatch = [\"OWN1*\"]\n[[part.pin]]\n\
         names = [\"A\", \"B\", \"C\", \"D\", \"G\"]\ndoc = \"D p. 1\"\n[part.circuit]\npins = [\"A\", \"B\", \"C\", \"D\", \"G\"]\nnodes = [\"mid\", \"en\"]\n{circuit}"
    )
}

fn own(circuit: &str) -> Vec<String> {
    let pins = [
        ("A", P, "/A"),
        ("B", P, "/B"),
        ("C", P, "/C"),
        ("D", P, "/D"),
        ("G", P, "/G"),
    ];
    shown("OWN1", &pins, &[("own.toml", &file(circuit))])
}

#[test]
fn a_translator_has_contacts_and_switched_pulls() {
    let pins = [
        ("VCCA", "power_in", "+1V8"),
        ("VCCB", "power_in", "+3V3"),
        ("OE", "input", "/OE"),
        ("A1", "bidirectional", "/A1"),
        ("B1", "bidirectional", "/B1"),
        ("GND", "power_in", "GND"),
    ];
    let found = shown("TXS0102DCU", &pins, &[]);
    let contacts: Vec<&String> = found.iter().filter(|l| l.contains("Contact")).collect();
    assert_eq!(
        contacts,
        ["A1 -> B1 Contact PassGate [switch] (OE high and VCCA powered and VCCB powered)"]
    );
    let pulls: BTreeSet<&String> = found.iter().filter(|l| l.contains("Resistor")).collect();
    assert_eq!(
        pulls.into_iter().collect::<Vec<_>>(),
        [
            "A1 -> VCCA Resistor Inner 10000 ohm [resistor] (OE high and VCCA powered)",
            "B1 -> VCCB Resistor Inner 10000 ohm [resistor] (OE high and VCCB powered)",
        ]
    );
}

#[test]
fn a_port_protector_has_diodes_rd_and_clamps() {
    let pins = [
        ("C_CC1", P, "/PORT_CC1"),
        ("CC1", P, "/CC1"),
        ("RPD_G1", P, "/PORT_CC1"),
        ("VPWR", "power_in", "+3V3"),
        ("D1", P, "/D1"),
        ("GND", "power_in", "GND"),
    ];
    let found: BTreeSet<String> = shown("TPD6S300A", &pins, &[]).into_iter().collect();
    let expected = [
        "C_CC1 -> CC1 Contact PassGate 0.278 ohm [switch] VPWR powered",
        "C_CC1 -> GND Resistor Inner 5100 ohm [resistor] (VPWR unpowered and RPD_G1+C_CC1 joined)",
        "CC1 -> C_CC1 Diode BodyDiode [switch] always",
        "GND -> D1 Clamp Clamp [zener] always",
    ];
    for line in expected {
        assert!(found.contains(line), "{line} is not in {found:#?}");
    }
}

#[test]
fn ways_through_inner_nodes_are_one_edge() {
    let found = own(
        "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"A\", \"mid\"]\nohms = { typ = 2.0 }\n\
         on = { high = [\"G\"] }\noff = \"blocks\"\ndoc = \"D p. 2\"\n\
         [[part.circuit.resistor]]\nname = \"R\"\nbetween = [\"mid\", \"B\"]\nohms = { typ = 3.0 }\ndoc = \"D p. 2\"\n",
    );
    assert_eq!(
        found,
        ["A -> B Contact PassGate 5 ohm [switch S and resistor R] G high"]
    );
}

#[test]
fn diodes_against_each_other_are_no_way() {
    // Two transistors back to back: the contacts are one way, the body diodes none
    let one = |name: &str, ends: &str, from: &str| {
        format!(
            "[[part.circuit.switch]]\nname = \"{name}\"\nbetween = [{ends}]\non = {{ high = [\"G\"] }}\n\
             off = {{ diode_from = \"{from}\" }}\ndoc = \"D p. 2\"\n"
        )
    };
    let circuit = one("S1", "\"A\", \"mid\"", "mid") + &one("S2", "\"mid\", \"B\"", "mid");
    let found = own(&circuit);
    let contacts = found.iter().filter(|l| l.contains("Contact")).count();
    assert_eq!(contacts, 1, "{found:?}");
    assert!(
        !found
            .iter()
            .any(|l| l.contains("[switch S1 and switch S2] always"))
    );
    // A diode behind the closed half of the pair conducts while the gate is high
    assert_eq!(found.len(), 3, "{found:?}");
}

#[test]
fn a_gate_that_no_pin_drives_is_not_known_and_named() {
    let found = own(
        "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"A\", \"B\"]\non = { high = [\"en\"] }\n\
         off = \"blocks\"\ndoc = \"D p. 2\"\n\
         [[part.circuit.resistor]]\nname = \"R\"\nbetween = [\"en\", \"G\"]\nohms = { typ = 1000.0 }\ndoc = \"D p. 2\"\n",
    );
    assert_eq!(
        found,
        ["A -> B Contact PassGate [switch S] not known: the resistor R that drives en"]
    );
}

#[test]
fn a_part_without_a_circuit_costs_nothing() {
    let pins = [("A", P, "/A"), ("B", P, "/B")];
    let row: Row = ("U1", "Test:Plain", "Plain", "IC", &pins);
    let b = Bench::with_parts(&[row], &[]);
    assert_eq!(b.conduction.inner, Inner::default());
}
