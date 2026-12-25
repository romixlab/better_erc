use circuit_model::text::{read, write};
use circuit_model::*;

const CHIPS: &str = include_str!("../data/chips.toml");

const EVERYTHING: &str = include_str!("../data/everything.toml");

fn library(text: &str) -> Library {
    read(text).unwrap_or_else(|e| panic!("{e}\n{text}")).library
}

/// Fails at the first line that differs, not with both texts.
fn same_text(left: &str, right: &str) {
    for (i, (l, r)) in left.lines().zip(right.lines()).enumerate() {
        assert_eq!(l, r, "line {}", i + 1);
    }
    assert_eq!(left.len(), right.len(), "one text is longer");
}

#[test]
fn the_examples_come_back_unchanged() {
    let first = read(CHIPS).unwrap();
    assert_eq!(first.notes, Vec::<String>::new());
    let text = write(&first.library);
    same_text(&text, CHIPS);
    assert_eq!(library(&text), first.library);
}

#[test]
fn every_kind_comes_back_unchanged() {
    let first = library(EVERYTHING);
    same_text(&write(&first), EVERYTHING);
    let used: Vec<&str> = first
        .circuits
        .iter()
        .flat_map(|c| &c.objects)
        .map(|o| o.body.word())
        .collect();
    for word in Body::WORDS {
        assert!(used.contains(word), "{word} is not in everything.toml");
    }
}

#[test]
fn short_forms_become_the_full_objects() {
    let l = library(CHIPS);
    let port = &l.circuits[1];
    let pins: Vec<&str> = port.pins().map(|(o, _)| o.name.as_str()).collect();
    assert_eq!(
        pins,
        [
            "VPWR", "C_CC1", "C_CC2", "CC1", "CC2", "RPD_G1", "RPD_G2", "GND", "C_SBU1", "C_SBU2",
            "SBU1", "SBU2", "D1", "D2"
        ]
    );
    let (_, vpwr) = port.pins().next().unwrap();
    let limits = &vpwr.undervoltage.as_ref().unwrap().limits;
    assert_eq!(
        (limits.typ, limits.doc.as_deref()),
        (Some(2.3), Some("SLVSEL8 p. 8"))
    );
    let clamp = port.objects.iter().find_map(|o| match &o.body {
        Body::Zener(z) => Some(z),
        _ => None,
    });
    assert_eq!(clamp.unwrap().volts.as_ref().unwrap().limits.min, Some(7.0));
    // Two channels of a switch and a resistor, two of a switch, two of a clamp
    let flat = port.unrolled().unwrap();
    let devices = flat
        .objects
        .iter()
        .filter(|o| o.body.class() == Class::Device as u16);
    assert_eq!(devices.count(), 8);
}

#[test]
fn a_long_form_that_says_the_same_is_written_short() {
    let long = r#"
[[part]]
name = "X"
[part.circuit]
pins = ["A", "B"]
[[part.circuit.resistor]]
a = "A"
b = "B"
ohms = { typ = 5100 }
[[part.circuit.zener]]
anode = "B"
cathode = "A"
volts = 5
"#;
    let short = r#"[[part]]
name = "X"
[[part.circuit.resistor]]
between = ["A", "B"]
ohms = 5100.0
[[part.circuit.clamp]]
from = "B"
to = "A"
volts = 5.0
"#;
    assert_eq!(write(&library(long)), short);
}

