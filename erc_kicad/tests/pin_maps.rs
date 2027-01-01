//! Pin maps and variants with a symbol of their own (KiCad after 10)

use erc_kicad::project::read;
use erc_model::{Board, DirFiles, ImportOptions, MemFiles, PartId, PinMapMode};
use std::path::Path;

fn sheet(name: &str) -> Board {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let main = format!("{name}.kicad_sch");
    let read = read(&DirFiles(dir), &main, &ImportOptions::default()).unwrap();
    // Every token of the newer format is known
    let notes = format!("{:?}", read.notes);
    for token in ["pin_map", "associated_footprints", "symbol_override"] {
        assert!(!notes.contains(token), "{notes}");
    }
    read.design.boards.into_iter().next().unwrap()
}

/// The part's pins as `number name net`
fn pins(b: &Board, part: PartId) -> Vec<String> {
    let mut pins: Vec<String> = b
        .part(part)
        .pins
        .iter()
        .map(|p| {
            let pin = b.pin(*p);
            let net = pin.net.map_or("-", |n| b.net(n).name.as_str());
            format!("{} {} {net}", pin.number, pin.name)
        })
        .filter(|p| !p.contains(" NC "))
        .collect();
    pins.sort();
    pins
}

#[test]
fn pins_have_the_numbers_of_their_pads() {
    let b = sheet("lib-16_pin_maps");
    let of = |part: &str| pins(&b, b.part_by_designator(part).unwrap());
    assert_eq!(
        of("U1"),
        [
            "1 IN /VIN",
            "2 IN /VIN",
            "3 GND /GND",
            "4 EN /EN",
            "6 OUT /VOUT"
        ]
    );
    assert_eq!(
        of("U2"),
        ["1 IN /VIN", "2 GND /GND", "5 OUT /VOUT", "9 EN /EN"]
    );
    // Two pins on one pad stay two pins, each with its net
    assert_eq!(
        of("U3"),
        ["1 EN /EN", "1 IN /VIN", "2 GND /GND", "5 OUT /VOUT"]
    );
    assert_eq!(
        of("U4"),
        ["1 IN /VIN", "2 GND /GND", "4 EN /EN", "5 OUT /VOUT"]
    );
}

#[test]
fn a_drawn_pin_finds_its_pads() {
    let b = sheet("lib-16_pin_maps");
    let sheets = &b.geometry.as_ref().unwrap().sheets;
    let u1 = sheets[0].symbols.iter().find(|s| s.reference == "U1");
    let input = &u1.unwrap().pins[0];
    assert_eq!(input.number, "1");
    assert_eq!(input.numbers(), ["1", "2"]);
}

#[test]
fn a_variant_has_a_symbol_of_its_own() {
    let b = sheet("lib-32_variant_pins");
    let symbol = |part: &str| {
        let part = b.part(b.part_by_designator(part).unwrap());
        let id = part.variants[0].symbol.unwrap();
        b.symbols[id.index()].name.clone()
    };
    assert_eq!(symbol("U1"), "Fixture:LDO_EN1");
    assert_eq!(symbol("U2"), "Fixture:LDO_SAME");
}

/// A part of two units: unit 1 picks the map `B` and its variant none, unit 2 does as unit 1
#[test]
fn a_unit_follows_the_first() {
    let root = "3b160000-0000-4000-8000-000000000000";
    let unit = |n: u32, own: &str, variant: &str| {
        format!(
            r#"(symbol (lib_id "T:DUAL") (at {n}00 50.8 0) (unit {n}) (in_bom yes) (on_board yes) (dnp no)
                (uuid "3b160000-0000-4000-8000-00000000000{n}") (property "Reference" "U1" (at 0 0 0))
                (property "Value" "DUAL" (at 0 0 0)) (pin_map_override {own})
                (instances (project "t" (path "/{root}" (reference "U1") (unit {n})
                    (variant (name "V") (pin_map_override {variant}))))))"#
        )
    };
    let text = format!(
        r#"(kicad_sch (version 20260722) (generator "eeschema") (uuid "{root}") (paper "A4")
            (lib_symbols (symbol "T:DUAL" (in_bom yes) (on_board yes)
                (property "Reference" "U" (at 0 0 0)) (property "Value" "DUAL" (at 0 0 0))
                (pin_maps (pin_map "B" (entry "1" "7") (entry "2" "8")))
                (symbol "DUAL_1_1" (pin passive line (at 0 0 0) (length 1.27) (name "A") (number "1")))
                (symbol "DUAL_2_1" (pin passive line (at 0 0 0) (length 1.27) (name "B") (number "2")))))
            {} {})"#,
        unit(2, "(mode delegate)", "(mode delegate)"),
        unit(1, r#"(mode named_map) (map "B")"#, "(mode identity)"),
    );
    let files = MemFiles::default().with("t.kicad_sch", text);
    let read = read(&files, "t.kicad_sch", &ImportOptions::default()).unwrap();
    let b = &read.design.boards[0];
    let part = b.part_by_designator("U1").unwrap();
    let numbers = pins(b, part).join(" ");
    assert!(
        numbers.contains("7 A ") && numbers.contains("8 B "),
        "{numbers}"
    );
    let named = PinMapMode::Named("B".to_owned());
    assert!(b.part(part).units.iter().all(|u| u.pin_map.mode == named));
    let variant = &b.part(part).variants[0];
    assert_eq!(variant.pin_map.mode, PinMapMode::Identity);
}
