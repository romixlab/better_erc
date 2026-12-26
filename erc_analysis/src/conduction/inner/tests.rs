//! Circuits of part files reduced to edges, on boards that each hold one part.

use super::*;
use crate::conduction::Between;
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

fn own_bench(circuit: &str) -> Bench {
    let pins = ["A", "B", "C", "D", "G"].map(|name| (name, P, name));
    let row: Row = ("U1", "Test:OWN1", "OWN1", "IC", &pins);
    Bench::with_parts(&[row], &[("own.toml", &file(circuit))])
}

/// A switch that conducts while `on` is high, with more keys in `more`
fn switch(name: &str, ends: [&str; 2], on: &str, more: &str) -> String {
    format!(
        "[[part.circuit.switch]]\nname = \"{name}\"\nbetween = {ends:?}\non = {{ high = [\"{on}\"] }}\noff = \"blocks\"\n\
         doc = \"D p. 2\"\n{more}\n"
    )
}

fn opens_above(volts: f64) -> String {
    format!("opens_above = {{ pins = [\"A\"], volts = {{ typ = {volts:?} }}, doc = \"D p. 3\" }}")
}

/// The one contact of a circuit: the volts it opens above, the pins it passes up to, and whether it has another limit
fn limits(circuit: &str) -> (Vec<f64>, Vec<String>, bool) {
    let b = own_bench(circuit);
    let edges: Vec<&InnerEdge> = b.conduction.inner.edges.values().collect();
    let [edge] = edges[..] else {
        panic!("one edge: {edges:?}");
    };
    let volts = edge.opens_above.iter();
    let pins = edge.passes_up_to.iter();
    (
        volts
            .map(|o| o.volts.as_ref().unwrap().typ.unwrap())
            .collect(),
        pins.map(|pin| b.board.pin(*pin).name.clone()).collect(),
        edge.has_other_limit,
    )
}

#[test]
fn ways_side_by_side_have_only_the_limits_of_both() {
    let pair = |one: &str, other: &str| {
        limits(&(switch("S1", ["A", "B"], "G", one) + &switch("S2", ["A", "B"], "C", other)))
    };
    let (six, five) = (opens_above(6.0), opens_above(5.0));
    let up_to_d = "passes_up_to = \"D\"";
    // The plain switch stays closed above 6 V, whichever of the two comes first
    assert_eq!(pair(&six, ""), (vec![], vec![], true));
    assert_eq!(pair("", &six), (vec![], vec![], true));
    assert_eq!(pair(&six, &five), (vec![], vec![], true));
    assert_eq!(pair(&six, &six), (vec![6.0], vec![], false));
    assert_eq!(pair(up_to_d, ""), (vec![], vec![], true));
    assert_eq!(
        pair(up_to_d, up_to_d),
        (vec![], vec!["D".to_owned()], false)
    );
    assert_eq!(pair("", ""), (vec![], vec![], false));
}

#[test]
fn clamps_of_different_volts_side_by_side_have_no_known_voltage() {
    let clamp = |volts: f64| {
        format!(
            "[[part.circuit.clamp]]\nfrom = \"B\"\nto = \"A\"\nvolts = {{ typ = {volts:?} }}\ndoc = \"D p. 2\"\n"
        )
    };
    let volts = |circuit: &str| {
        let b = own_bench(circuit);
        let edges: Vec<InnerEdge> = b.conduction.inner.edges.into_values().collect();
        assert_eq!(edges.len(), 1, "{edges:?}");
        edges[0].volts.as_ref().and_then(|v| v.typ)
    };
    assert_eq!(volts(&(clamp(6.0) + &clamp(6.0))), Some(6.0));
    assert_eq!(volts(&(clamp(6.0) + &clamp(9.0))), None);
}

#[test]
fn elements_in_series_keep_the_limits_of_each() {
    let more = format!("{}\npasses_up_to = \"C\"", opens_above(6.0));
    let other = format!("{}\npasses_up_to = \"D\"", opens_above(5.0));
    let found = limits(
        &(switch("S1", ["A", "mid"], "G", &more) + &switch("S2", ["mid", "B"], "G", &other)),
    );
    assert_eq!(
        found,
        (vec![6.0, 5.0], vec!["C".to_owned(), "D".to_owned()], false)
    );
}

#[test]
fn pins_that_a_search_did_not_come_to_are_not_known() {
    // Nine inner nodes that are all joined have more paths from A than the search follows; C and D come after it
    let nodes: Vec<String> = (0..9).map(|i| format!("n{i}")).collect();
    let resistor = |a: &str, b: &str| {
        format!("[[part.circuit.resistor]]\nbetween = [\"{a}\", \"{b}\"]\ndoc = \"D p. 2\"\n")
    };
    let mut circuit = resistor("A", "n0") + &resistor("n8", "B") + &resistor("C", "D");
    for (i, a) in nodes.iter().enumerate() {
        circuit.extend(nodes[i + 1..].iter().map(|b| resistor(a, b)));
    }
    let named =
        file(&circuit).replace("\"mid\"", &format!("\"mid\", \"{}\"", nodes.join("\", \"")));
    let pins = ["A", "B", "C", "D", "G"].map(|name| (name, P, name));
    let row: Row = ("U1", "Test:OWN1", "OWN1", "IC", &pins);
    let b = Bench::with_parts(&[row], &[("own.toml", &named)]);
    let part = b.board.part_by_designator("U1").unwrap();
    let between = |one: usize, other: usize| {
        let pins = &b.board.part(part).pins;
        b.conduction.between(part, pins[one], pins[other])
    };
    let Between::NotKnown(stop) = between(2, 3) else {
        panic!("C and D: {:?}", between(2, 3));
    };
    assert_eq!(stop.why, "the part has too many ways to follow them all");
    // G has no element: nothing joins it, searched or not
    assert_eq!(between(2, 4), Between::Nothing);
}
