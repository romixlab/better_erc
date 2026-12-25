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

/// The text that `line` gives for what it is about.
fn value(line: &str) -> String {
    let (notes, text) = inside(line);
    assert_eq!(notes, [""; 0], "{line}");
    let found = text.lines().find_map(|l| l.strip_prefix("value = "));
    found
        .unwrap_or_else(|| panic!("{text}"))
        .trim_matches('"')
        .to_owned()
}

#[test]
fn a_polynomial_is_an_expression_in_the_order_of_spice() {
    for (line, is) in [
        ("E1 a b POLY(1) c b 5", "5.0 * V(c, b)"),
        (
            "E1 a b POLY(1) (c,b) 1 0 3 1",
            "1.0 + 3.0 * V(c, b)**2.0 + V(c, b)**3.0",
        ),
        (
            "G1 a b POLY(2) a b c b 1 2 3 4 5 6 7 8",
            "1.0 + 2.0 * V(a, b) + 3.0 * V(c, b) + 4.0 * V(a, b)**2.0 + 5.0 * V(a, b) * V(c, b) \
             + 6.0 * V(c, b)**2.0 + 7.0 * V(a, b)**3.0 + 8.0 * V(a, b)**2.0 * V(c, b)",
        ),
        ("E1 a b POLY(1) c b 0", "0.0"),
    ] {
        assert_eq!(value(line), is, "{line}");
    }
    let (notes, text) = inside("V1 a b 1\nV2 b c 1\nF1 a c POLY(2) V1 v2 0 0 0 0 {2*3}");
    assert_eq!(notes, [""; 0]);
    assert!(
        text.contains("value = \"2.0 * 3.0 * I(V1) * I(V2)\""),
        "{text}"
    );

    // More terms than an expression has levels
    let many: Vec<String> = (0..200).map(|n| n.to_string()).collect();
    let long = value(&format!("E1 a b POLY(1) c b {}", many.join(" ")));
    assert!(long.contains("199.0 * V(c, b)**199.0"), "{long}");
}

#[test]
fn a_table_is_a_function_and_a_laplace_source_has_its_transfer() {
    for (line, is) in [
        (
            "E1 a b TABLE {V(c)*2} = (-1,0) (1m,5)",
            "table(V(c) * 2.0, -1.0, 0.0, 0.001, 5.0)",
        ),
        (
            "G1 a b TABLE {V(c)} (0 0) (1 1)",
            "table(V(c), 0.0, 0.0, 1.0, 1.0)",
        ),
        (
            "E1 a b c b table=(0,0,1,2)",
            "table(V(c, b), 0.0, 0.0, 1.0, 2.0)",
        ),
        ("E1 a b VALUE {V(c)}", "V(c)"),
    ] {
        assert_eq!(value(line), is, "{line}");
    }
    for line in [
        ".param S=3\nE1 a b LAPLACE {V(c, b)} {1/(1+S*1m)}",
        ".param S=3\nE1 a b LAPLACE {V(c, b)} = {1/(1+S*1m)}",
        ".param S=3\nE1 a b c b laplace={1/(1+s*1m)}",
    ] {
        let (notes, text) = inside(line);
        assert_eq!(notes, [""; 0], "{line}");
        let source = "[[part.circuit.laplace_source]]\nname = \"E1\"\ngives = \"voltage\"\nplus = \"a\"\nminus = \"b\"\n\
                      input = \"V(c, b)\"\ntransfer = \"1.0 / (1.0 + s * 0.001)\"";
        assert!(text.contains(source), "{line}: {text}");
    }
}

#[test]
fn a_current_controls_a_switch() {
    let (notes, text) =
        inside("V1 a b 0\n.model c CSW(IT=1m IH=0.1m RON=2 ROFF=1meg)\nW1 b c v1 c");
    assert_eq!(notes, [""; 0]);
    let switch = "between = [\"b\", \"c\"]\nohms = 2.0\noff_ohms = 1e6\nsenses = \"V1\"\nthreshold = 0.001\nhysteresis = 100e-6";
    assert!(text.contains(switch), "{text}");
}

