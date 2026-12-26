//! Where the things of small circuits stand, as an engineer draws them.

use super::{builtin, circuit};
use circuit_draw::{Layout, PinPlace, Placed, Remains, Side, Sides, Symbol, layout, layout_open};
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
    let found = layout(&load_switch(), &sides);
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
    let found = layout(&load_switch(), &Sides::new());
    assert_eq!(pin(&found, "IN").side, Side::Left);
    assert_eq!(pin(&found, "OUT").side, Side::Right);
    let left = Sides::from([
        ("IN".to_owned(), Side::Left),
        ("OUT".to_owned(), Side::Left),
    ]);
    let found = layout(&load_switch(), &left);
    assert_eq!(pin(&found, "OUT").side, Side::Left, "the symbol says so");
}

#[test]
fn a_translator_has_its_pull_ups_above_its_channels() {
    let found = layout(&builtin("TXS0102"), &Sides::new());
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
    let folded = layout(&own, &Sides::new());
    let [fold] = &folded.folds[..] else {
        panic!("one repeat: {:?}", folded.folds);
    };
    assert!(fold.can_fold && !fold.is_open);
    assert_eq!(fold.channels, 2);
    let header = ["2 channels", "A = A1, A2", "B = B1, B2"];
    let shown = texts(&folded);
    assert!(header.iter().all(|t| shown.contains(t)), "{shown:?}");
    assert_eq!(pin(&folded, "A1").at, pin(&folded, "A2").at);

    let open = layout_open(&own, &Sides::new(), &BTreeSet::from([fold.repeat]));
    assert!(open.folds[0].is_open);
    assert_eq!(open.elements.len(), 6);
    assert_eq!(pin(&open, "A1").at.y, pin(&open, "B1").at.y, "a row each");
    assert!(pin(&open, "A1").at.y < pin(&open, "A2").at.y);
    let objects =
        |l: &Layout| -> BTreeSet<_> { l.elements.iter().flat_map(|e| e.objects.clone()).collect() };
    assert_eq!(objects(&folded), objects(&open));
}

#[test]
fn a_repeat_whose_channels_are_joined_differently_stays_open() {
    let own = circuit(
        "[[part.circuit.repeat]]\nnames = { A = [\"A1\", \"A2\"], B = [\"B1\", \"B2\"] }\n\
         [[part.circuit.repeat.switch]]\nbetween = [\"A\", \"B\"]\noff = \"blocks\"\ndoc = \"D p. 1\"\n\
         [[part.circuit.resistor]]\nbetween = [\"A1\", \"GND\"]\nohms = 1e6\ndoc = \"D p. 1\"\n",
    );
    let found = layout(&own, &Sides::new());
    assert!(found.folds[0].is_open && !found.folds[0].can_fold);
    let contacts = of_symbol(&found, |s| matches!(s, Symbol::Contact(_)));
    assert_eq!(contacts.len(), 2);
}

#[test]
fn a_protector_has_its_clamps_to_the_ground() {
    let found = layout(&builtin("TPD6S300A"), &Sides::new());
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
