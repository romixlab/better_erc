//! Where the things of small circuits stand, as an engineer draws them.

use super::{builtin, circuit, folded, opened};
use circuit_draw::{
    ElementState, Layout, Look, PinPlace, Placed, Remains, Side, Sides, Symbol, layout,
};
use circuit_model::id::ObjectId;
use circuit_model::kinds::Body;
use erc_model::part_circuit::PartCircuit;
use std::collections::BTreeSet;

fn pin<'a>(layout: &'a Layout, name: &str) -> &'a PinPlace {
    let found = layout.pins.iter().find(|p| p.name == name);
    found.unwrap_or_else(|| panic!("no pin {name}"))
}

fn of_symbol(layout: &Layout, test: impl Fn(Symbol) -> bool) -> Vec<&Placed> {
    let elements = layout.elements.iter();
    elements.filter(|e| test(e.symbol)).collect()
}

fn texts(layout: &Layout) -> Vec<&str> {
    layout.texts.iter().map(|t| t.text.as_str()).collect()
}

fn load_switch() -> PartCircuit {
    circuit(
        "[[part.circuit.switch]]\nbetween = [\"IN\", \"OUT\"]\non = { high = [\"EN\"] }\n\
         off = { diode_from = \"OUT\" }\ndoc = \"D p. 1\"\n\
         [[part.circuit.resistor]]\nbetween = [\"OUT\", \"GND\"]\nohms = { typ = 100.0 }\non = { low = [\"EN\"] }\n\
         doc = \"D p. 1\"\n",
    )
}

#[test]
fn a_load_switch_goes_from_left_to_right_with_its_ground_below() {
    let sides = Sides::from([
        ("OUT".to_owned(), Side::Right),
        ("GND".to_owned(), Side::Bottom),
    ]);
    let found = folded(&load_switch(), &sides);
    let sides = ["IN", "EN", "OUT", "GND"].map(|n| pin(&found, n).side);
    assert_eq!(sides, [Side::Left, Side::Left, Side::Right, Side::Bottom]);
    assert_eq!(pin(&found, "IN").at.y, pin(&found, "OUT").at.y);
    let places: BTreeSet<_> = found
        .pins
        .iter()
        .map(|p| (p.at.x.to_bits(), p.at.y.to_bits()))
        .collect();
    assert_eq!(places.len(), 4, "a place for each pin");

    let [switch] = of_symbol(&found, |s| matches!(s, Symbol::Contact(_)))[..] else {
        panic!("one switch: {:?}", found.elements);
    };
    assert_eq!(switch.symbol, Symbol::Contact(Remains::DiodeFromSecond));
    assert_eq!(switch.ends.0.y, switch.ends.1.y);
    assert!(switch.ends.0.x < switch.ends.1.x);
    let [discharge] = of_symbol(&found, |s| s == Symbol::Resistor)[..] else {
        panic!("one resistor: {:?}", found.elements);
    };
    assert_eq!(discharge.ends.0.x, discharge.ends.1.x);
    assert!(discharge.ends.0.y < discharge.ends.1.y, "ground is below");
    let [ground] = found.rails[..] else {
        panic!("one sign: {:?}", found.rails);
    };
    assert!(ground.is_ground && !ground.is_up && ground.at.y > discharge.ends.1.y);
    // The row of the switch, the lead of the resistor and its pin
    assert_eq!(found.dots.len(), 1);
    let texts = texts(&found);
    for text in ["while EN is high", "while EN is low", "100 Ω"] {
        assert!(texts.contains(&text), "{text}: {texts:?}");
    }
}

#[test]
fn a_switch_without_sides_has_its_pins_across_from_each_other() {
    let found = folded(&load_switch(), &Sides::new());
    assert_eq!(pin(&found, "IN").side, Side::Left);
    assert_eq!(pin(&found, "OUT").side, Side::Right);
    let left = Sides::from([
        ("IN".to_owned(), Side::Left),
        ("OUT".to_owned(), Side::Left),
    ]);
    let found = folded(&load_switch(), &left);
    assert_eq!(pin(&found, "OUT").side, Side::Left, "the symbol says so");
}