#[test]
fn mistakes_are_named_with_their_line() {
    let part = "[[part]]\nname = \"X\"\n[part.circuit]\npins = [\"A\", \"B\"]\n";
    for (more, message) in [
        (
            "[[part.circuit.resistor]]\nbetween = [\"A\", \"C\"]\n",
            "line 5: resistor: \"C\" is no pin and no node",
        ),
        (
            "[[part.circuit.resistor]]\nbetween = [\"A\", \"B\"]\nohm = 1\n",
            "line 5: resistor: unknown key `ohm`",
        ),
        (
            "[[part.circuit.restistor]]\n",
            "line 5: unknown kind of object `restistor`",
        ),
        (
            "[[part.circuit.resistor]]\nbetween = [\"A\"]\n",
            "line 5: resistor: `between` must be a list of two names",
        ),
        (
            "[[part.circuit.resistor]]\nbetween = [\"A\", \"B\"]\nohms = nan\n",
            "line 5: resistor: `ohms` must be",
        ),
        (
            "[[part.circuit.resistor]]\nbetween = [\"A\", \"B\"]\nohms = { expr = \"1 +\" }\n",
            "expected a value at column 4",
        ),
        (
            "[[part.circuit.resistor]]\nbetween = [\"A\", \"B\"]\nunread = \"{}\"\n",
            "written by a newer version",
        ),
        (
            "[[part.circuit.repeat.switch]]\nbetween = [\"A\", \"B\"]\n",
            "an object of a repeat before the repeat",
        ),
        (
            "[[part.circuit.gate]]\nlogic = \"nandd\"\noutput = \"A\"\n",
            "`logic` must be one of buffer, not, and",
        ),
    ] {
        let e = read(&format!("{part}{more}")).unwrap_err().to_string();
        assert!(e.contains(message), "{e}\nshould say\n{message}");
    }
}

#[test]
fn an_id_that_does_not_follow_from_the_object_is_kept() {
    let mut l = library(CHIPS);
    let c = &mut l.circuits[0];
    let gave = ObjectId(0xabcd);
    let switch = c
        .objects
        .iter_mut()
        .find(|o| matches!(o.body, Body::Switch(_)))
        .unwrap();
    switch.id = gave;
    let text = write(&l);
    assert!(text.contains("id = \"000000000000abcd\""), "{text}");
    assert_eq!(library(&text), l);
}

#[test]
fn comments_that_have_no_place_are_named() {
    let r =
        read("[[part]]\nname = \"X\"\n# about the pins\n[part.circuit]\n# lost\npins = [\"A\"]\n")
            .unwrap();
    assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
    // The one above [part.circuit] has no field either
    assert!(r.notes[0].starts_with("2 comment lines"), "{}", r.notes[0]);
}

/// The smallest generator that is the same everywhere.
fn random(state: &mut u64) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 16) as usize
}

#[test]
fn broken_text_never_panics_and_what_is_read_is_written_the_same() {
    let mut s = 0x2545_f491_4f6c_dd1d;
    let sources = [CHIPS, EVERYTHING];
    let mut good = 0;
    for round in 0..4000 {
        let mut text = sources[round % 2].as_bytes().to_vec();
        // One part of the large file is enough per round
        for _ in 0..1 + random(&mut s) % 4 {
            let at = random(&mut s) % text.len();
            let other = random(&mut s) % text.len();
            match random(&mut s) % 5 {
                0 => text[at] = b"\"[]{}=,.#\n0-9ae"[random(&mut s) % 15],
                1 => drop(text.drain(at..(at + random(&mut s) % 40).min(text.len()))),
                2 => text.truncate(at.max(1)),
                3 => text.swap(at, other),
                _ => {
                    let piece = text[other..(other + 60).min(text.len())].to_vec();
                    text.splice(at..at, piece);
                }
            }
        }
        let Ok(text) = String::from_utf8(text) else {
            continue;
        };
        if let Ok(r) = read(&text) {
            good += 1;
            let written = write(&r.library);
            match read(&written) {
                Ok(again) => assert!(
                    again.library == r.library,
                    "reads back as something else:\n{text}"
                ),
                Err(e) => panic!("{e}\n{written}"),
            }
        }
    }
    assert!(good > 100, "only {good} texts were still circuits");
}

#[test]
fn deep_nesting_is_refused() {
    let brackets = format!(
        "[[part]]\nname = \"X\"\nx = {}{}\n",
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert!(read(&brackets).is_err());
    let value = |e: String| {
        format!(
            "[[part]]\nname = \"X\"\n[[part.circuit.parameter]]\nname = \"P\"\nvalue = {{ expr = \"{e}\" }}\n"
        )
    };
    for e in [
        format!("{}1{}", "(".repeat(50_000), ")".repeat(50_000)),
        "-".repeat(50_000) + "1",
        "1+".repeat(50_000) + "1",
        "2**".repeat(50_000) + "1",
        "a?".repeat(50_000) + "1",
    ] {
        let e = read(&value(e)).unwrap_err().to_string();
        assert!(e.contains("nested deeper"), "{e}");
    }
}
