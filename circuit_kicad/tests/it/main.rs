use circuit_kicad::{Error, Imported, import};
use circuit_model::meaning::differences;
use circuit_model::text::{read, write};
use circuit_model::*;
use erc_model::MemFiles;

const SHEET: &str = include_str!("../data/loadswitch.kicad_sch");
const NETLIST: &str = include_str!("../../../circuit_spice/tests/data/loadswitch.lib");

fn one(sheet: &str) -> Imported {
    let files = MemFiles::default().with("loadswitch.kicad_sch", sheet);
    import(&files, "loadswitch.kicad_sch").unwrap_or_else(|e| panic!("{e}"))
}

fn device<'a>(i: &'a Imported, name: &str) -> &'a Object {
    i.library.circuits[0]
        .objects
        .iter()
        .find(|o| o.name == name && o.body.class() == Class::Device as u16)
        .unwrap()
}

#[test]
fn a_sheet_and_a_netlist_of_one_load_switch_are_the_same_circuit() {
    let sheet = one(SHEET);
    let netlist =
        circuit_spice::import("loadswitch.lib", &|_, _| Ok(NETLIST.as_bytes().to_vec())).unwrap();
    let d = differences(&sheet.library.circuits[0], &netlist.library.circuits[0]).unwrap();
    assert!(d.is_empty(), "{d:#?}");

    let other = one(&SHEET.replace("\"Value\" \"100k\"", "\"Value\" \"47k\""));
    let d = differences(&other.library.circuits[0], &netlist.library.circuits[0]).unwrap();
    assert_eq!((d.only_left.len(), d.only_right.len()), (1, 1), "{d:#?}");
}

#[test]
fn hierarchical_labels_are_the_pins_and_the_drawing_stays() {
    let i = one(SHEET);
    let c = &i.library.circuits[0];
    let mut pins: Vec<(&str, Option<Direction>)> = c
        .pins()
        .map(|(o, p)| (o.name.as_str(), p.direction))
        .collect();
    pins.sort_by_key(|p| p.0);
    let input = Some(Direction::Input);
    assert_eq!(
        pins,
        [
            ("EN", input),
            ("GND", None),
            ("VIN", input),
            ("VOUT", Some(Direction::Output))
        ]
    );
    assert!(
        c.objects
            .iter()
            .any(|o| matches!(o.body, Body::Node(_)) && o.name == "GATE")
    );
    let place = device(&i, "Q1").place.unwrap();
    assert_eq!(
        (place.x, place.y, place.quarter_turns, place.mirrored),
        (50_800_000, 50_800_000, 0, false)
    );
    assert!(
        c.objects
            .iter()
            .any(|o| matches!(&o.body, Body::Label(l) if l.text == "GATE"))
    );
    let notes: Vec<String> = i.notes.iter().map(ToString::to_string).collect();
    assert_eq!(
        notes,
        ["loadswitch.kicad_sch: drawing: ignored: 3 drawn wires are not kept, only what they join"]
    );
    assert_eq!(read(&write(&i.library)).unwrap().library, i.library);
}

#[test]
fn a_symbol_without_simulation_fields_is_read_by_its_class() {
    let plain: String = SHEET
        .lines()
        .filter(|l| !l.contains("\"Sim."))
        .map(|l| format!("{l}\n"))
        .collect();
    let i = one(&plain);
    let Body::Fet(q) = &device(&i, "Q1").body else {
        panic!("Q1 is no transistor")
    };
    assert_eq!(
        (q.channel, q.model.as_ref().unwrap().name.as_str()),
        (Channel::P, "PSW")
    );
    assert!(matches!(device(&i, "D1").body, Body::Diode(_)));
}

#[test]
fn what_is_unclear_stays_a_part_and_is_named() {
    let i = one(&SHEET.replace("1=G 2=S 3=D", "1=G 2=S 3=X"));
    assert!(matches!(&device(&i, "Q1").body, Body::Part(p) if p.pins.len() == 3));
    assert!(
        i.notes
            .iter()
            .any(|n| n.message.contains("pin 3 (X) is no terminal")),
        "{:?}",
        i.notes
    );

    let i = one(&SHEET.replace("\"Value\" \"1uF\"", "\"Value\" \"1uF 10% 25V X7R\""));
    let Body::Capacitor(c) = &device(&i, "C1").body else {
        panic!("C1 is no capacitor")
    };
    assert_eq!(c.farads.as_ref().unwrap().limits.max, Some(1e-6 * 1.1));
    assert!(
        i.notes.iter().any(|n| n.message.contains("25 V, X7R")),
        "{:?}",
        i.notes
    );

    let i = one(&SHEET.replacen("(dnp no)", "(dnp yes)", 1));
    assert!(
        i.notes
            .iter()
            .any(|n| n.at == "symbol Q1" && n.message.contains("not fitted")),
        "{:?}",
        i.notes
    );
}

#[test]
fn broken_sheets_never_panic() {
    let source = SHEET.as_bytes();
    let mut s = 0x2545_f491_4f6c_dd1du64;
    let mut random = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 16) as usize
    };
    let mut good = 0;
    for _ in 0..300 {
        let mut text = source.to_vec();
        for _ in 0..1 + random() % 4 {
            let at = random() % text.len();
            match random() % 4 {
                0 => text[at] = b"()\" 0-x=\xff"[random() % 9],
                1 => {
                    let end = (at + random() % 40).min(text.len());
                    drop(text.drain(at..end));
                }
                2 => {
                    let line = text[at..]
                        .iter()
                        .position(|b| *b == b'\n')
                        .map_or(text.len(), |n| at + n);
                    drop(text.drain(at..line));
                }
                _ => {
                    let from = random() % text.len();
                    let piece = text[from..(from + 80).min(text.len())].to_vec();
                    text.splice(at..at, piece);
                }
            }
        }
        let files = MemFiles::default().with("a.kicad_sch", text);
        if let Ok(i) = import(&files, "a.kicad_sch") {
            good += 1;
            assert_eq!(read(&write(&i.library)).unwrap().library, i.library);
        }
    }
    assert!(good > 30, "only {good} sheets were still read");
    let none = MemFiles::default();
    assert!(matches!(import(&none, "a.kicad_sch"), Err(Error::Kicad(_))));
}
