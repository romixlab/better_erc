//! What holds of every layout: of the built-in circuits, folded and open, and of ones made to be hard.

use super::{builtin, circuit};
use circuit_draw::{ElementState, Layout, Look, Side, Sides, Symbol, layout};
use circuit_model::circuit::Object;
use circuit_model::id::ObjectId;
use circuit_model::kinds::{Body, Target};
use circuit_model::text;
use erc_model::part_circuit::PartCircuit;
use erc_parts::db::builtin_circuits;
use paint_list::kurbo::{Line, Point, Rect};
use std::collections::{BTreeMap, BTreeSet};

const NEAR: f64 = 1e-6;

/// Whether a point is on a line that runs along an axis
fn is_on(line: &Line, p: Point) -> bool {
    let r = Rect::from_points(line.p0, line.p1).inflate(NEAR, NEAR);
    r.contains(p)
}

/// Whether two lines share a point other than one where they plainly cross
fn is_touching(a: &Line, b: &Line) -> bool {
    is_on(a, b.p0) || is_on(a, b.p1) || is_on(b, a.p0) || is_on(b, a.p1)
}

/// Whether the insides of two boxes meet
fn is_over(a: Rect, b: Rect) -> bool {
    a.x0 + NEAR < b.x1 && b.x0 + NEAR < a.x1 && a.y0 + NEAR < b.y1 && b.y0 + NEAR < a.y1
}

fn terminals(object: &Object) -> usize {
    let mut count = 0;
    object.body.clone().refs(&mut |target, _| {
        count += usize::from(matches!(target, Target::Terminal(_)));
    });
    count
}

/// What is wrong with a layout
fn faults(circuit: &PartCircuit, layout: &Layout) -> Vec<String> {
    let mut out = Vec::new();
    let name = |id: ObjectId| circuit.name_of(&id.into()).to_owned();
    for (i, wire) in layout.wires.iter().enumerate() {
        let (a, b) = (wire.line.p0, wire.line.p1);
        if (a.x - b.x).abs() > NEAR && (a.y - b.y).abs() > NEAR {
            out.push(format!("a line of {} is slanted", name(wire.node)));
        }
        let own = Rect::from_points(a, b).inflate(2.0 * NEAR, 2.0 * NEAR);
        for element in &layout.elements {
            if is_over(own, element.rect.inflate(-0.01, -0.01)) {
                let what = name(element.object);
                out.push(format!("a line of {} is in {what}", name(wire.node)));
            }
        }
        for text in &layout.texts {
            if is_over(own, text.rect()) {
                out.push(format!(
                    "a line of {} is in `{}`",
                    name(wire.node),
                    text.text
                ));
            }
        }
        for other in layout.wires.iter().skip(i + 1) {
            if other.node != wire.node && is_touching(&wire.line, &other.line) {
                let names = (name(wire.node), name(other.node));
                out.push(format!("lines of {} and {} touch", names.0, names.1));
            }
        }
    }
    for (i, element) in layout.elements.iter().enumerate() {
        if !layout.frame.contains_rect(element.rect) {
            out.push(format!("{} leaves the frame", name(element.object)));
        }
        for other in layout.elements.iter().skip(i + 1) {
            if is_over(element.rect, other.rect) {
                out.push(format!(
                    "elements {i} and {} are over each other",
                    name(other.object)
                ));
            }
        }
        let is_box = element.symbol == Symbol::Block;
        for text in layout.texts.iter().filter(|_| !is_box) {
            if is_over(element.rect, text.rect()) {
                out.push(format!("`{}` is in {}", text.text, name(element.object)));
            }
        }
    }
    for (i, text) in layout.texts.iter().enumerate() {
        for other in layout.texts.iter().skip(i + 1) {
            if is_over(text.rect(), other.rect()) {
                out.push(format!("`{}` is over `{}`", text.text, other.text));
            }
        }
    }
    out.extend(missing(circuit, layout));
    out.extend(loose(layout, &name));
    out
}

