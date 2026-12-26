use super::super::file::{Entry, read};
use circuit_script::Origin;
use erc_model::part_data::{PartData, PullSide};
use std::collections::BTreeMap;

/// The file of a project
const OWN: (&str, Origin) = ("own.toml", Origin::Project);

const HEAD: &str = r#"
[docs]
DS1 = "Example EX1, DS1, 2026"
[[part]]
name = "EX1"
match = ["EX1*"]
"#;

/// The entries of a part file whose only part goes on with `text`, and the errors; `files` are beside it
fn read_with(text: &str, files: &[(&str, &'static str)]) -> (Vec<Entry>, Vec<String>) {
    let files: BTreeMap<&str, &str> = files.iter().copied().collect();
    let mut errors = Vec::new();
    let named = |name: &str| files.get(name).copied();
    let entries = read(OWN, &format!("{HEAD}{text}"), &named, &mut errors);
    (entries, errors.iter().map(ToString::to_string).collect())
}

fn data(text: &str) -> PartData {
    let (mut entries, errors) = read_with(text, &[]);
    assert_eq!(errors, Vec::<String>::new());
    entries.remove(0).data().clone()
}

fn errors(text: &str) -> Vec<String> {
    let (entries, errors) = read_with(text, &[]);
    assert!(entries.is_empty(), "a mistake costs the entry");
    errors
}

const PINS: &str = r#"
[[part.pin]]
names = ["IN", "OUT", "EN", "GND"]
doc = "DS1 p. 3"
"#;

const SWITCH: &str = r#"
[[part.circuit.switch]]
between = ["IN", "OUT"]
on = { high = ["EN"], powered = ["IN"] }
off = "blocks"
doc = "DS1 p. 5"
"#;

#[test]
fn the_facts_that_follow_are_filled_in() {
    let text = format!(
        "{PINS}{SWITCH}{}",
        r#"
[[part.circuit.resistor]]
between = ["EN", "GND"]
ohms = 1e6
doc = "DS1 p. 6"
[[part.circuit.resistor]]
between = ["OUT", "GND"]
ohms = { typ = 150.0 }
on = { low = ["EN"] }
doc = "DS1 p. 7"
"#
    );
    let data = data(&text);
    assert!(data.circuit.is_some());
    let blocked = data.reverse_blocked.expect("the switch blocks");
    assert_eq!((blocked.is, blocked.doc.as_str()), (true, "DS1 p. 5"));
    let discharge = &data.figures["output_discharge"];
    assert_eq!(
        (discharge.typ, discharge.doc.as_str()),
        (Some(150.0), "DS1 p. 7")
    );
    let pulled: Vec<_> = data
        .pins
        .iter()
        .filter_map(|p| Some((p.names.clone(), p.pull.as_ref()?)))
        .collect();
    let [(names, pull)] = pulled.as_slice() else {
        panic!("one pin has a pull: {pulled:?}");
    };
    assert_eq!(names, &["EN"]);
    assert_eq!(pull.side, PullSide::Down);
    assert_eq!(pull.ohms.as_ref().and_then(|o| o.typ), Some(1e6));
}

#[test]
fn a_fact_is_written_once() {
    let twice = format!("reverse_blocked = {{ is = true, doc = \"DS1 p. 1\" }}\n{PINS}{SWITCH}");
    assert_eq!(
        errors(&twice),
        [
            "own.toml: part.EX1.reverse_blocked: the switch of the circuit says it already: a fact is written once"
        ]
    );
    let pull = PINS.replace(
        "doc = ",
        "pull = { side = \"down\", doc = \"DS1 p. 6\" }\ndoc = ",
    );
    let found = errors(&format!("{pull}{SWITCH}"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("own.toml: part.EX1.pin.IN.pull: "),
        "{found:?}"
    );
}

/// A boost converter with its low side and `rectifier`, the rest of the switch from SW to OUT; `more` is beside them
fn boost(rectifier: &str, more: &str) -> String {
    format!(
        r#"
[[part.pin]]
names = ["IN", "SW", "OUT", "EN", "GND"]
doc = "DS1 p. 3"
[[part.circuit.switch]]
between = ["SW", "GND"]
on = {{ high = ["EN"], powered = ["IN"] }}
doc = "DS1 p. 4"
[[part.circuit.switch]]
between = ["SW", "OUT"]
{rectifier}
doc = "DS1 p. 5"
{more}"#
    )
}

const ENABLED: &str = "on = { high = [\"EN\"] }\noff = \"blocks\"";
const DISCONNECT: &str = "load_disconnect = { is = true, doc = \"DS1 p. 9\" }\n";

#[test]
fn the_rectifier_of_a_boost_says_whether_it_disconnects_its_load() {
    let found = |text: &str| data(text).load_disconnect.map(|b| (b.is, b.doc));
    let page = |is: bool| Some((is, "DS1 p. 5".to_owned()));
    assert_eq!(found(&boost(ENABLED, "")), page(true));
    let diode = "on = { high = [\"EN\"] }\noff = { diode_from = \"SW\" }";
    assert_eq!(found(&boost(diode, "")), page(false));
    // The load switch has no switching node
    assert_eq!(found(&format!("{PINS}{SWITCH}")), None);
    let twice = errors(&format!("{DISCONNECT}{}", boost(ENABLED, "")));
    assert_eq!(
        twice,
        [
            "own.toml: part.EX1.load_disconnect: the switch of the circuit says it already: a fact is written once"
        ]
    );
}

/// Where the circuit does not say it, the entry may
#[test]
fn an_unclear_rectifier_leaves_the_statement_to_the_entry() {
    let bypass = r#"
[[part.circuit.switch]]
between = ["IN", "OUT"]
on = { low = ["EN"] }
off = "blocks"
doc = "DS1 p. 6"
"#;
    let unclear = [
        // Closed while the converter is disabled
        boost("on = { low = [\"EN\"] }\noff = \"blocks\"", ""),
        // Nobody says what is left while it is open
        boost("on = { high = [\"EN\"] }", ""),
        boost(
            "on = { high = [\"EN\"] }\noff = { diode_from = \"SW\", from_figure = true }",
            "",
        ),
        // Another way to the output
        boost(ENABLED, bypass),
        // OUT is a supply of the part, as the input of a buck converter is
        boost(
            "on = { high = [\"EN\"], powered = [\"OUT\"] }\noff = \"blocks\"",
            "",
        ),
        format!("{PINS}{SWITCH}"),
    ];
    for text in unclear {
        assert_eq!(data(&text).load_disconnect, None, "{text}");
        let stated = data(&format!("{DISCONNECT}{text}")).load_disconnect;
        let stated = stated.map(|b| (b.is, b.doc));
        assert_eq!(stated, Some((true, "DS1 p. 9".to_owned())), "{text}");
    }
}

#[test]
fn rest_may_say_what_the_elements_say() {
    let rest = r#"
[[part.circuit.rest]]
between = ["IN", "OUT"]
closed = { high = ["EN"] }
otherwise = "blocks"
doc = "DS1 p. 5"
"#;
    assert!(data(&format!("{PINS}{SWITCH}{rest}")).circuit.is_some());
}

#[test]
fn a_pin_the_part_does_not_have() {
    let found = errors(&format!("{PINS}{}", SWITCH.replace("\"OUT\"", "\"VOUT\"")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("own.toml: part.EX1.circuit.pin.VOUT: the entry has no pin"),
        "{found:?}"
    );
}

#[test]
fn a_value_names_its_page() {
    assert_eq!(
        errors(&format!("{PINS}{}", SWITCH.replace("DS1 p. 5", "DS1"))),
        ["own.toml: part.EX1.circuit.switch[0].doc: no table or page after the document"]
    );
    let ohms = SWITCH.replace("off =", "ohms = { typ = 0.1, doc = \"DS2 p. 5\" }\noff =");
    assert_eq!(
        errors(&format!("{PINS}{ohms}")),
        ["own.toml: part.EX1.circuit.switch[0].ohms.doc: document `DS2` is not in `[docs]`"]
    );
    let none = SWITCH.replace("doc = \"DS1 p. 5\"", "");
    assert_eq!(
        errors(&format!("{PINS}{none}")),
        ["own.toml: part.EX1.circuit.switch[0].doc: no document named"]
    );
}

#[test]
fn a_mistake_in_the_text_names_its_line() {
    let found = errors(&format!("{PINS}{}", SWITCH.replace("off =", "of =")));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("own.toml: part.EX1.circuit: line "),
        "{found:?}"
    );
}

const FILE: &str = r#"
[[part]]
name = "inside"
[part.circuit]
pins = ["IN", "OUT", "EN"]
nodes = ["MID"]
[[part.circuit.switch]]
between = ["IN", "MID"]
on = { high = ["EN"] }
off = "blocks"
doc = "DS1 p. 5"
[[part.circuit.part]]
name = "X1"
circuit = "sense"
pins = { A = "MID", B = "OUT" }
doc = "DS1 p. 6"
[[part]]
name = "sense"
[[part.circuit.resistor]]
between = ["A", "B"]
ohms = 0.01
doc = "DS1 p. 6"
"#;

#[test]
fn a_circuit_in_a_file_of_its_own() {
    let text = format!("circuit = \"ex1.circuit\"\n{PINS}");
    let (entries, found) = read_with(&text, &[("ex1.circuit", FILE)]);
    assert_eq!(found, Vec::<String>::new());
    let circuit = entries[0].data().circuit.as_ref().expect("it is read");
    assert_eq!(circuit.nested().keys().collect::<Vec<_>>(), ["sense"]);

    let (_, found) = read_with(&text, &[]);
    assert_eq!(
        found,
        ["own.toml: part.EX1.circuit: there is no file `ex1.circuit`"]
    );
    let (_, found) = read_with(&format!("circuit = \"../ex1.circuit\"\n{PINS}"), &[]);
    assert!(
        found[0].contains("no circuit file beside this one"),
        "{found:?}"
    );
}

#[test]
fn nested_parts_end() {
    let text = format!("circuit = \"ex1.circuit\"\n{PINS}");
    let looped = FILE.replace(
        "[[part.circuit.resistor]]\nbetween = [\"A\", \"B\"]\nohms = 0.01",
        "[[part.circuit.part]]\nname = \"X2\"\ncircuit = \"sense\"\npins = { A = \"A\", B = \"B\" }",
    );
    let (_, found) = read_with(&text, &[("ex1.circuit", looped.leak())]);
    assert_eq!(
        found,
        ["own.toml: part.EX1.circuit: ex1.circuit: a nested part has itself inside"]
    );
}

#[test]
fn a_variant_has_values_of_its_own() {
    let text = format!(
        "{PINS}{}{}",
        SWITCH.replace("off =", "ohms = { expr = \"ron\" }\noff ="),
        r#"
[[part.circuit.parameter]]
name = "ron"
value = { typ = 0.1, doc = "DS1 p. 4" }
[[part.variant]]
match = ["EX1B*"]
values.ron = { typ = 0.05, doc = "DS1 p. 4" }
"#
    );
    let (entries, found) = read_with(&text, &[]);
    assert_eq!(found, Vec::<String>::new());
    let ohms = |number: &str| {
        let circuit = entries[0].data_of(number).circuit.unwrap();
        let switch = circuit.flat().objects.iter().find_map(|o| match &o.body {
            circuit_model::kinds::Body::Switch(s) => Some((o, s.ohms.as_ref()?)),
            _ => None,
        });
        let (object, ohms) = switch.unwrap();
        circuit.figure(object, &ohms.limits).unwrap().typ
    };
    assert_eq!((ohms("EX1A"), ohms("EX1B")), (Some(0.1), Some(0.05)));
    let wrong = text.replace("values.ron", "values.rno");
    let (_, found) = read_with(&wrong, &[]);
    assert!(found[0].contains("variant[0].values.rno"), "{found:?}");
}

#[test]
fn the_examples_of_the_docs_load() {
    let page = include_str!("../../../../docs/part-circuits.md");
    let blocks: Vec<&str> = page
        .split("```toml\n")
        .skip(1)
        .filter_map(|b| b.split("```").next())
        .collect();
    let [
        whole,
        walk,
        repeat,
        alias,
        gates,
        nested,
        rest,
        scripted,
        named,
    ] = blocks[..]
    else {
        panic!("nine examples: {}", blocks.len());
    };
    let load = |text: &str| {
        let mut errors = Vec::new();
        let entries = read(OWN, text, &|_| Some(NAMED), &mut errors);
        assert!(errors.is_empty(), "{errors:?}\n{text}");
        assert!(entries.iter().all(|e| e.data().circuit.is_some()), "{text}");
        assert_eq!(entries.len(), 1);
    };
    load(whole);
    load(walk);
    load(gates);
    load(&format!(
        r#"[docs]
DS1 = "Example EX400, Rev. A"
[[part]]
name = "EX400"
match = ["EX400*"]
[[part.pin]]
names = ["D+", "1D+", "D1+", "OE", "VCC"]
doc = "DS1 p. 3"
{alias}"#
    ));
    load(&format!("{whole}{rest}"));
    // As a built-in file, where its script runs
    let mux = format!(
        r#"[docs]
DS1 = "Example EX500, Rev. A"
[[part]]
name = "EX500"
match = ["EX500*"]
[[part.pin]]
names = ["S1", "S2", "D", "A0", "VDD"]
doc = "DS1 p. 3"
{scripted}"#
    );
    let mut errors = Vec::new();
    let file = ("ex500.toml", Origin::BuiltIn);
    let entries = read(file, &mux, &|_| None, &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    let circuit = entries[0].data().circuit.as_ref().unwrap();
    let mut objects = circuit.flat().objects.iter();
    let object = objects.find(|o| o.name == "MUX").unwrap();
    let table = circuit.script(object.id).expect("its script runs");
    assert_eq!((table.pairs.len(), table.rows.len()), (2, 4));
    let pins = r#"names = ["IN", "OUT", "EN", "GND"#;
    let more = whole.replace(
        pins,
        &format!(r#"{pins}", "A1", "A2", "B1", "B2", "OE", "VCCA", "VCCB"#),
    );
    load(&format!("{more}{repeat}"));
    let docs = "[docs]\nDS1 = \"Example EX200, Rev. A\"\n";
    let pin = "[[part.pin]]\nnames = [\"IN\", \"OUT\", \"EN\"]\ndoc = \"DS1 p. 3\"\n";
    let text = format!("{docs}{named}{pin}");
    load(&text);
    let mut errors = Vec::new();
    let entries = read(OWN, &text, &|_| Some(nested), &mut errors);
    assert!(errors.is_empty(), "{errors:?}\n{nested}");
    let circuit = entries[0].data().circuit.as_ref();
    assert!(
        circuit.is_some_and(|c| c.nested().contains_key("half")),
        "{nested}"
    );
}

/// A circuit file in its text form
const NAMED: &str = r#"
[[part]]
name = "EX200"
[[part.circuit.switch]]
between = ["IN", "OUT"]
on = { high = ["EN"] }
doc = "DS1 p. 5"
"#;
