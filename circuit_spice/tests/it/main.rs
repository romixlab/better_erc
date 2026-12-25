use circuit_model::meaning::differences;
use circuit_model::text::{read, write};
use circuit_model::*;
use circuit_spice::{Error, Imported, import};
use exact_units::Bytes;

const LOAD_SWITCH: &str = include_str!("../data/loadswitch.lib");

fn files<'a>(
    of: &'a [(&'a str, &'a str)],
) -> impl Fn(&str, Bytes<u32>) -> Result<Vec<u8>, String> + 'a {
    move |path, _| {
        let found = of.iter().find(|(p, _)| *p == path);
        found
            .map(|(_, t)| t.as_bytes().to_vec())
            .ok_or_else(|| "no such file".to_owned())
    }
}

fn try_one(text: &str) -> Result<Imported, Error> {
    import("a.lib", &files(&[("a.lib", text)]))
}

fn one(text: &str) -> Imported {
    try_one(text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// The notes of a subcircuit with these lines, and its text without the heading.
fn inside(lines: &str) -> (Vec<String>, String) {
    let i = one(&format!(".subckt X a b c\n{lines}\n.ends\n"));
    let text = write(&i.library);
    let body = text.split_once("[[part.circuit").map_or("", |(_, t)| t);
    (
        i.notes.iter().map(ToString::to_string).collect(),
        body.to_owned(),
    )
}

#[test]
fn a_load_switch_is_the_circuit_it_describes() {
    let i = one(LOAD_SWITCH);
    assert_eq!(i.notes, vec![]);
    let written = read(
        r#"[[part]]
name = "LOADSW"
[part.circuit]
pins = ["VIN", "VOUT", "EN", "GND"]
nodes = ["gate"]
[[part.circuit.fet]]
channel = "p"
build = "enhancement"
drain = "VOUT"
gate = "gate"
source = "VIN"
threshold = -1.2
model = { name = "PSW", values = { vto = -1.2, kp = 12.0 } }
[[part.circuit.fet]]
channel = "n"
build = "enhancement"
drain = "gate"
gate = "EN"
source = "GND"
threshold = 1.0
model = { name = "NSM", values = { vto = 1.0, kp = 0.4 } }
[[part.circuit.resistor]]
between = ["VIN", "gate"]
ohms = 100e3
[[part.circuit.resistor]]
between = ["EN", "GND"]
ohms = 1e6
[[part.circuit.capacitor]]
between = ["VOUT", "GND"]
farads = 1e-6
[[part.circuit.diode]]
from = "VOUT"
to = "VIN"
model = { name = "DBODY", values = { is = 1e-12, n = 1.1 } }
"#,
    )
    .unwrap();
    let d = differences(&i.library.circuits[0], &written.library.circuits[0]).unwrap();
    assert!(d.is_empty(), "{d:#?}");
}

#[test]
fn the_same_netlist_comes_back_from_its_text() {
    let i = one(LOAD_SWITCH);
    let text = write(&i.library);
    assert!(text.contains("# holds the switch off"), "{text}");
    assert_eq!(read(&text).unwrap().library, i.library, "{text}");
}

#[test]
fn every_kind_of_element_is_read() {
    let (notes, text) = inside(
        ".param g=2 vth={g/4}
        .model sm SW (RON=0.1 ROFF=1meg VT={vth} VH=0.1)
        .model dz D (BV=5.6)
        .model qp PNP (BF=200)
        .model jn NJF (VTO=-2)
        .model pd VDMOS pchan (VTO=-3)
        L1 a b 10u ic=1
        L2 b c 10u
        K1 L1 L2 0.98
        C1 a b 4.7n
        D1 a b dz
        Q1 a b c qp
        J1 a b c jn
        M1 a b c pd
        S1 a b c 0 sm
        T1 a 0 b 0 z0=50 td=1n
        V1 a n1 dc 3.3 ac 1
        V2 n1 0 PULSE(0 3.3 1u 1n 1n 1m 2m)
        I1 b 0 SIN(0 1 50)
        V3 c 0 pwl(0 0 1m {g})
        E1 n2 0 a b 10
        G1 n2 0 a b 1m
        F1 n2 0 V1 5
        H1 n2 0 v1 5
        E2 n3 0 vol='V(A)*g'
        B1 n3 0 V = V(a) > vth ? I(v1) : -V(a, b)^2
        X1 a b n3 other G=3",
    );
    assert_eq!(
        notes,
        [
            "a.lib:28: X1: subcircuit other is not there: its pins are numbered",
            "a.lib:1: X uses node 0, the ground of the whole netlist, inside",
        ]
    );
    for part in [
        "[[part.circuit.clamp]]\nname = \"D1\"".replace("clamp", "zener"),
        "value = \"V(a) > vth ? I(V1) : -V(a, b)**2.0\"".into(),
        "value = \"V(a) * g\"".into(),
        "windings = [\"L1\", \"L2\"]".into(),
        "senses = \"V1\"".into(),
        "wave = { pulse = { low = 0.0, high = 3.3, delay = 1e-6, rise = 1e-9, fall = 1e-9, width = 0.001, period = 0.002 } }".into(),
        "wave = { corners = [[0.0, 0.0], [0.001, \"g\"]] }".into(),
        "off_ohms = 1e6\ncontrol = { plus = \"c\", minus = \"0\", threshold = \"vth\", hysteresis = 0.1 }".into(),
        "build = \"junction\"".into(),
        "pins = { 1 = \"a\", 2 = \"b\", 3 = \"n3\" }\nvalues = { G = 3.0 }".into(),
    ] {
        assert!(text.contains(&part), "{part}\nis not in\n{text}");
    }
}

#[test]
fn what_is_not_understood_is_named_with_its_line() {
    for (line, note) in [
        (
            "U1 a b c",
            "a.lib:2: U1 is left out: this kind of element is not known: U1 a b c",
        ),
        ("R1 a b", "R1 is left out: has no value"),
        ("R1 a b 1k 2k", "R1: model 2k is not there"),
        (
            "C1 a b 1n ic=1 IC=2",
            "C1: IC is set twice: the first value counts",
        ),
        ("R1 a b {1 +}", "R1 is left out: \"1 +\" is no value"),
        ("Q1 a b c nix", "Q1 is left out: model \"nix\" is not there"),
        ("E1 a b POLY(1) c 0 1 2", "a source by poly is not known"),
        ("V1 a b SFFM(0 1 2)", "the course sffm is not known"),
        (".options reltol=1", ".options is not read"),
        (".func f(x) {x*2}", ".func is not read"),
        (
            "B1 a b V = I(Vx)",
            "B1 is left out: it needs Vx, which is not there",
        ),
        ("B1 a b V = V(q)", "node q is only read"),
        (
            ".control\nrun\n.endc",
            "from .control to .endc are not read",
        ),
        ("R1 a b 1\nr1 a c 1", "a second element is named r1"),
    ] {
        let notes = inside(line).0;
        assert!(notes.iter().any(|n| n.contains(note)), "{line}: {notes:?}");
    }
}

#[test]
fn parameters_from_outside_come_with_what_uses_them() {
    let i = one(".param outer={2*deep} deep=5 idle=1\n.subckt X a b\nR1 a b {outer}\n.ends\n");
    let names: Vec<&str> = i.library.circuits[0]
        .objects
        .iter()
        .filter(|o| matches!(o.body, Body::Parameter(_)))
        .map(|o| o.name.as_str())
        .collect();
    assert_eq!(names, ["outer", "deep"]);
}

#[test]
fn a_subcircuit_uses_another_by_the_names_of_its_pins() {
    let i = one(
        ".subckt Top in out\nX1 in out half K=2\n.ends\n.subckt HALF p q params: K=1\nR1 p q {K}\n.ends\n",
    );
    assert_eq!(i.notes, vec![]);
    let text = write(&i.library);
    assert!(
        text.contains(
            "circuit = \"HALF\"\npins = { p = \"in\", q = \"out\" }\nvalues = { K = 2.0 }"
        ),
        "{text}"
    );
}

#[test]
fn elements_outside_become_a_circuit_of_the_file() {
    let text = "A divider\nV1 in 0 5\nR1 in out 1k\nR2 out 0 1k\n.op\n.end\nR3 never read\n";
    let i = import("sub/divider.cir", &files(&[("sub/divider.cir", text)])).unwrap();
    assert_eq!(
        (
            i.library.circuits[0].name.as_str(),
            i.library.circuits[0].title.as_str()
        ),
        ("divider", "A divider")
    );
    assert_eq!(i.library.circuits[0].objects.len(), 6);
}

#[test]
fn includes_stay_in_the_folder_and_choose_sections() {
    let f = files(&[
        (
            "m/a.lib",
            ".include ../b.inc\n.include /etc/passwd\n.inc ../../c\n.lib 'corner.lib' fast\n.include gone\n",
        ),
        ("b.inc", ".subckt B a b\nR1 a b {r}\n.ends\n"),
        (
            "m/corner.lib",
            ".lib slow\n.param r=1\n.endl\n.lib fast\n.param r=2\n.endl\n",
        ),
    ]);
    let i = import("m/a.lib", &f).unwrap();
    let notes: Vec<String> = i.notes.iter().map(ToString::to_string).collect();
    assert_eq!(
        notes,
        [
            "m/a.lib:2: \"/etc/passwd\" is outside of the folder and is not read",
            "m/a.lib:3: \"../../c\" is outside of the folder and is not read",
            "m/a.lib:5: m/gone is not read: no such file",
        ]
    );
    assert!(write(&i.library).contains("name = \"r\"\nvalue = 2.0"));
}

#[test]
fn endless_includes_and_nesting_are_refused() {
    let ring = files(&[("a.lib", ".include a.lib\n")]);
    assert!(matches!(import("a.lib", &ring), Err(Error::Limit(_))));
    let twice = files(&[
        ("a.lib", ".include b.lib\n.include b.lib\n"),
        ("b.lib", ".include a.lib\n"),
    ]);
    assert!(matches!(import("a.lib", &twice), Err(Error::Limit(_))));
    assert!(matches!(
        try_one(&".subckt a b\n".repeat(50)),
        Err(Error::Limit(_))
    ));
    let deep = format!(
        ".subckt X a b\nR1 a b {{{}1{}}}\n.ends\n",
        "(".repeat(5000),
        ")".repeat(5000)
    );
    assert!(one(&deep).notes[0].message.contains("nested deeper"));
    assert!(matches!(try_one("* nothing\n"), Err(Error::Empty)));
}

/// The smallest generator that is the same everywhere.
fn random(state: &mut u64) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 16) as usize
}