/// Pins and elements of the circuit that are not in the layout, or there twice
fn missing(circuit: &PartCircuit, layout: &Layout) -> Vec<String> {
    let mut out = Vec::new();
    let mut pins: Vec<&str> = layout.pins.iter().map(|p| p.name.as_str()).collect();
    let mut expected: Vec<&str> = circuit
        .flat()
        .pins()
        .map(|(o, _)| o.name.as_str())
        .collect();
    pins.sort_unstable();
    expected.sort_unstable();
    if pins != expected {
        out.push(format!("pins {pins:?} for {expected:?}"));
    }
    let mut objects: Vec<ObjectId> = layout.left_out.clone();
    objects.extend(layout.elements.iter().flat_map(|e| &e.objects));
    objects.sort_unstable();
    let own = circuit.flat().objects.iter().filter(|o| {
        !o.body.is_drawing() && !matches!(o.body, Body::Pin(_) | Body::Node(_) | Body::Parameter(_))
    });
    let mut expected: Vec<ObjectId> = own.map(|o| o.id).collect();
    expected.sort_unstable();
    if objects != expected {
        out.push(format!("{} elements for {}", objects.len(), expected.len()));
    }
    for id in &layout.left_out {
        let object = circuit
            .flat()
            .object(*id)
            .expect("an object of the circuit");
        if terminals(object) > 0 {
            out.push(format!("{} is left out", object.body.word()));
        }
    }
    out
}

/// Nodes whose lines are in pieces, and ends of symbols that no line of their node reaches. A sign and a pin at the top
/// or the bottom join what is at them.
fn loose(layout: &Layout, name: &dyn Fn(ObjectId) -> String) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines: BTreeMap<ObjectId, Vec<Line>> = BTreeMap::new();
    for wire in &layout.wires {
        lines.entry(wire.node).or_default().push(wire.line);
    }
    for element in layout.elements.iter().filter(|e| e.symbol != Symbol::Block) {
        for (node, end) in [
            (element.nodes[0], element.ends.0),
            (element.nodes[1], element.ends.1),
        ] {
            let own = lines.get(&node).into_iter().flatten();
            if !own.into_iter().any(|l| is_on(l, end)) {
                out.push(format!("no line of {} at its element", name(node)));
            }
        }
    }
    for (node, lines) in &lines {
        let signs = layout
            .rails
            .iter()
            .filter(|r| r.node == *node)
            .map(|r| r.at);
        let edges = layout
            .pins
            .iter()
            .filter(|p| matches!(p.side, Side::Top | Side::Bottom));
        let joints: Vec<Point> = signs.chain(edges.map(|p| p.at)).collect();
        let is_joint = |l: &Line| joints.iter().any(|j| is_on(l, *j));
        let mut open = vec![0];
        let mut seen = BTreeSet::from([0]);
        while let Some(i) = open.pop() {
            for (k, other) in lines.iter().enumerate() {
                let is_joined =
                    is_touching(&lines[i], other) || (is_joint(&lines[i]) && is_joint(other));
                if is_joined && seen.insert(k) {
                    open.push(k);
                }
            }
        }
        if seen.len() != lines.len() {
            out.push(format!("the lines of {} are in pieces", name(*node)));
        }
    }
    out
}

/// No sides, all pins on one side, and every other pin on the right
fn all_sides(circuit: &PartCircuit) -> Vec<Sides> {
    let names: Vec<String> = circuit.flat().pins().map(|(o, _)| o.name.clone()).collect();
    let on = |side: &dyn Fn(usize) -> Side| -> Sides {
        let pins = names.iter().enumerate();
        pins.map(|(i, name)| (name.clone(), side(i))).collect()
    };
    let turns = [Side::Left, Side::Right, Side::Top, Side::Bottom];
    vec![
        Sides::new(),
        on(&|_| Side::Left),
        on(&|_| Side::Right),
        on(&|i| turns[i % 2]),
        on(&|i| turns[i % 4]),
    ]
}

/// Without a limit, for the default width of a panel, and for next to nothing
const WIDTHS: [Option<f64>; 3] = [None, Some(NARROW), Some(12.0)];
/// About a side panel at the size of small text, millimetres
const NARROW: f64 = 36.0;

