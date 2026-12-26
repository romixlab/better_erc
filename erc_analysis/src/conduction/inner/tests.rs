//! Circuits of part files reduced to edges, on boards that each hold one part.

use super::*;
use crate::class::PartClasses;
use crate::conduction::{Between, Conduction};
use crate::pins::Pins;
use crate::power::Power;
use crate::power_states::tests::{Bench, Row};
use crate::value::Values;
use circuit_model::kinds::Body;
use erc_model::Board;
use erc_model::part_circuit::{PinState, ScriptAnswer, ScriptRow, ScriptTable};
use erc_model::part_data::McuPins;
use erc_parts::db::BoardParts;
use std::sync::Arc;

const P: &str = "passive";

/// The edges of U1 as text, `A -> B Kind [elements] when`, by pin names; then what stopped the reduction
fn shown(value: &str, pins: &[(&str, &str, &str)], files: &[(&str, &str)]) -> Vec<String> {
    let lib = format!("Test:{value}");
    let row: Row = ("U1", &lib, value, "IC", pins);
    let b = Bench::with_parts(&[row], files);
    lines(&b.board, &b.conduction)
}

fn lines(board: &Board, conduction: &Conduction) -> Vec<String> {
    let name = |pin: PinId| board.pin(pin).name.clone();
    let inner = &conduction.inner;
    let mut out: Vec<String> = inner
        .edges
        .iter()
        .map(|(i, inner)| {
            let e = &conduction.edges[*i];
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
    let circuit = one("S1", "\"A\", \"mid\"", "mid") + &*one("S2", "\"mid\", \"B\"", "mid");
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
        limits(&(switch("S1", ["A", "B"], "G", one) + &*switch("S2", ["A", "B"], "C", other)))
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
    assert_eq!(volts(&(clamp(6.0) + &*clamp(6.0))), Some(6.0));
    assert_eq!(volts(&(clamp(6.0) + &*clamp(9.0))), None);
}

#[test]
fn elements_in_series_keep_the_limits_of_each() {
    let more = format!("{}\npasses_up_to = \"C\"", opens_above(6.0));
    let other = format!("{}\npasses_up_to = \"D\"", opens_above(5.0));
    let found = limits(
        &(switch("S1", ["A", "mid"], "G", &more) + &*switch("S2", ["mid", "B"], "G", &other)),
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
    let mut circuit = resistor("A", "n0") + &*resistor("n8", "B") + &*resistor("C", "D");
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

/// The circuit of a part file whose nested parts are the circuits of `others`, each with its name
fn nested(circuit: &str, others: &[(&str, &str)]) -> Vec<String> {
    let mut library = format!(
        "[[part]]\nname = \"inside\"\n[part.circuit]\npins = [\"A\", \"B\", \"C\", \"D\", \"G\"]\n\
         nodes = [\"mid\", \"en\"]\n{circuit}"
    );
    for (name, text) in others {
        library.push_str(&format!("[[part]]\nname = \"{name}\"\n{text}"));
    }
    let head = file("");
    let head = head.split("[part.circuit]").next().unwrap().replace(
        "[[part.pin]]",
        "circuit = \"own.circuit.toml\"\n[[part.pin]]",
    );
    let pins = ["A", "B", "C", "D", "G"].map(|name| (name, P, name));
    let files = [("own.toml", head.as_str()), ("own.circuit.toml", &library)];
    shown("OWN1", &pins, &files)
}

fn part(name: &str, circuit: &str, pins: &str, more: &str) -> String {
    format!(
        "[[part.circuit.part]]\nname = \"{name}\"\ncircuit = \"{circuit}\"\npins = {{ {pins} }}\n{more}\n\
         doc = \"D p. 4\"\n"
    )
}

/// A switch with a resistor in series, whose value is a parameter
const CELL: &str = "[part.circuit]\npins = [\"IN\", \"OUT\", \"EN\"]\nnodes = [\"mid\"]\n\
    [[part.circuit.parameter]]\nname = \"ron\"\nvalue = { typ = 2.0, doc = \"D p. 5\" }\n\
    [[part.circuit.switch]]\nname = \"S\"\nbetween = [\"IN\", \"mid\"]\nohms = { expr = \"ron\" }\n\
    on = { high = [\"EN\"] }\noff = \"blocks\"\ndoc = \"D p. 5\"\n\
    [[part.circuit.resistor]]\nname = \"R\"\nbetween = [\"mid\", \"OUT\"]\nohms = { typ = 3.0 }\ndoc = \"D p. 5\"\n";

#[test]
fn a_nested_switch_is_in_place_with_the_name_of_its_part() {
    let one = part("X1", "cell", "IN = \"A\", OUT = \"B\", EN = \"G\"", "");
    // The second one has a resistance of its own, and an inner node of its own
    let two = part(
        "X2",
        "cell",
        "IN = \"C\", OUT = \"D\", EN = \"G\"",
        "values = { ron = 4.0 }",
    );
    assert_eq!(
        nested(&(one + &*two), &[("cell", CELL)]),
        [
            "A -> B Contact PassGate 5 ohm [switch X1.S and resistor X1.R] G high",
            "C -> D Contact PassGate 7 ohm [switch X2.S and resistor X2.R] G high",
        ]
    );
}

#[test]
fn a_part_inside_a_nested_part_is_in_place_too() {
    let outer = "[part.circuit]\npins = [\"P\", \"Q\", \"E\"]\n".to_owned()
        + &*part("Y", "cell", "IN = \"P\", OUT = \"Q\", EN = \"E\"", "");
    let found = nested(
        &part("X1", "pair", "P = \"A\", Q = \"B\", E = \"G\"", ""),
        &[("pair", &outer), ("cell", CELL)],
    );
    assert_eq!(
        found,
        ["A -> B Contact PassGate 5 ohm [switch X1.Y.S and resistor X1.Y.R] G high"]
    );
}

#[test]
fn two_pins_on_one_node_of_a_nested_part_are_joined() {
    let link = "[[part.circuit.pin]]\nname = \"P\"\nnode = \"n\"\n[[part.circuit.pin]]\nname = \"Q\"\nnode = \"n\"\n\
         [[part.circuit.node]]\nname = \"n\"\n";
    // Between two pins it is a way of its own; an inner node becomes the node of the pin
    let found = nested(
        &part("X1", "link", "P = \"A\", Q = \"B\"", ""),
        &[("link", link)],
    );
    assert_eq!(
        found,
        ["A -> B Resistor Resistor(Some(0.0)) 0 ohm [resistor X1.Q] always"]
    );
    let gate =
        part("X1", "link", "P = \"en\", Q = \"G\"", "") + &*switch("S", ["A", "B"], "en", "");
    assert_eq!(
        nested(&gate, &[("link", link)]),
        ["A -> B Contact PassGate [switch S] G high"]
    );
}

#[test]
fn a_nested_part_that_is_not_whole_is_a_stop() {
    let open = part("X1", "cell", "IN = \"A\", OUT = \"B\"", "");
    let found = nested(&open, &[("cell", CELL)]);
    assert_eq!(
        found,
        [
            "A -> B Contact PassGate 5 ohm [switch X1.S and resistor X1.R] not known: what drives X1.EN",
            "stop part X1 at A,B: its pin EN is not joined",
        ]
    );
    let unknown = "[[part.circuit.part]]\nname = \"X1\"\npart = \"OTHER\"\npins = { 1 = \"A\", 2 = \"mid\" }\n\
         doc = \"D p. 4\"\n[[part.circuit.resistor]]\nbetween = [\"mid\", \"B\"]\ndoc = \"D p. 4\"\n";
    assert_eq!(
        own(unknown),
        ["stop part X1 at A,B: what is inside OTHER is not followed"]
    );
}

fn gate(name: &str, logic: &str, inputs: &[&str], output: &str, supply: Option<&str>) -> String {
    let supply = supply.map_or(String::new(), |pin| format!("supply = \"{pin}\"\n"));
    format!(
        "[[part.circuit.gate]]\nname = \"{name}\"\nlogic = \"{logic}\"\ninputs = {inputs:?}\n\
         output = \"{output}\"\n{supply}doc = \"D p. 2\"\n"
    )
}

/// What closes a switch from A to B whose condition is `on` high, or low, behind `gates`
fn closes(level: &str, gates: &str) -> String {
    let switch = switch("S", ["A", "B"], "en", "").replace("high =", &format!("{level} ="));
    let found = own(&(switch + gates));
    let [one] = found.as_slice() else {
        panic!("one way and no stop: {found:?}");
    };
    let when = one.strip_prefix("A -> B Contact PassGate [switch S] ");
    when.unwrap_or_else(|| panic!("{one}")).to_owned()
}

#[test]
fn an_inverter_turns_the_level_of_its_pin() {
    assert_eq!(
        closes("high", &gate("I", "not", &["G"], "en", None)),
        "G low"
    );
    assert_eq!(
        closes("low", &gate("I", "not", &["G"], "en", None)),
        "G high"
    );
    assert_eq!(
        closes("low", &gate("I", "buffer", &["G"], "en", None)),
        "G low"
    );
    let two = gate("I1", "not", &["G"], "mid", None) + &*gate("I2", "not", &["mid"], "en", None);
    assert_eq!(closes("high", &two), "G high");
}

#[test]
fn gates_of_two_inputs_close_by_both_or_by_one() {
    let of = |level: &str, logic: &str| closes(level, &gate("X", logic, &["C", "D"], "en", None));
    assert_eq!(of("high", "and"), "(C high and D high)");
    assert_eq!(of("low", "and"), "(C low or D low)");
    assert_eq!(of("high", "or"), "(C high or D high)");
    assert_eq!(of("low", "or"), "(C low and D low)");
    assert_eq!(of("high", "nand"), "(C low or D low)");
    assert_eq!(of("high", "nor"), "(C low and D low)");
    assert_eq!(
        of("high", "xor"),
        "((C high and D low) or (C low and D high))"
    );
    assert_eq!(
        of("high", "xnor"),
        "((C low and D low) or (C high and D high))"
    );
}

#[test]
fn a_gate_without_its_supply_is_not_high_and_perhaps_low() {
    let inverter = gate("I", "not", &["G"], "en", Some("D"));
    assert_eq!(closes("high", &inverter), "(G low and D powered)");
    assert_eq!(
        closes("low", &inverter),
        "((G high and D powered) or (D unpowered and not known: the output of the gate I without its supply))"
    );
    // A switch that needs the same supply is never asked about that
    let with_supply = switch("S", ["A", "B"], "en", "")
        .replace("high = [\"en\"]", "low = [\"en\"], powered = [\"D\"]");
    assert_eq!(
        own(&(with_supply + &*inverter)),
        ["A -> B Contact PassGate [switch S] (G high and D powered)"]
    );
}

#[test]
fn a_loop_of_gates_ends_and_is_named() {
    let two =
        gate("I1", "or", &["mid", "G"], "en", None) + &*gate("I2", "buffer", &["en"], "mid", None);
    assert_eq!(
        closes("high", &two),
        "(not known: the level of en, which depends on itself or G high)"
    );
}

#[test]
fn what_decides_by_a_voltage_or_has_no_pull_up_is_not_known() {
    let comparator = "[[part.circuit.comparator]]\nname = \"K\"\nplus = \"G\"\nminus = \"D\"\noutput = \"mid\"\n\
         doc = \"D p. 2\"\n";
    let both = gate("X", "and", &["mid", "C"], "en", None) + comparator;
    let switch = switch("S", ["A", "B"], "en", "");
    // C low still opens it for certain
    assert!(own(&(switch + &*both)).contains(
        &"A -> B Contact PassGate [switch S] (not known: the comparator K that drives mid and C high)"
            .to_owned()
    ));
    let open = gate("X", "not", &["G"], "en", Some("D")) + "open_drain = true\n";
    assert_eq!(
        closes("high", &open),
        "not known: the gate X that drives en low only, and what makes it high"
    );
    let pull = "[[part.circuit.resistor]]\nbetween = [\"en\", \"D\"]\ndoc = \"D p. 2\"\n";
    assert_eq!(closes("high", &(open + pull)), "(G low and D powered)");
}

/// A driven output as the part files write it: a gate, and behind it the switch that lets it go
fn driver(repeat: &str, name: &str, [from, inner, to]: [&str; 3], on: &str) -> String {
    format!(
        "[[part.circuit.{repeat}gate]]\nname = \"{name}\"\nlogic = \"buffer\"\ninputs = [\"{from}\"]\n\
         output = \"{inner}\"\nsupply = \"D\"\ndoc = \"D p. 2\"\n\
         [[part.circuit.{repeat}switch]]\nbetween = [\"{inner}\", \"{to}\"]\non = {{ {on} }}\noff = \"blocks\"\n\
         doc = \"D p. 2\"\n"
    )
}

#[test]
fn a_channel_with_a_fixed_direction_drives_its_output() {
    let found = own(&gate("I", "not", &["A"], "B", Some("D")));
    assert_eq!(
        found,
        [
            "A -> B Buffer { both_ways: false } Buffered [gate I] D powered",
            "stop gate I at B,D: what flows through the output of a gate is not followed",
        ]
    );
    // Behind a switch that OE opens while it is high, from the pin that comes later in the circuit
    let found = own(&driver("", "to A", ["B", "mid", "A"], "low = [\"G\"]"));
    assert_eq!(
        found,
        [
            "B -> A Buffer { both_ways: false } Buffered [gate to A and switch] (G low and D powered)",
            "stop gate to A at A,D: what flows through the output of a gate is not followed",
        ]
    );
}

#[test]
fn a_channel_with_a_direction_pin_is_one_edge_from_its_first_side() {
    let to_b = driver(
        "",
        "to B",
        ["A", "mid", "B"],
        "high = [\"G\"], powered = [\"D\"]",
    );
    let to_a = driver(
        "",
        "to A",
        ["B", "en", "A"],
        "low = [\"G\"], powered = [\"D\"]",
    );
    for circuit in [to_b.clone() + &*to_a, to_a + &*to_b] {
        let found = own(&circuit);
        assert_eq!(found.len(), 3, "one edge and two stops: {found:?}");
        assert!(
            found[0]
                .starts_with("A -> B Buffer { both_ways: true } Buffered [gate to B and switch"),
            "{found:?}"
        );
        assert!(
            found[0].ends_with(" ((D powered and G high) or (G low and D powered))"),
            "{found:?}"
        );
    }
}

#[test]
fn channels_with_a_direction_pin_repeat() {
    let circuit = "[[part.circuit.repeat]]\nnames = { P = [\"A\", \"C\"], Q = [\"B\", \"D\"], X = [\"x1\", \"x2\"], \
         Y = [\"y1\", \"y2\"] }\n"
        .to_owned()
        + &*driver("repeat.", "to B", ["P", "X", "Q"], "high = [\"G\"]").replace("supply = \"D\"\n", "")
        + &*driver("repeat.", "to A", ["Q", "Y", "P"], "low = [\"G\"]").replace("supply = \"D\"\n", "");
    let text = file(&circuit).replace("\"mid\"", "\"x1\", \"x2\", \"y1\", \"y2\"");
    let pins = ["A", "B", "C", "D", "G"].map(|name| (name, P, name));
    let found = shown("OWN1", &pins, &[("own.toml", &text)]);
    let edges: Vec<&str> = found
        .iter()
        .filter(|l| l.contains("Buffer"))
        .map(|l| l.split(" [").next().unwrap())
        .collect();
    assert_eq!(
        edges,
        [
            "A -> B Buffer { both_ways: true } Buffered",
            "C -> D Buffer { both_ways: true } Buffered",
        ]
    );
    assert!(found[0].contains("gate to B[1]"), "{found:?}");
    assert!(found[1].contains("gate to B[2]"), "{found:?}");
}

#[test]
fn clamps_and_diodes_in_series() {
    let element = |kind: &str, name: &str, [from, to]: [&str; 2], volts: f64| {
        format!(
            "[[part.circuit.{kind}]]\nname = \"{name}\"\nfrom = \"{from}\"\nto = \"{to}\"\n\
             volts = {{ typ = {volts:?} }}\ndoc = \"D p. 2\"\n"
        )
    };
    let (there, on) = (["A", "mid"], ["mid", "B"]);
    let (back, off) = (["mid", "A"], ["B", "mid"]);
    let clamp = |ends, volts| element("clamp", "Z", ends, volts);
    let diode = |ends| element("diode", "V", ends, 0.5);
    let volts = |circuit: &str| {
        let b = own_bench(circuit);
        let edges: Vec<&InnerEdge> = b.conduction.inner.edges.values().collect();
        let [edge] = edges[..] else {
            panic!("one edge: {edges:?}");
        };
        edge.volts.as_ref().and_then(|v| v.typ)
    };
    // Two clamps the same way break down together
    let same = clamp(there, 6.0) + &*clamp(on, 5.0);
    assert_eq!(
        own(&same),
        ["A -> B Clamp Clamp [zener Z and zener Z] always"]
    );
    assert_eq!(volts(&same), Some(11.0));
    // Against each other they conduct either way above a voltage, which no edge says
    assert_eq!(
        own(&(clamp(there, 6.0) + &*clamp(off, 6.0))),
        [
            "stop zener Z at A,B: clamps against each other conduct either way, but only above a voltage"
        ]
    );
    // A diode the same way blocks the breakdown: the two are a diode, without the voltage of the clamp
    let with_diode = clamp(there, 6.0) + &*diode(on);
    assert_eq!(
        own(&with_diode),
        ["A -> B Diode BodyDiode [zener Z and diode V] always"]
    );
    assert_eq!(volts(&with_diode), None);
    assert_eq!(
        own(&(clamp(back, 6.0) + &*diode(on))),
        ["stop zener Z at A,B: a clamp against a diode conducts one way, but only above a voltage"]
    );
    assert_eq!(volts(&(diode(there) + &*diode(on))), Some(1.0));
    assert_eq!(own(&(diode(there) + &*diode(off))), Vec::<String>::new());
}

/// The lines of [`own`] in the order of the alphabet
fn sorted(circuit: &str) -> Vec<String> {
    let mut found = own(circuit);
    found.sort();
    found
}

/// What the reduction makes of a circuit after a change that no part file can state
fn changed(circuit: &str, change: &dyn Fn(&PartCircuit) -> PartCircuit) -> Vec<String> {
    let board = own_bench(circuit).board;
    let view = board.view(None);
    let files = [("own.toml".to_owned(), file(circuit))];
    let mut data = BoardParts::of(view, &files.into_iter().collect()).entries;
    for entry in data.values_mut() {
        let circuit = entry.data.circuit.as_deref().map(change);
        entry.data.circuit = circuit.map(Arc::new);
    }
    let classes = PartClasses::of(&board);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let pins = Pins::of(view, &classes, &power, &data, &McuPins::default());
    let graph = Conduction::with_circuits(view, &classes, &values, &power, &pins, &data);
    lines(&board, &graph)
}

fn rest(ends: [&str; 2], on: &str, more: &str) -> String {
    format!(
        "[[part.circuit.rest]]\nbetween = {ends:?}\nclosed = {{ high = [\"{on}\"] }}\n{more}\ndoc = \"D p. 6\"\n"
    )
}

fn resistor(ends: [&str; 2], ohms: f64) -> String {
    format!(
        "[[part.circuit.resistor]]\nname = \"R\"\nbetween = {ends:?}\nohms = {{ typ = {ohms:?} }}\ndoc = \"D p. 2\"\n"
    )
}

const BLOCKS: &str = "otherwise = \"blocks\"";

#[test]
fn a_rest_at_an_inner_node_is_in_series_with_the_elements() {
    assert_eq!(
        own(&(rest(["A", "mid"], "G", BLOCKS) + &*resistor(["mid", "B"], 3.0))),
        ["A -> B Contact PassGate [rest and resistor R] G high"]
    );
    let diode = rest(["A", "mid"], "G", "otherwise = { diode_from = \"mid\" }");
    assert_eq!(
        sorted(&(diode + &*resistor(["mid", "B"], 3.0))),
        [
            "A -> B Contact PassGate [rest and resistor R] G high",
            "B -> A Diode BodyDiode [resistor R and rest] always",
        ]
    );
}

#[test]
fn a_rest_gives_the_condition_that_is_not_known_and_adds_to_one_that_is() {
    let stated = rest(["A", "B"], "C", BLOCKS);
    let with = |on: &str| own(&(switch("S", ["A", "B"], on, "") + &*stated));
    assert_eq!(
        with("C"),
        ["A -> B Contact PassGate [switch S] C high"],
        "it repeats the switch"
    );
    assert_eq!(
        with("G"),
        ["A -> B Contact PassGate [switch S and rest] (G high or C high)"]
    );
    // Nothing drives `en`
    assert_eq!(
        with("en"),
        ["A -> B Contact PassGate [switch S and rest] C high"]
    );
    let two = switch("S1", ["A", "mid"], "en", "") + &*switch("S2", ["mid", "B"], "G", "");
    assert_eq!(
        own(&(two + &*stated)),
        ["A -> B Contact PassGate [switch S1 and switch S2 and rest] C high"]
    );
    assert_eq!(
        own(&(stated + &*rest(["A", "B"], "D", BLOCKS))),
        ["A -> B Contact PassGate [rest and rest] (C high or D high)"]
    );
}

#[test]
fn a_rest_without_otherwise_leaves_diodes_that_are_not_known() {
    let left = "not known: what the rest does while it is off";
    assert_eq!(
        sorted(&rest(["A", "B"], "G", "")),
        [
            "A -> B Contact PassGate [rest] G high".to_owned(),
            format!("A -> B Diode Inner [rest] {left}"),
            format!("B -> A Diode Inner [rest] {left}"),
        ]
    );
    // What it states of the open state stands for what the switch leaves out
    let open = switch("S", ["A", "B"], "G", "").replace("off = \"blocks\"\n", "");
    assert_eq!(own(&open).len(), 3);
    assert_eq!(
        own(&(open.clone() + &*rest(["A", "B"], "G", BLOCKS))),
        ["A -> B Contact PassGate [switch S] G high"]
    );
    let diode = rest(["A", "B"], "G", "otherwise = { diode_from = \"B\" }");
    assert_eq!(
        sorted(&(open + &*diode)),
        [
            "A -> B Contact PassGate [switch S] G high",
            "B -> A Diode BodyDiode [rest] always",
        ]
    );
}

#[test]
fn the_contact_of_a_script_is_in_series_and_beside_others() {
    // E closes X to Y, and says nothing else
    let table = ScriptTable {
        pins: vec!["E".to_owned()],
        pairs: vec![("X".to_owned(), "Y".to_owned())],
        rows: [
            (PinState::High, ScriptAnswer::Closed),
            (PinState::Low, ScriptAnswer::Open),
            (PinState::Unknown, ScriptAnswer::Unknown),
            (PinState::Unpowered, ScriptAnswer::Open),
        ]
        .map(|(state, answer)| ScriptRow {
            states: vec![state],
            answers: vec![answer],
        })
        .into(),
    };
    let run = |circuit: &str| {
        let scripted = "[[part.circuit.scripted]]\nname = \"K\"\npins = { X = \"A\", Y = \"mid\", E = \"G\" }\n\
             script = \"fn rest(pin) { #{} }\"\ndoc = \"D p. 7\"\n";
        let whole = format!("{circuit}{scripted}{}", resistor(["mid", "B"], 3.0));
        changed(&whole, &|circuit| {
            circuit.clone().with_scripts(&|_| Ok(table.clone()))
        })
    };
    assert_eq!(
        run(""),
        ["A -> B Contact PassGate [scripted K and resistor R] G high"]
    );
    let beside = run(&switch("S", ["A", "mid"], "C", ""));
    let [one] = beside.as_slice() else {
        panic!("one way: {beside:?}");
    };
    for part in [
        "A -> B Contact PassGate",
        "scripted K",
        "switch S",
        "C high",
        "G high",
        " or ",
    ] {
        assert!(one.contains(part), "{part} is not in {one}");
    }
}

#[test]
fn the_junctions_of_a_bipolar_transistor_are_diodes() {
    let of = |polarity: &str| {
        sorted(&format!(
            "[[part.circuit.bjt]]\nname = \"Q\"\npolarity = \"{polarity}\"\ncollector = \"A\"\nbase = \"G\"\n\
             emitter = \"B\"\ndoc = \"D p. 2\"\n"
        ))
    };
    assert_eq!(
        of("npn"),
        [
            "A -> B Contact PassGate [bjt Q] G high",
            "G -> A Diode BodyDiode [bjt Q] always",
            "G -> B Diode BodyDiode [bjt Q] always",
        ]
    );
    assert_eq!(
        of("pnp"),
        [
            "A -> B Contact PassGate [bjt Q] G low",
            "A -> G Diode BodyDiode [bjt Q] always",
            "B -> G Diode BodyDiode [bjt Q] always",
        ]
    );
}

fn fet(channel: &str, build: &str) -> String {
    format!(
        "[[part.circuit.fet]]\nname = \"M\"\nchannel = \"{channel}\"\nbuild = \"{build}\"\ndrain = \"A\"\n\
         gate = \"G\"\nsource = \"B\"\ndoc = \"D p. 2\"\n"
    )
}

#[test]
fn the_gate_of_a_junction_transistor_is_a_diode_to_both_ends() {
    let contact =
        "A -> B Contact PassGate [fet M] not known: the fet M conducts without a gate voltage";
    assert_eq!(
        sorted(&fet("n", "junction")),
        [
            contact,
            "G -> A Diode BodyDiode [fet M] always",
            "G -> B Diode BodyDiode [fet M] always",
        ]
    );
    assert_eq!(
        sorted(&fet("p", "junction")),
        [
            contact,
            "A -> G Diode BodyDiode [fet M] always",
            "B -> G Diode BodyDiode [fet M] always",
        ]
    );
}

#[test]
fn an_element_of_an_unknown_kind_may_join_all_pins() {
    let found = changed("", &|circuit| {
        let mut drawn = circuit.drawn().clone();
        let mut object = Object::new(Body::Unknown {
            kind: "memristor".to_owned(),
            class: 999,
        });
        object.id = ObjectId::derived(&["memristor"]);
        drawn.objects.push(object);
        PartCircuit::new(drawn, circuit.nested().clone()).unwrap()
    });
    assert_eq!(
        found,
        ["stop memristor at A,B,C,D,G: this version does not know its kind"]
    );
}

#[test]
fn an_open_switch_leaves_its_resistance() {
    let leaky = |name: &str, ends, on: &str| switch(name, ends, on, "off_ohms = { typ = 1e6 }");
    assert_eq!(
        sorted(&leaky("S", ["A", "B"], "G")),
        [
            "A -> B Contact PassGate [switch S] G high",
            "A -> B Resistor Resistor(Some(1000000.0)) 1000000 ohm [switch S] always",
        ]
    );
    // One open switch of two in series leaves a resistor, and no contact
    let found = sorted(&(leaky("S1", ["A", "mid"], "G") + &*leaky("S2", ["mid", "B"], "C")));
    let [contact, resistor] = found.as_slice() else {
        panic!("a contact and a resistor: {found:?}");
    };
    assert_eq!(
        contact,
        "A -> B Contact PassGate [switch S1 and switch S2] (G high and C high)"
    );
    assert!(
        resistor.starts_with("A -> B Resistor Resistor(None) [") && resistor.ends_with(" always"),
        "{resistor}"
    );
}

/// The contact of a circuit on a symbol with these pins, each with its net
fn contact(pins: &[(&str, &str)], circuit: &str) -> InnerEdge {
    let pins: Vec<(&str, &str, &str)> = pins.iter().map(|(name, net)| (*name, P, *net)).collect();
    let row: Row = ("U1", "Test:OWN1", "OWN1", "IC", &pins);
    let b = Bench::with_parts(&[row], &[("own.toml", &file(circuit))]);
    let mut edges = b.conduction.inner.edges.into_values();
    edges.find(|e| e.kind == Kind::Contact).expect("a contact")
}

#[test]
fn a_limit_whose_pin_the_symbol_lacks_is_another_limit() {
    let whole = [
        ("A", "/A"),
        ("B", "/B"),
        ("C", "/C"),
        ("D", "/D"),
        ("G", "/G"),
    ];
    let without = [("A", "/A"), ("B", "/B"), ("G", "/G")];
    let watched =
        "opens_above = { pins = [\"A\", \"C\"], volts = { typ = 6.0 }, doc = \"D p. 3\" }";
    let chosen = "[part.circuit.switch.opens_above]\npins = [\"A\"]\nset_by = \"D\"\n\
                  volts = [{ ohms = 20e3, typ = 6.0 }]\ndoc = \"D p. 3\"";
    for more in [watched, chosen] {
        let circuit = switch("S", ["A", "B"], "G", more);
        assert!(!contact(&whole, &circuit).has_other_limit, "{more}");
        assert!(contact(&without, &circuit).has_other_limit, "{more}");
    }
}

#[test]
fn an_n_channel_between_two_lines_passes_less_than_its_gate_voltage() {
    let lines = [("A", "/A"), ("B", "/B"), ("G", "/G")];
    let to_ground = [("A", "/A"), ("B", "GND"), ("G", "/G")];
    let (n, p) = (fet("n", "enhancement"), fet("p", "enhancement"));
    assert!(contact(&lines, &n).has_other_limit);
    assert!(!contact(&to_ground, &n).has_other_limit);
    assert!(!contact(&lines, &p).has_other_limit);
}

#[test]
fn ways_side_by_side_have_no_resistance_unless_one_is_a_short() {
    let two = |one: f64, other: f64| {
        let found = own(&(resistor(["A", "B"], one) + &*resistor(["A", "B"], other)));
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].clone()
    };
    // Two of 5 ohm are 2.5 ohm
    assert!(two(5.0, 5.0).starts_with("A -> B Resistor Resistor(None) ["));
    for short in [two(0.0, 5.0), two(5.0, 0.0)] {
        assert!(short.contains(" 0 ohm "), "{short}");
    }
}

#[test]
fn a_gate_does_not_drive_its_own_supply() {
    let inverter = gate("I", "not", &["A"], "mid", Some("D"));
    assert_eq!(
        own(&(inverter + &*resistor(["mid", "D"], 1000.0))),
        Vec::<String>::new()
    );
}

#[test]
fn a_pull_up_to_another_supply_may_make_an_output_high() {
    let inverter = gate("I", "not", &["G"], "en", Some("D"));
    let circuit = switch("S", ["A", "B"], "en", "") + &*inverter;
    let with = |supply: &str| own(&(circuit.clone() + &*resistor(["en", supply], 1000.0)));
    let own_supply = "A -> B Contact PassGate [switch S] (G low and D powered)".to_owned();
    assert_eq!(with("D"), [own_supply]);
    let other = "A -> B Contact PassGate [switch S] ((G low and D powered) or (D unpowered and not known: the output \
                 of the gate I without its supply))"
        .to_owned();
    let found = with("C");
    assert!(found.contains(&other), "{found:?}");
}

#[test]
fn pins_of_one_node_on_different_nets_are_joined_by_the_chip() {
    // C and D are two pins of one node
    let text = file("[[part.circuit.pin]]\nname = \"D\"\nnode = \"C\"\n").replace(
        "pins = [\"A\", \"B\", \"C\", \"D\", \"G\"]",
        "pins = [\"A\", \"B\", \"C\", \"G\"]",
    );
    let on = |pins: &[(&str, &str, &str)]| shown("OWN1", pins, &[("own.toml", &text)]);
    let found = on(&[("C", P, "/C"), ("D", P, "/D")]);
    let [stop] = found.as_slice() else {
        panic!("one stop: {found:?}");
    };
    assert!(stop.starts_with("stop pin "), "{stop}");
    assert!(stop.ends_with(" at C,D: the chip joins them"), "{stop}");
    assert_eq!(on(&[("C", P, "/C"), ("D", P, "/C")]), Vec::<String>::new());
    assert_eq!(on(&[("C", P, "/C")]), Vec::<String>::new());
}

#[test]
fn each_element_has_a_condition_of_its_own() {
    // The switch and its diode; a resistor that is on no way; a rest
    let circuit = switch("S", ["A", "B"], "G", "")
        .replace("off = \"blocks\"", "off = { diode_from = \"B\" }")
        + &*resistor(["C", "mid"], 3.0)
        + &*rest(["C", "D"], "A", BLOCKS);
    let b = own_bench(&circuit);
    let part = b.board.part_by_designator("U1").unwrap();
    let name = |pin: PinId| b.board.pin(pin).name.clone();
    let conditions = b.conduction.inner.conditions[&part].values();
    let mut conditions: Vec<String> = conditions.map(|when| text(when, &name)).collect();
    conditions.sort();
    assert_eq!(conditions, ["A high", "G high", "always"]);
    let found: Vec<&str> = b.conduction.inner.found[&part]
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(found, ["A", "B", "C", "D", "G"]);
}