#[test]
fn a_translator_has_its_pull_ups_above_its_channels() {
    let found = folded(&builtin("TXS0102"), &Sides::new());
    assert_eq!(pin(&found, "VCCA").side, Side::Top);
    assert_eq!(pin(&found, "VCCB").side, Side::Top);
    let pulls = of_symbol(&found, |s| s == Symbol::Resistor);
    let [contact] = of_symbol(&found, |s| matches!(s, Symbol::Contact(_)))[..] else {
        panic!("one channel stands for both");
    };
    assert_eq!(pulls.len(), 2);
    for pull in pulls {
        // From the line up to the supply
        assert!(pull.ends.0.y < contact.ends.0.y && pull.ends.1.y < pull.ends.0.y);
        assert_eq!(pull.objects.len(), 2);
    }
    assert!(found.rails.iter().all(|r| r.is_up && !r.is_ground));
    assert!(texts(&found).contains(&"passes up to VCCA"));
}

#[test]
fn a_repeat_folds_under_a_header_and_opens() {
    let own = builtin("TXS0102");
    let once = folded(&own, &Sides::new());
    let [fold] = &once.folds[..] else {
        panic!("one repeat: {:?}", once.folds);
    };
    assert!(fold.can_fold && !fold.is_open);
    assert_eq!(fold.channels, 2);
    let header = ["2 channels", "A = A1, A2", "B = B1, B2"];
    let shown = texts(&once);
    assert!(header.iter().all(|t| shown.contains(t)), "{shown:?}");
    assert_eq!(pin(&once, "A1").at, pin(&once, "A2").at);

    let open = opened(&own, &Sides::new(), &BTreeSet::from([fold.repeat]));
    assert!(open.folds[0].is_open);
    assert_eq!(open.elements.len(), 6);
    assert_eq!(pin(&open, "A1").at.y, pin(&open, "B1").at.y, "a row each");
    assert!(pin(&open, "A1").at.y < pin(&open, "A2").at.y);
    let objects =
        |l: &Layout| -> BTreeSet<_> { l.elements.iter().flat_map(|e| e.objects.clone()).collect() };
    assert_eq!(objects(&once), objects(&open));
}

#[test]
fn a_repeat_whose_channels_are_joined_differently_stays_open() {
    let own = circuit(
        "[[part.circuit.repeat]]\nnames = { A = [\"A1\", \"A2\"], B = [\"B1\", \"B2\"] }\n\
         [[part.circuit.repeat.switch]]\nbetween = [\"A\", \"B\"]\noff = \"blocks\"\ndoc = \"D p. 1\"\n\
         [[part.circuit.resistor]]\nbetween = [\"A1\", \"GND\"]\nohms = 1e6\ndoc = \"D p. 1\"\n",
    );
    let found = folded(&own, &Sides::new());
    assert!(found.folds[0].is_open && !found.folds[0].can_fold);
    let contacts = of_symbol(&found, |s| matches!(s, Symbol::Contact(_)));
    assert_eq!(contacts.len(), 2);
}

#[test]
fn a_protector_has_its_clamps_to_the_ground() {
    let found = folded(&builtin("TPD6S300A"), &Sides::new());
    let clamps = of_symbol(&found, |s| s == Symbol::Clamp);
    assert_eq!(clamps.len(), 1);
    // The clamp goes from GND to the line
    assert!(clamps[0].ends.0.y > clamps[0].ends.1.y);
    assert_eq!(found.folds.len(), 3);
    let shown = texts(&found);
    for text in [
        "278 mΩ",
        "opens above 6 V at PORT",
        "≥ 7 V",
        "read from a figure",
    ] {
        assert!(shown.contains(&text), "{text}: {shown:?}");
    }
}