#[test]
fn broken_netlists_never_panic_and_what_is_read_is_a_circuit() {
    let source = format!(
        "{LOAD_SWITCH}.subckt Y a b c\nB1 a b V=V(a)>1 ? {{x}} : I(V1)\nV1 a c PULSE(0 1 2)\nE1 a b c 0 2\nS1 a b c 0 sm\nX1 a b c 0 LOADSW\n.model sm sw(ron=1)\n.param x=1\n.ends\n"
    );
    let mut s = 0x2545_f491_4f6c_dd1d;
    let mut good = 0;
    for _ in 0..1500 {
        let mut text = source.as_bytes().to_vec();
        for _ in 0..1 + random(&mut s) % 6 {
            if text.is_empty() {
                break;
            }
            let at = random(&mut s) % text.len();
            let other = random(&mut s) % text.len();
            match random(&mut s) % 5 {
                0 => text[at] = b"(){}='\"+*.;$ \n0kRXVBE?:\xff"[random(&mut s) % 24],
                1 => drop(text.drain(at..(at + random(&mut s) % 30).min(text.len()))),
                2 => text.truncate(at.max(1)),
                3 => text.swap(at, other),
                _ => {
                    let piece = text[other..(other + 50).min(text.len())].to_vec();
                    text.splice(at..at, piece);
                }
            }
        }
        if let Ok(i) = import("a.lib", &|_: &str, _: Bytes<u32>| Ok(text.clone())) {
            good += 1;
            let written = write(&i.library);
            match read(&written) {
                Ok(again) => assert!(
                    again.library == i.library,
                    "reads back as something else:\n{written}"
                ),
                Err(e) => panic!("{e}\n{written}"),
            }
        }
    }
    assert!(good > 300, "only {good} netlists were still circuits");
}