#[test]
fn functions_are_put_into_what_calls_them() {
    for (lines, is) in [
        (".func f(x) {x*2}\nB1 a b V=F(V(c)+1)", "(V(c) + 1.0) * 2.0"),
        // All arguments at once: the y put in for x is not the argument y
        (
            ".param y=1\n.func f(x, y) {x-y}\nB1 a b V=f(y, 3)",
            "y - 3.0",
        ),
        (
            ".func g(x) {x+1}\n.func f(x) = 'g(x)*g(0)'\nB1 a b V=f(time)",
            "(time + 1.0) * (0.0 + 1.0)",
        ),
        (".func one() {1}\nB1 a b V=one()+exp(1)", "1.0 + exp(1.0)"),
        (".func f(n) {V(n)}\nB1 a b V=f(c)", "V(c)"),
    ] {
        let (notes, text) = inside(lines);
        assert_eq!(notes, [""; 0], "{lines}");
        assert!(
            text.contains(&format!("minus = \"b\"\nvalue = \"{is}\"")),
            "{lines}: {text}"
        );
    }
    // From around the subcircuit, with the parameter that only the function uses
    let i = one(".param k=3 unused=4\n.func f(x) {x*k}\n.subckt X a b\nR1 a b {f(2)}\n.ends\n");
    let text = write(&i.library);
    assert!(text.contains("ohms = { expr = \"2.0 * k\" }"), "{text}");
    assert!(text.contains("name = \"k\"\nvalue = 3.0"), "{text}");
    assert!(!text.contains("unused"), "{text}");
}

#[test]
fn functions_that_grow_without_end_are_refused() {
    let mut double = String::from(".func f0(x) {x+x}\n");
    let mut drop = String::from(".func g(x) {1}\n.func f0(x) {1}\n");
    for i in 1..60 {
        double += &format!(".func f{i}(x) {{f{0}(x)+f{0}(x)}}\n", i - 1);
        // Small however deep it is, and still 2**60 calls
        drop += &format!(".func f{i}(x) {{g(f{0}(x)+f{0}(x))}}\n", i - 1);
    }
    for (functions, note) in [(double, "more than 10000 parts"), (drop, "too many parts")] {
        let notes = inside(&format!("{functions}B1 a b V=f59(1)")).0;
        assert!(notes.iter().any(|n| n.contains(note)), "{notes:?}");
    }
    let mut chain = String::from(".func f0(x) {x}\n");
    for i in 1..5000 {
        chain += &format!(".func f{i}(x) {{f{}(x)}}\n", i - 1);
    }
    let notes = inside(&format!("{chain}B1 a b V=f4999(1)")).0;
    assert!(
        notes
            .iter()
            .any(|n| n.contains("in each other deeper than 64")),
        "{notes:?}"
    );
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
        ("E1 a b POLY(0) c 0 1 2", "poly needs 1 to 64 inputs"),
        (
            "E1 a b FREQ {V(c)} = (0,0,0)",
            "a source by FREQ is not known",
        ),
        (
            "E1 a b TABLE {V(c)} = (0,0) (1)",
            "a table needs pairs of values",
        ),
        ("G1 a b LAPLACE {V(c)}", "has no transfer function"),
        ("W1 a b V9 nix", "model \"nix\" is not there"),
        ("V1 a b SFFM(0 1 2)", "the course sffm is not known"),
        (".options reltol=1", ".options is not read"),
        (".if (1)", ".if is not read"),
        (
            ".func f(x) {x*2}\n.func F(y) {y}",
            "function F is there twice",
        ),
        (".func f(x, X) {x*2}", "function f has two arguments X"),
        (
            ".func f(x) {x*2}\nB1 a b V=f(1, 2)",
            "function f has 1 arguments, not 2",
        ),
        (
            ".func f(x) {g(x)}\n.func g(x) {f(x)}\nB1 a b V=f(1)",
            "function f calls itself",
        ),
        (
            ".func f(x) {V(x)}\nB1 a b V=f(1+time)",
            "function f measures at 1.0 + time",
        ),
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
        "{LOAD_SWITCH}.subckt Y a b c\n.func f(x,y) {{x*y+V(a)}}\nE2 a b POLY(2) a b b c 1 2 {{f(1,2)}}\nG2 a b TABLE {{V(a)}} = (0,0) (1,2)\nE3 a b LAPLACE {{f(1,x)}} {{1/(1+s)}}\nW1 a b V1 cs\n.model cs csw(it=1)\nB1 a b V=V(a)>1 ? {{x}} : I(V1)\nV1 a c PULSE(0 1 2)\nE1 a b c 0 2\nS1 a b c 0 sm\nX1 a b c 0 LOADSW\n.model sm sw(ron=1)\n.param x=1\n.ends\n"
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