#[test]
fn a_pin_that_leaves_between_rows_is_joined_with_a_dot() {
    let own = circuit(
        "[part.circuit]\npins = [\"A\", \"COM\", \"B\", \"C\"]\n\
         [[part.circuit.switch]]\nbetween = [\"A\", \"COM\"]\noff = \"blocks\"\ndoc = \"D p. 1\"\n\
         [[part.circuit.switch]]\nbetween = [\"COM\", \"B\"]\noff = \"blocks\"\ndoc = \"D p. 1\"\n\
         [[part.circuit.switch]]\nbetween = [\"COM\", \"C\"]\noff = \"blocks\"\ndoc = \"D p. 1\"\n",
    );
    let sides = [
        ("A", Side::Left),
        ("COM", Side::Left),
        ("B", Side::Right),
        ("C", Side::Right),
    ];
    let sides = sides.map(|(name, side)| (name.to_owned(), side));
    let found = folded(&own, &Sides::from(sides));
    let y = |name| pin(&found, name).at.y;
    // The line of COM goes on up to A and down to C
    assert_eq!(y("COM"), y("B"));
    assert!(y("A") < y("COM") && y("COM") < y("C"));
    let [dot] = found.dots[..] else {
        panic!("one dot: {:?}", found.dots);
    };
    assert_eq!(dot.y, y("COM"));
    // The lines end there: two that only cross are not joined
    let ends = found
        .wires
        .iter()
        .filter(|w| w.line.p0 == dot || w.line.p1 == dot);
    assert_eq!(ends.count(), 2);
}

#[test]
fn the_side_of_a_pin_makes_no_ground_and_no_supply() {
    let own = circuit(
        "[[part.circuit.resistor]]\nbetween = [\"EN\", \"GND\"]\nohms = 1e6\ndoc = \"D p. 1\"\n\
         [[part.circuit.diode]]\nfrom = \"IN\"\nto = \"V+\"\ndoc = \"D p. 1\"\n\
         [[part.circuit.diode]]\nfrom = \"V-\"\nto = \"IN\"\ndoc = \"D p. 1\"\n",
    );
    let sides = [
        ("EN", Side::Bottom),
        ("GND", Side::Bottom),
        ("V-", Side::Bottom),
        ("IN", Side::Top),
        ("V+", Side::Bottom),
    ];
    let sides = sides.map(|(name, side)| (name.to_owned(), side));
    let found = folded(&own, &Sides::from(sides));
    let sides = ["EN", "IN", "GND", "V-", "V+"].map(|n| pin(&found, n).side);
    let expected = [
        Side::Left,
        Side::Left,
        Side::Bottom,
        Side::Bottom,
        Side::Top,
    ];
    assert_eq!(sides, expected);
    let sign = |name: &str| {
        let node = pin(&found, name).node;
        let sign = found.rails.iter().find(|r| r.node == node);
        sign.map(|r| (r.is_ground, r.is_up))
    };
    assert_eq!(sign("GND"), Some((true, false)));
    // A supply below ground: the bar of a supply, pointing down
    assert_eq!(sign("V-"), Some((false, false)));
    assert_eq!(sign("V+"), Some((false, true)));
    assert_eq!((sign("EN"), sign("IN")), (None, None));
}

#[test]
fn a_part_has_only_the_channels_of_its_own_pins() {
    let own = circuit(
        "[[part.circuit.repeat]]\nnames = { INPUT = [\"IN\", \"IN1\", \"IN2\", \"IN3\"] }\n\
         [[part.circuit.repeat.diode]]\nfrom = \"INPUT\"\nto = \"VCC\"\ndoc = \"D p. 1\"\n",
    );
    let drawn = |pins: &[&str]| {
        let look = Look {
            pins: Some(pins.iter().map(|p| (*p).to_owned()).collect()),
            ..Look::default()
        };
        layout(&own, &look)
    };
    let names = |l: &Layout| -> Vec<String> { l.pins.iter().map(|p| p.name.clone()).collect() };
    let all = folded(&own, &Sides::new());
    assert_eq!(
        (all.folds[0].channels, all.elements[0].objects.len()),
        (4, 4)
    );

    let two = drawn(&["IN1", "IN2", "VCC"]);
    assert_eq!(names(&two), ["IN1", "IN2", "VCC"]);
    let [fold] = &two.folds[..] else {
        panic!("one repeat: {:?}", two.folds);
    };
    assert_eq!((fold.channels, fold.can_fold), (2, true));
    let header = ["2 channels", "INPUT = IN1, IN2"];
    let shown = texts(&two);
    assert!(header.iter().all(|t| shown.contains(t)), "{shown:?}");
    // The ids are those of the second and the third channel
    assert_eq!(two.elements[0].objects, all.elements[0].objects[1..3]);

    let one = drawn(&["IN", "VCC"]);
    assert!(one.folds.is_empty(), "one channel needs no header");
    assert_eq!(names(&one), ["IN", "VCC"]);
    assert_eq!(one.elements[0].objects, all.elements[0].objects[..1]);
}

