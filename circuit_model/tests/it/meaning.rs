use circuit_model::Circuit;
use circuit_model::meaning::differences;
use circuit_model::text::read;

fn circuit(body: &str) -> Circuit {
    let text = format!("[[part]]\nname = \"X\"\n[part.circuit]\n{body}");
    read(&text)
        .unwrap_or_else(|e| panic!("{e}\n{text}"))
        .library
        .circuits
        .remove(0)
}

const FILTER: &str = r#"pins = ["IN", "OUT", "GND"]
nodes = ["mid"]
[[part.circuit.resistor]]
name = "R1"
between = ["IN", "mid"]
ohms = 10e3
[[part.circuit.resistor]]
name = "R2"
between = ["mid", "OUT"]
ohms = 10e3
[[part.circuit.capacitor]]
between = ["mid", "GND"]
farads = 1e-6
"#;

#[test]
fn names_order_and_ends_do_not_count() {
    let other = circuit(
        r#"pins = ["GND", "OUT", "IN"]
nodes = ["n$1"]
[[part.circuit.parameter]]
name = "R"
value = 5e3
[[part.circuit.capacitor]]
between = ["GND", "n$1"]
farads = { typ = 1e-6, doc = "p. 3" }
[[part.circuit.resistor]]
between = ["OUT", "n$1"]
ohms = { expr = "2 * R" }
[[part.circuit.resistor]]
between = ["IN", "n$1"]
ohms = 10e3
"#,
    );
    let d = differences(&circuit(FILTER), &other).unwrap();
    assert!(d.is_empty(), "{d:?}");
}

#[test]
fn a_value_a_join_and_a_device_count() {
    let first = circuit(FILTER);
    for (from, to) in [
        ("farads = 1e-6", "farads = 2e-6"),
        (
            "between = [\"mid\", \"GND\"]",
            "between = [\"OUT\", \"GND\"]",
        ),
        (
            "[[part.circuit.capacitor]]\nbetween = [\"mid\", \"GND\"]\nfarads = 1e-6\n",
            "",
        ),
        ("\"GND\"]\nnodes", "\"VSS\", \"GND\"]\nnodes"),
    ] {
        let text = FILTER.replace(from, to);
        assert_ne!(text, FILTER);
        assert!(
            !differences(&first, &circuit(&text)).unwrap().is_empty(),
            "{to:?} went unnoticed"
        );
    }
}

#[test]
fn a_diode_has_a_direction() {
    let one = circuit("pins = [\"A\", \"B\"]\n[[part.circuit.diode]]\nfrom = \"A\"\nto = \"B\"\n");
    let two = circuit("pins = [\"A\", \"B\"]\n[[part.circuit.diode]]\nfrom = \"B\"\nto = \"A\"\n");
    let d = differences(&one, &two).unwrap();
    assert!(
        d.only_left
            .iter()
            .any(|l| l == "diode anode = \"A\", cathode = \"B\""),
        "{d:?}"
    );
}

#[test]
fn a_repeat_counts_as_its_channels() {
    let short = circuit(
        "[[part.circuit.repeat]]\nnames = { A = [\"A1\", \"A2\"] }\n[[part.circuit.repeat.resistor]]\nbetween = [\"A\", \"VCC\"]\nohms = 10e3\n",
    );
    let long = circuit(
        "[[part.circuit.resistor]]\nbetween = [\"A1\", \"VCC\"]\nohms = 10e3\n[[part.circuit.resistor]]\nbetween = [\"A2\", \"VCC\"]\nohms = 10e3\n",
    );
    let d = differences(&short, &long).unwrap();
    assert!(d.is_empty(), "{d:?}");
}