fn assert_drawn_well(what: &str, circuit: &PartCircuit) {
    let repeats = circuit.drawn().objects.iter();
    let repeats = repeats.filter(|o| matches!(o.body, Body::Repeat(_)));
    let all: BTreeSet<ObjectId> = repeats.map(|o| o.id).collect();
    // Every third object is open, so that the channels of a repeat differ
    let numbers: BTreeMap<ObjectId, usize> = {
        let objects = circuit.flat().objects.iter().enumerate();
        objects.map(|(i, o)| (o.id, i)).collect()
    };
    let mixed = |id: ObjectId| match numbers[&id] % 3 {
        0 => ElementState::Open,
        _ => ElementState::Conducts,
    };
    for (i, sides) in all_sides(circuit).into_iter().enumerate() {
        for width in WIDTHS {
            let once = Look {
                sides: sides.clone(),
                width,
                ..Look::default()
            };
            let by_state = Look {
                state: Some(&mixed),
                ..once.clone()
            };
            let open = Look {
                open: all.clone(),
                ..once.clone()
            };
            for (how, look) in [("once", once), ("by state", by_state), ("open", open)] {
                let drawn = layout(circuit, &look);
                assert_eq!(drawn, layout(circuit, &look), "{what}: another layout");
                let faults = faults(circuit, &drawn);
                assert!(
                    faults.is_empty(),
                    "{what}, {how}, sides {i}, width {width:?}:\n{}",
                    faults.join("\n")
                );
            }
        }
    }
}

#[test]
fn every_builtin_circuit_is_drawn_without_a_clash() {
    let names = builtin_circuits();
    assert!(names.len() >= 3, "{names:?}");
    for name in names {
        assert_drawn_well(name, &builtin(name));
    }
}

#[test]
fn a_multiplexer_a_gate_and_a_chain_are_drawn_without_a_clash() {
    let multiplexer = "[[part.circuit.repeat]]\nnames = { S = [\"S0\", \"S1\", \"S2\", \"S3\"] }\n\
        [[part.circuit.repeat.switch]]\nbetween = [\"COM\", \"S\"]\noff = \"blocks\"\ndoc = \"D p. 1\"\n\
        [[part.circuit.clamp]]\nfrom = \"GND\"\nto = \"VCC\"\nvolts = 7.0\ndoc = \"D p. 1\"\n";
    let gate = "[part.circuit]\npins = [\"A\", \"B\", \"IN\", \"OUT\", \"VCC\", \"GND\"]\nnodes = [\"G\", \"MID\"]\n\
        [[part.circuit.gate]]\nlogic = \"and\"\ninputs = [\"A\", \"B\"]\noutput = \"G\"\nsupply = \"VCC\"\nground = \"GND\"\n\
        doc = \"D p. 1\"\n\
        [[part.circuit.resistor]]\nbetween = [\"A\", \"GND\"]\nohms = 1e6\ndoc = \"D p. 1\"\n\
        [[part.circuit.switch]]\nbetween = [\"IN\", \"MID\"]\non = { high = [\"G\"] }\noff = { diode_from = \"MID\" }\n\
        doc = \"D p. 1\"\n\
        [[part.circuit.switch]]\nbetween = [\"MID\", \"OUT\"]\non = { high = [\"G\"] }\noff = { diode_from = \"MID\" }\n\
        doc = \"D p. 1\"\n";
    let crossed = "[[part.circuit.switch]]\nbetween = [\"A\", \"C\"]\ndoc = \"D p. 1\"\n\
        [[part.circuit.switch]]\nbetween = [\"B\", \"D\"]\ndoc = \"D p. 1\"\n\
        [[part.circuit.switch]]\nbetween = [\"A\", \"D\"]\ndoc = \"D p. 1\"\n\
        [[part.circuit.switch]]\nbetween = [\"B\", \"C\"]\ndoc = \"D p. 1\"\n\
        [[part.circuit.switch]]\nbetween = [\"A\", \"B\"]\ndoc = \"D p. 1\"\n";
    for (what, text) in [
        ("multiplexer", multiplexer),
        ("gate", gate),
        ("crossed", crossed),
    ] {
        assert_drawn_well(what, &circuit(text));
    }
}

#[test]
fn every_kind_of_element_has_a_place() {
    let text = include_str!("../../../circuit_model/tests/data/everything.toml");
    for circuit in text::read(text).unwrap().library.circuits {
        let name = circuit.name.clone();
        let circuit = PartCircuit::new(circuit, BTreeMap::new()).unwrap();
        assert_drawn_well(&name, &circuit);
    }
}