#[test]
fn what_works_a_switch_and_an_open_drain_stand_beside_them() {
    let own = circuit(
        "[[part.circuit.switch]]\nbetween = [\"IN\", \"OUT\"]\noff = \"blocks\"\n\
         control = { plus = \"SET\", minus = \"GND\", threshold = 1.2 }\ndoc = \"D p. 1\"\n\
         [[part.circuit.gate]]\nlogic = \"buffer\"\ninputs = [\"IN\"]\noutput = \"FLAG\"\nopen_drain = true\n\
         ground = \"GND\"\ndoc = \"D p. 1\"\n",
    );
    let found = folded(&own, &Sides::new());
    let shown = texts(&found);
    for text in ["closed above 1.2 V from GND to SET", "open drain"] {
        assert!(shown.contains(&text), "{text}: {shown:?}");
    }
}

/// Four switches, each with its own enable
const QUAD: &str = r#"[[part.circuit.repeat]]
names = { A = ["A1", "A2", "A3", "A4"], B = ["B1", "B2", "B3", "B4"], EN = ["EN1", "EN2", "EN3", "EN4"] }
[[part.circuit.repeat.switch]]
between = ["A", "B"]
ohms = { typ = 5.0 }
on = { high = ["EN"], powered = ["VCC"] }
off = "blocks"
doc = "D p. 1"
[[part.circuit.repeat.resistor]]
between = ["B", "GND"]
ohms = { typ = 100000.0 }
doc = "D p. 1"
"#;

/// [`QUAD`] in a narrow panel with these of its switches open
fn quad(open: &[usize]) -> Layout {
    let own = circuit(QUAD);
    let objects = own.flat().objects.iter();
    let switches = objects.filter(|o| matches!(o.body, Body::Switch(_)));
    let switches: Vec<ObjectId> = switches.map(|o| o.id).collect();
    let state = |id: ObjectId| match switches.iter().position(|s| *s == id) {
        Some(at) if open.contains(&at) => ElementState::Open,
        _ => ElementState::Conducts,
    };
    let look = Look {
        state: Some(&state),
        width: Some(36.0),
        ..Look::default()
    };
    layout(&own, &look)
}

#[test]
fn channels_with_one_state_are_drawn_once_and_others_beside_them() {
    let same = quad(&[]);
    let contacts = |l: &Layout| of_symbol(l, |s| matches!(s, Symbol::Contact(_))).len();
    assert_eq!(contacts(&same), 1);
    assert_eq!((same.folds[0].channels, same.folds[0].times), (4, 1));
    assert!(texts(&same).contains(&"4 channels"));

    let other = quad(&[2]);
    assert_eq!(contacts(&other), 2);
    assert_eq!((other.folds[0].channels, other.folds[0].times), (4, 2));
    let texts = texts(&other);
    assert!(texts.contains(&"4 channels in 2 states"), "{texts:?}");
    assert!(texts.contains(&"3 channels"), "{texts:?}");
    let pins: BTreeSet<_> = other.pins.iter().map(|p| p.name.as_str()).collect();
    for name in ["A1", "A2", "A3", "A4", "B3", "EN3", "VCC"] {
        assert!(pins.contains(name), "no {name}");
    }
    assert_ne!(pin(&other, "A3").at.y, pin(&other, "A1").at.y);
    assert_eq!(pin(&other, "A4").at.y, pin(&other, "A1").at.y);
}

#[test]
fn a_narrow_picture_keeps_its_width_and_gives_a_pull_a_row_of_its_own() {
    let drawn = quad(&[]);
    assert_eq!(drawn.frame.width(), 36.0);
    let [switch] = of_symbol(&drawn, |s| matches!(s, Symbol::Contact(_)))[..] else {
        panic!("one switch: {:?}", drawn.elements);
    };
    let [pull] = of_symbol(&drawn, |s| s == Symbol::Resistor)[..] else {
        panic!("one resistor: {:?}", drawn.elements);
    };
    assert_eq!(switch.ends.0.y, switch.ends.1.y);
    assert_eq!(pull.ends.0.y, pull.ends.1.y, "it lies");
    assert!(pull.rect.y0 > switch.rect.y1, "it is below the switch");
}
