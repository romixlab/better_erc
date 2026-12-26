//! Switches that a part's circuit describes: which end feeds which, and what conducts in which state.

use super::*;
use crate::conduction::inner::Kind;
use erc_model::part_data::PullSide;

const P: &str = "passive";

/// The pins of a load switch between `a` and `b`
fn aoz<'a>(a: &'a str, b: &'a str, en: &'a str) -> [(&'a str, &'a str, &'a str); 4] {
    [
        ("VINT", P, a),
        ("VBUS", P, b),
        ("EN", "input", en),
        ("GND", "power_in", "GND"),
    ]
}

fn aoz_row<'a>(pins: &'a [(&'a str, &'a str, &'a str)]) -> Row<'a> {
    ("U1", "Power:AOZ1375DI", "AOZ1375DI", "Load switch", pins)
}

/// A switch of the own part file `own.toml`; `off` is what is left while it is off, `on` its condition
fn own(off: &str, on: &str) -> String {
    format!(
        r#"
[docs]
D = "Test part, Rev. A"
[[part]]
name = "OWN1"
match = ["OWN1*"]
class = "load switch"
[[part.pin]]
names = ["VINT", "VBUS", "EN", "GND"]
doc = "D p. 1"
[part.circuit]
[[part.circuit.switch]]
name = "S"
between = ["VINT", "VBUS"]
on = {{ {on} }}
off = {off}
doc = "D p. 2"
"#
    )
}

fn own_board(pins: &[(&str, &str, &str)], others: &[Row], file: &str) -> Bench {
    let mut rows = vec![("U1", "Power:OWN1", "OWN1", "Load switch", pins)];
    rows.extend_from_slice(others);
    Bench::with_parts(&rows, &[("own.toml", file)])
}

impl Bench {
    /// What each way of a kind through U1 does in a state
    fn ways(&self, state: &str, kind: Kind) -> Vec<Conducts> {
        let graph = self.graph();
        let state = self.states.states.iter().find(|s| s.name == state).unwrap();
        let own = self.conduction.inner.edges.iter();
        own.filter(|(_, inner)| inner.kind == kind)
            .map(|(i, _)| self.states.conducts(graph, *i, state))
            .collect()
    }

    fn feeds_of(&self, designator: &str) -> BTreeSet<(String, String)> {
        let part = self.board.part_by_designator(designator).unwrap();
        let name = |net: NetId| self.board.net(net).name.clone();
        let own = self.states.feeds.iter().filter(|f| f.part == part);
        own.map(|f| (name(f.from), name(f.to))).collect()
    }
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.to_owned(), b.to_owned())
}

#[test]
fn enable_decides_a_bidirectional_switch() {
    // The port may give power to the board or take it: both ends have a source
    let pins = aoz("+5V", "/PORT_VBUS", "/EN");
    let b = Bench::with_parts(
        &[
            aoz_row(&pins),
            usb!("J1", "/PORT_VBUS"),
            battery!("BT1", "+VBAT"),
            ldo!("U2", "+VBAT", "+VBAT", "+5V"),
            two!("R1", "Device:R", "10k", "/EN", "GND"),
            mcu!("U3", "+5V", "/EN"),
        ],
        &[],
    );
    assert_eq!(
        b.feeds_of("U1"),
        BTreeSet::from([pair("+5V", "/PORT_VBUS"), pair("/PORT_VBUS", "+5V")])
    );
    // It blocks both ways while it is off, so there is no diode beside the contact
    assert_eq!(b.ways(ALL_ON, Kind::Diode), []);
    assert_eq!(b.ways(OFF, Kind::Contact), [Conducts::No]);
    assert_eq!(b.ways(ALL_ON, Kind::Contact), [Conducts::Yes]);
}

#[test]
fn power_goes_whichever_way_a_source_is() {
    for (a, b_net) in [("+5V", "/OUT"), ("/OUT", "+5V")] {
        let pins = aoz(a, b_net, "+5V");
        let b = Bench::with_parts(&[aoz_row(&pins), usb!("J1", "+5V")], &[]);
        assert_eq!(b.feeds_of("U1"), BTreeSet::from([pair("+5V", "/OUT")]));
        assert_eq!(b.level(ALL_ON, "/OUT"), Some(Level::On));
        assert_eq!(b.level(OFF, "/OUT"), Some(Level::Off));
    }
}

#[test]
fn a_switch_that_waits_for_its_own_output_stays_off() {
    let pins = aoz("+5V", "+5V_SW", "+5V_SW");
    let b = Bench::with_parts(&[aoz_row(&pins), usb!("J1", "+5V")], &[]);
    assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::Off));
    assert_eq!(b.ways(ALL_ON, Kind::Contact), [Conducts::No]);
}

#[test]
fn a_body_diode_starts_a_switch_that_its_output_enables() {
    let pins = aoz("+5V", "+5V_SW", "+5V_SW");
    let file = own("{ diode_from = \"VINT\" }", "high = [\"EN\"]");
    let b = own_board(&pins, &[usb!("J1", "+5V")], &file);
    assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::On));
    assert_eq!(b.ways(ALL_ON, Kind::Contact), [Conducts::Yes]);
    assert_eq!(b.ways(OFF, Kind::Contact), [Conducts::No]);
    assert_eq!(b.ways(OFF, Kind::Diode), [Conducts::Yes]);

    // The other way round the diode gives nothing to the output, and the switch never starts
    let file = own("{ diode_from = \"VBUS\" }", "high = [\"EN\"]");
    let b = own_board(&pins, &[usb!("J1", "+5V")], &file);
    assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::Off));
    assert_eq!(b.ways(ALL_ON, Kind::Contact), [Conducts::No]);
}

#[test]
fn a_switch_that_its_own_output_turns_off_is_not_known() {
    let pins = aoz("+5V", "+5V_SW", "+5V_SW");
    let file = own("\"blocks\"", "low = [\"EN\"]");
    let b = own_board(&pins, &[usb!("J1", "+5V")], &file);
    assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::Unknown));
    let ways = b.ways(ALL_ON, Kind::Contact);
    assert!(matches!(ways[..], [Conducts::NotKnown(_)]), "{ways:?}");
}

#[test]
fn a_driver_that_no_state_sets_is_named() {
    // U3 drives EN of a switch between two signals: no supply, so no state says its level
    let file = own("\"blocks\"", "high = [\"EN\"]");
    let file = file.replace("class = \"load switch\"\n", "");
    let pins = aoz("/SIG_A", "/SIG_B", "/EN");
    let b = own_board(
        &pins,
        &[usb!("J1", "+3V3"), mcu!("U3", "+3V3", "/EN")],
        &file,
    );
    let ways = b.ways(ALL_ON, Kind::Contact);
    let [Conducts::NotKnown(why)] = &ways[..] else {
        panic!("{ways:?}");
    };
    assert_eq!(
        why.text(&b.board),
        "U3.3 (PA0) drives it, and no power state says at which level"
    );
}

#[test]
fn a_closed_switch_passes_the_voltage_and_a_diode_at_most_it() {
    let pins = aoz("+5V", "/OUT", "/EN");
    let file = own("{ diode_from = \"VBUS\" }", "high = [\"EN\"]");
    let rows: [Row; 3] = [
        usb!("J1", "+5V"),
        two!("R1", "Device:R", "10k", "/EN", "GND"),
        mcu!("U3", "+5V", "/EN"),
    ];
    let b = own_board(&pins, &rows, &file);
    let graph = Graph {
        board: &b.board,
        power: &b.power,
        conduction: &b.conduction,
    };
    let carried = |state: &str, kind: Kind, from: &str| {
        let state = b.states.states.iter().find(|s| s.name == state).unwrap();
        let mut own = b.conduction.inner.edges.iter();
        let (i, _) = own.find(|(_, inner)| inner.kind == kind).unwrap();
        b.states
            .carried(graph, *i, state, (b.net(from), 5.0))
            .unwrap()
    };
    assert_eq!(carried(ALL_ON, Kind::Contact, "+5V"), Carried::Volts(5.0));
    assert_eq!(carried(OFF, Kind::Contact, "+5V"), Carried::Nothing);
    assert_eq!(carried(OFF, Kind::Diode, "/OUT"), Carried::AtMost(5.0));
    assert_eq!(carried(OFF, Kind::Diode, "+5V"), Carried::Nothing);
}

#[test]
fn a_translator_has_its_pull_ups_with_their_condition() {
    let pins = [
        ("A1", "bidirectional", "/A"),
        ("B1", "bidirectional", "/B"),
        ("VCCA", "power_in", "+1V8"),
        ("VCCB", "power_in", "+3V3"),
        ("OE", "input", "/OE"),
        ("GND", "power_in", "GND"),
    ];
    let row = ("U1", "Logic:TXS0102", "TXS0102", "Translator", &pins[..]);
    let b = Bench::with_parts(&[row], &[]);
    let part = b.board.part_by_designator("U1").unwrap();
    let pulls = |nth: usize| {
        let pin = b.board.part(part).pins[nth];
        crate::pins::circuit_pulls(&b.board, &b.power, &b.conduction, pin)
    };
    let [pull] = pulls(0)[..] else {
        panic!("one pull-up: {:?}", pulls(0));
    };
    assert_eq!((pull.side, pull.to), (PullSide::Up, b.net("+1V8")));
    assert_eq!(pull.inner.ohms.as_ref().unwrap().typ, Some(10e3));
    let name = |pin: PinId| b.board.pin(pin).name.clone();
    assert_eq!(
        pull.inner.when.words(&name),
        "OE is high and VCCA has its supply"
    );
    assert_eq!(pulls(4), []);
}

#[test]
fn a_limit_of_one_of_two_switches_leaves_the_voltage_open() {
    let pins = aoz("+5V", "/OUT", "/EN");
    let plain = own("\"blocks\"", "powered = [\"VINT\"]");
    let limited = "[[part.circuit.switch]]\nname = \"S2\"\nbetween = [\"VINT\", \"VBUS\"]\n\
                   on = { powered = [\"VINT\"] }\noff = \"blocks\"\n\
                   opens_above = { pins = [\"VINT\"], volts = { typ = 6.0 }, doc = \"D p. 3\" }\ndoc = \"D p. 2\"\n";
    let carried = |file: &str| {
        let b = own_board(&pins, &[usb!("J1", "+5V")], file);
        let graph = Graph {
            board: &b.board,
            power: &b.power,
            conduction: &b.conduction,
        };
        let edges: Vec<usize> = b.conduction.inner.edges.keys().copied().collect();
        let [edge] = edges[..] else {
            panic!("one way: {edges:?}");
        };
        let state = b.states.states.iter().find(|s| s.name == ALL_ON).unwrap();
        b.states.carried(graph, edge, state, (b.net("+5V"), 5.0))
    };
    assert_eq!(carried(&plain), Some(Carried::Volts(5.0)));
    assert_eq!(
        carried(&(plain.clone() + limited)),
        Some(Carried::AtMost(5.0))
    );
}

/// A switch between VINT and VBUS with two more pins, which blocks while it is off; `keys` are the lines of the switch
fn wide(keys: &str) -> String {
    format!(
        r#"
[docs]
D = "Test part, Rev. A"
[[part]]
name = "OWN1"
match = ["OWN1*"]
class = "load switch"
[[part.pin]]
names = ["VINT", "VBUS", "EN", "EN2", "VAUX", "GND"]
doc = "D p. 1"
[part.circuit]
[[part.circuit.switch]]
name = "S"
between = ["VINT", "VBUS"]
off = "blocks"
doc = "D p. 2"
{keys}
"#
    )
}

/// The pins of [`wide`] on their nets: VINT, VBUS, EN, EN2, VAUX
fn wide_pins(nets: [&str; 5]) -> [(&str, &str, &str); 6] {
    let [vint, vbus, en, en2, vaux] = nets;
    [
        ("VINT", P, vint),
        ("VBUS", P, vbus),
        ("EN", "input", en),
        ("EN2", "input", en2),
        ("VAUX", P, vaux),
        ("GND", "power_in", "GND"),
    ]
}

impl Bench {
    /// What the contact of U1 passes on of `volts` at `from` with everything on
    fn passes(&self, from: &str, volts: f64) -> Carried {
        let mut own = self.conduction.inner.edges.iter();
        let (edge, _) = own
            .find(|(_, inner)| inner.kind == Kind::Contact)
            .expect("U1 has a contact");
        let from = (self.net(from), volts);
        let carried = self
            .states
            .carried(self.graph(), *edge, self.state(ALL_ON), from);
        carried.expect("a circuit gave the edge")
    }
}

const TWO_ENABLES: &str = "on = { high = [\"EN\", \"EN2\"] }";

#[test]
fn either_of_two_enables_switches_off() {
    let pins = wide_pins(["+5V", "+5V_SW", "/EN", "/EN2", "/NC"]);
    let rows: [Row; 5] = [
        usb!("J1", "+5V"),
        mcu!("U3", "+5V", "/EN"),
        mcu!("U4", "+5V", "/EN2"),
        two!("R1", "Device:R", "10k", "/EN", "GND"),
        two!("R2", "Device:R", "10k", "/EN2", "GND"),
    ];
    let b = own_board(&pins, &rows, &wide(TWO_ENABLES)).each();
    assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::On));
    let pin = |designator: &str| {
        let part = b.board.part_by_designator(designator).unwrap();
        b.board.part(part).pins[2]
    };
    let drivers: BTreeSet<PinId> = b.states.switched.iter().map(|s| s.driver).collect();
    assert_eq!(drivers, BTreeSet::from([pin("U3"), pin("U4")]));
    for driver in drivers {
        let cause = Cause::SwitchedOff(driver);
        assert_eq!(b.with(&[cause], "+5V_SW"), Some(Level::Off), "{driver:?}");
        assert_eq!(b.with(&[cause], "+5V"), Some(Level::On));
        let volts = BTreeMap::new();
        let causes = BTreeSet::from([cause]);
        let state = b
            .states
            .state("t".to_owned(), causes, &volts, &b.tree, b.graph());
        let feed = b.states.driven(driver).next().unwrap();
        assert_eq!(feed.drivers(), BTreeSet::from([pin("U3"), pin("U4")]));
        let held = b.states.held_by(feed, &state);
        assert!(
            matches!(held, Control::Driven { driver: by, .. } if *by == driver),
            "{held:?}"
        );
    }
    // The reason names the pin that holds it off, and not the other one
    assert_eq!(
        b.why("+5V_SW", "+5V").as_deref(),
        Some("U3.3 (PA0) switches off U1.3 (EN)")
    );
}

#[test]
fn an_enable_that_is_tied_low_leaves_the_other_one_nothing_to_switch() {
    let pins = wide_pins(["+5V", "+5V_SW", "/EN", "GND", "/NC"]);
    let rows: [Row; 2] = [usb!("J1", "+5V"), mcu!("U3", "+5V", "/EN")];
    let b = own_board(&pins, &rows, &wide(TWO_ENABLES));
    assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::Off));
    assert_eq!(b.states.switched, []);
}

#[test]
fn two_enables_on_rails_are_one_control() {
    let pins = wide_pins(["+5V", "+5V_SW", "+3V3", "+1V8", "/NC"]);
    let rows: [Row; 3] = [
        usb!("J1", "+5V"),
        ldo!("U2", "+5V", "+5V", "+3V3"),
        ldo!("U3", "+5V", "+5V", "+1V8"),
    ];
    let b = own_board(&pins, &rows, &wide(TWO_ENABLES));
    let u1 = b.board.part_by_designator("U1").unwrap();
    let mut feeds = b.states.feeds.iter().filter(|f| f.part == u1);
    let feed = feeds.next().unwrap();
    assert_eq!(
        (&feed.control.value, &feed.terms),
        (
            &Control::Rails {
                rails: BTreeSet::from([b.net("+3V3"), b.net("+1V8")]),
                inverted: false,
            },
            &None
        )
    );
    assert_eq!(b.with(&[b.stated("+1V8")], "+5V_SW"), Some(Level::Off));
}

#[test]
fn one_of_two_enables_is_enough_where_the_circuit_says_so() {
    // Two switches side by side, each with an enable of its own: one way that either pin closes
    let second = "on = { high = [\"EN\"] }\n[[part.circuit.switch]]\nname = \"S2\"\n\
                  between = [\"VINT\", \"VBUS\"]\non = { high = [\"EN2\"] }\noff = \"blocks\"\n\
                  doc = \"D p. 2\"";
    let pins = wide_pins(["+5V", "+5V_SW", "/EN", "/EN2", "/NC"]);
    let rows: [Row; 3] = [
        usb!("J1", "+5V"),
        mcu!("U3", "+5V", "/EN"),
        mcu!("U4", "+5V", "/EN2"),
    ];
    let b = own_board(&pins, &rows, &wide(second));
    assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::On));
    let drivers: Vec<Cause> = ["U3", "U4"]
        .iter()
        .map(|designator| {
            let part = b.board.part_by_designator(designator).unwrap();
            Cause::SwitchedOff(b.board.part(part).pins[2])
        })
        .collect();
    for driver in &drivers {
        assert_eq!(b.with(&[*driver], "+5V_SW"), Some(Level::On), "{driver:?}");
    }
    assert_eq!(b.with(&drivers, "+5V_SW"), Some(Level::Off));
}

#[test]
fn a_switch_needs_its_own_supply_when_power_comes_in_at_neither_named_pin() {
    let keys = "on = { powered_any = [\"VINT\", \"VAUX\"] }";
    let board = |vint: &str, vbus: &str| {
        let pins = wide_pins([vint, vbus, "/NC1", "/NC2", "+VBAT"]);
        let rows: [Row; 2] = [usb!("J1", "+5V"), battery!("BT1", "+VBAT")];
        own_board(&pins, &rows, &wide(keys))
    };
    // VINT is the output, and cannot start the switch that feeds it
    let b = board("+5V_SW", "+5V");
    assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::On));
    assert_eq!(b.with(&[b.absent("BT1")], "+5V_SW"), Some(Level::Off));
    // VINT is the input: power there is all it needs
    let b = board("+5V", "+5V_SW");
    assert_eq!(b.with(&[b.absent("BT1")], "+5V_SW"), Some(Level::On));
}

#[test]
fn a_pass_gate_passes_up_to_the_supply_of_its_limit() {
    let keys = "on = { powered = [\"VINT\"] }\npasses_up_to = \"VAUX\"";
    let pins = wide_pins(["+5V", "+5V_SW", "/NC1", "/NC2", "+3V3"]);
    let rows: [Row; 2] = [usb!("J1", "+5V"), ldo!("U2", "+5V", "+5V", "+3V3")];
    let mut b = own_board(&pins, &rows, &wide(keys));
    assert_eq!(b.passes("+5V", 5.0), Carried::AtMost(3.3));
    assert_eq!(b.passes("+5V", 1.8), Carried::AtMost(1.8));

    // The voltage that a state gives for the limit counts there
    b.give("low", &[], &[("+3V3", 2.5)]);
    let edge = *b.conduction.inner.edges.keys().next().unwrap();
    let from = (b.net("+5V"), 5.0);
    let carried = b
        .states
        .carried(b.graph(), edge, b.state("low"), from)
        .unwrap();
    assert_eq!(carried, Carried::AtMost(2.5));
}

#[test]
fn a_protector_opens_above_its_voltage() {
    let keys = "on = { powered = [\"VINT\"] }\n\
                opens_above = { pins = [\"VINT\"], volts = { min = 5.5, typ = 6.0, max = 6.5 }, doc = \"D p. 3\" }";
    let pins = wide_pins(["+5V", "+5V_SW", "/NC1", "/NC2", "/NC3"]);
    let b = own_board(&pins, &[usb!("J1", "+5V")], &wide(keys));
    assert_eq!(b.passes("+5V", 5.0), Carried::Volts(5.0));
    let between = b.passes("+5V", 6.0);
    assert!(matches!(between, Carried::NotKnown(_)), "{between:?}");
    assert_eq!(b.passes("+5V", 7.0), Carried::Nothing);
}

#[test]
fn a_resistor_chooses_above_which_voltage_a_switch_opens() {
    let keys = "on = { powered = [\"VINT\"] }\n[part.circuit.switch.opens_above]\npins = [\"VINT\"]\n\
                set_by = \"EN2\"\nvolts = [{ ohms = 20e3, min = 23.0, typ = 24.0, max = 25.0 }, \
                { ohms = 301e3, min = 6.2, typ = 6.4, max = 6.6 }]\ndoc = \"D p. 3\"";
    let board = |ohms: &str| {
        let pins = wide_pins(["+5V", "+5V_SW", "/NC1", "/SET", "/NC2"]);
        let rows: [Row; 2] = [
            usb!("J1", "+5V"),
            two!("R1", "Device:R", ohms, "/SET", "GND"),
        ];
        own_board(&pins, &rows, &wide(keys))
    };
    let b = board("20k");
    assert_eq!(b.passes("+5V", 10.0), Carried::Volts(10.0));
    assert_eq!(b.passes("+5V", 26.0), Carried::Nothing);
    let b = board("301k");
    assert_eq!(b.passes("+5V", 10.0), Carried::Nothing);

    // No row has this resistor: nothing says that the switch opens
    let b = board("47k");
    assert_eq!(b.passes("+5V", 5.0), Carried::AtMost(5.0));
    for volts in [10.0, 26.0] {
        let carried = b.passes("+5V", volts);
        assert!(matches!(carried, Carried::NotKnown(_)), "{carried:?}");
    }
}

/// A load switch from IN to OUT of the part file `NAME.toml`; `more` are further lines of the switch
fn plain_switch(name: &str, more: &str) -> String {
    format!(
        r#"
[docs]
D = "Test part, Rev. A"
[[part]]
name = "{name}"
match = ["{name}*"]
class = "load switch"
[[part.pin]]
names = ["IN", "OUT", "GND"]
doc = "D p. 1"
[part.circuit]
[[part.circuit.switch]]
name = "S"
between = ["IN", "OUT"]
on = {{ powered = ["IN"] }}
off = "blocks"
doc = "D p. 2"
{more}
"#
    )
}

#[test]
fn a_given_voltage_passes_a_switch_and_stops_at_an_open_one() {
    let pins = |out| {
        [
            ("IN", "power_in", "+5V"),
            ("OUT", "power_out", out),
            ("GND", "power_in", "GND"),
        ]
    };
    let (plain, guarded) = (pins("+5V_A"), pins("+5V_B"));
    let limit =
        "opens_above = { pins = [\"IN\"], volts = { min = 5.5, max = 6.5 }, doc = \"D p. 3\" }";
    let files = [plain_switch("PLAIN1", ""), plain_switch("GUARD1", limit)];
    let mut b = Bench::with_parts(
        &[
            ("U1", "Power:PLAIN1", "PLAIN1", "Load switch", &plain),
            ("U2", "Power:GUARD1", "GUARD1", "Load switch", &guarded),
            usb!("J1", "+5V"),
        ],
        &[("plain.toml", &files[0]), ("guard.toml", &files[1])],
    );
    b.give("high", &[], &[("+5V", 9.0)]);
    b.give("low", &[], &[("+5V", 4.5)]);
    b.give("between", &[], &[("+5V", 6.0)]);
    let volts = |state: &str, net: &str| b.state(state).voltage(b.net(net)).map(|s| s.nominal);
    assert_eq!(volts("high", "+5V_A"), Some(9.0));
    assert_eq!(volts("high", "+5V_B"), None);
    assert_eq!(volts("low", "+5V_A"), Some(4.5));
    assert_eq!(volts("low", "+5V_B"), Some(4.5));
    // Whether it is open is not known, so all of it may arrive
    assert_eq!(volts("between", "+5V_B"), Some(6.0));
    let least = |state: &str| b.state(state).voltage(b.net("+5V_B")).map(|s| s.min);
    assert_eq!(least("low"), Some(4.5));
    assert_eq!(least("between"), Some(0.0));
    // Nothing else feeds the rail behind the open protector
    for (state, behind) in [
        ("high", Level::Off),
        ("between", Level::Unknown),
        ("low", Level::On),
    ] {
        assert_eq!(b.level(state, "+5V_B"), Some(behind), "{state}");
        assert_eq!(b.level(state, "+5V_A"), Some(Level::On), "{state}");
    }
    // The 5 V of its name are not there
    assert!(!b.state("high").has_usual_voltage(b.net("+5V_B")));
    assert!(b.state("low").has_usual_voltage(b.net("+5V_B")));
    assert_eq!(
        b.why("+5V_B", "+5V_A").as_deref(),
        Some("U2 opens at the voltage")
    );
}

#[test]
fn a_body_diode_conducts_without_the_supply_of_the_part() {
    let keys = "on = { powered = [\"VAUX\"] }";
    let file = wide(keys).replace("off = \"blocks\"", "off = { diode_from = \"VINT\" }");
    let pins = wide_pins(["+5V", "+5V_SW", "/NC1", "/NC2", "+VBAT"]);
    let rows: [Row; 2] = [usb!("J1", "+5V"), battery!("BT1", "+VBAT")];
    let b = own_board(&pins, &rows, &file);
    assert_eq!(b.with(&[b.absent("BT1")], "+5V_SW"), Some(Level::On));
}

#[test]
fn a_pull_to_a_supply_joins_no_pins() {
    // U1.1 on one net, U1.2 on another, and what is between them
    let joined = |one: &str, other: &str, between: &[Row]| {
        let pins = [("X1", P, one), ("X2", P, other), ("GND", "power_in", "GND")];
        let mut rows: Vec<Row> = vec![("U1", "Test:CHIP", "CHIP", "IC", &pins)];
        rows.extend_from_slice(between);
        let b = Bench::with_parts(&rows, &[]);
        let part = b.board.part_by_designator("U1").unwrap();
        conducts::joined(b.graph(), &b.board.part(part).pins[..2])
    };
    let is_not_known = |answer: Conducts| matches!(answer, Conducts::NotKnown(_));
    assert_eq!(joined("/CC", "/CC", &[]), Conducts::Yes);
    assert_eq!(joined("/CC", "/G", &[]), Conducts::No);
    assert_eq!(
        joined("/CC", "/G", &[two!("R1", "Device:R", "0", "/CC", "/G")]),
        Conducts::Yes
    );
    // A fixed Rd on the line, with the gate of the other one on ground
    assert_eq!(
        joined(
            "/CC",
            "GND",
            &[two!("R1", "Device:R", "5.1k", "/CC", "GND")]
        ),
        Conducts::No
    );
    // Each pulled down by itself
    let both: [Row; 2] = [
        two!("R1", "Device:R", "5.1k", "/CC", "GND"),
        two!("R2", "Device:R", "10k", "/G", "GND"),
    ];
    assert_eq!(joined("/CC", "/G", &both), Conducts::No);
    // A small resistor to ground is no pull, and one between two signals may join them
    assert!(is_not_known(joined(
        "/CC",
        "GND",
        &[two!("R1", "Device:R", "10", "/CC", "GND")]
    )));
    assert!(is_not_known(joined(
        "/CC",
        "/G",
        &[two!("R1", "Device:R", "10k", "/CC", "/G")]
    )));
}

#[test]
fn a_switch_without_its_own_supply_is_not_surely_on() {
    let keys = "on = { powered = [\"VAUX\"] }";
    let level = |vaux: &str| {
        let pins = wide_pins(["+5V", "+5V_SW", "/NC1", "/NC2", vaux]);
        own_board(&pins, &[usb!("J1", "+5V")], &wide(keys)).level(ALL_ON, "+5V_SW")
    };
    assert_eq!(level("+5V"), Some(Level::On));
    // Nothing shows where these take their power from
    assert_eq!(level("+1V2"), Some(Level::Unknown));
    assert_eq!(level("unconnected-(U1-VAUX-Pad5)"), Some(Level::Unknown));
    assert_eq!(level("GND"), Some(Level::Off));
}

/// A switch from IN to OUT that is on while EN is high, with a source of its own at each end: J1 at IN, BT1 at OUT
fn between_sources(off: &str, enable: &str) -> Bench {
    let file = own(off, "high = [\"EN\"]");
    let file = file.replace("VINT", "IN").replace("VBUS", "OUT");
    let pins = [
        ("IN", "power_in", "+5V"),
        ("OUT", "power_out", "+VBAT"),
        ("EN", "input", enable),
        ("GND", "power_in", "GND"),
    ];
    own_board(&pins, &[usb!("J1", "+5V"), battery!("BT1", "+VBAT")], &file)
}

#[test]
fn a_switch_between_two_sources_feeds_by_its_condition() {
    // EN is on IN. With BT1 absent the contact brings OUT up. With J1 absent nothing turns the switch on, and what the
    // diode leaks back into IN is no supply
    let b = between_sources("{ diode_from = \"OUT\" }", "+5V");
    assert_eq!(b.with(&[b.absent("BT1")], "+VBAT"), Some(Level::On));
    assert_eq!(b.with(&[b.absent("J1")], "+5V"), Some(Level::Off));
    assert_eq!(b.with(&[b.absent("J1")], "+VBAT"), Some(Level::On));

    // The same for a switch that blocks
    let b = between_sources("\"blocks\"", "+5V");
    assert_eq!(b.with(&[b.absent("BT1")], "+VBAT"), Some(Level::On));
    assert_eq!(b.with(&[b.absent("J1")], "+5V"), Some(Level::Off));

    // EN on OUT, the diode from IN to OUT: it starts the switch
    let b = between_sources("{ diode_from = \"IN\" }", "+VBAT");
    assert_eq!(b.with(&[b.absent("BT1")], "+VBAT"), Some(Level::On));
}

#[test]
fn a_switch_that_may_leave_a_diode_is_not_surely_off() {
    let pins = aoz("+5V", "+5V_SW", "/EN");
    let level = |file: &str| {
        let b = own_board(&pins, &[usb!("J1", "+5V"), mcu!("U3", "+5V", "/EN")], file);
        b.with(&[b.off("+5V_SW")], "+5V_SW")
    };
    let blocks = own("\"blocks\"", "high = [\"EN\"]");
    assert_eq!(level(&blocks), Some(Level::Off));
    // Without `off` nobody says what is left
    let unsaid = blocks.replace("off = \"blocks\"\n", "");
    assert_eq!(level(&unsaid), Some(Level::Unknown));
}

#[test]
fn a_diode_of_a_block_diagram_makes_its_feed_an_estimate() {
    let pins = aoz("+5V", "+5V_SW", "+5V_SW");
    let is_estimate = |more: &str| {
        let off = format!("{{ diode_from = \"VINT\"{more} }}");
        let b = own_board(&pins, &[usb!("J1", "+5V")], &own(&off, "high = [\"EN\"]"));
        assert_eq!(b.level(ALL_ON, "+5V_SW"), Some(Level::On));
        let mut into = b.states.feeds.iter().filter(|f| f.to == b.net("+5V_SW"));
        into.any(|f| f.control.source.is_estimate())
    };
    assert!(!is_estimate(""));
    assert!(is_estimate(", from_figure = true"));
}

#[test]
fn a_protector_that_watches_its_own_output_settles_on_nothing() {
    // SNS is behind OUT: closed it sees 9 V and opens, open it sees nothing and closes
    let limit =
        "opens_above = { pins = [\"SNS\"], volts = { min = 5.5, max = 6.5 }, doc = \"D p. 3\" }";
    let file =
        plain_switch("GUARD1", limit).replace("\"OUT\", \"GND\"]", "\"OUT\", \"SNS\", \"GND\"]");
    let pins = [
        ("IN", "power_in", "+5V"),
        ("OUT", "power_out", "+5V_SW"),
        ("SNS", P, "+5V_F"),
        ("GND", "power_in", "GND"),
    ];
    let mut b = Bench::with_parts(
        &[
            ("U1", "Power:GUARD1", "GUARD1", "Load switch", &pins),
            usb!("J1", "+5V"),
            two!("FB1", "Device:FerriteBead", "600R", "+5V_SW", "+5V_F"),
        ],
        &[("guard.toml", &file)],
    );
    b.give("high", &[], &[("+5V", 9.0)]);
    b.give("low", &[], &[("+5V", 4.5)]);
    assert_eq!(b.level("low", "+5V_SW"), Some(Level::On));
    assert_eq!(b.level("high", "+5V_SW"), Some(Level::Unknown));
    let volts = b.state("high").voltage(b.net("+5V_SW"));
    assert!(volts.is_none_or(|span| span.min == 0.0), "{volts:?}");
}

#[test]
fn a_protector_is_sure_only_beyond_its_lowest_and_highest_figure() {
    let pins = wide_pins(["+5V", "+5V_SW", "/NC1", "/NC2", "/NC3"]);
    let passes = |figures: &str, volts: f64| {
        let keys = format!(
            "on = {{ powered = [\"VINT\"] }}\n\
             opens_above = {{ pins = [\"VINT\"], volts = {{ {figures} }}, doc = \"D p. 3\" }}"
        );
        own_board(&pins, &[usb!("J1", "+5V")], &wide(&keys)).passes("+5V", volts)
    };
    let is_not_known = |carried: Carried| matches!(carried, Carried::NotKnown(_));
    assert!(is_not_known(passes("typ = 6.0", 5.0)));
    assert!(is_not_known(passes("typ = 6.0", 7.0)));
    assert_eq!(passes("min = 5.5, typ = 6.0", 5.0), Carried::Volts(5.0));
    assert!(is_not_known(passes("min = 5.5, typ = 6.0", 7.0)));
    assert!(is_not_known(passes("typ = 6.0, max = 6.5", 5.0)));
    assert_eq!(passes("typ = 6.0, max = 6.5", 7.0), Carried::Nothing);
}

#[test]
fn a_switch_to_ground_may_join_two_pins() {
    let pins = [
        ("X1", P, "/CC"),
        ("X2", P, "GND"),
        ("GND", "power_in", "GND"),
    ];
    let b = Bench::of(&[
        ("U1", "Test:CHIP", "CHIP", "IC", &pins),
        two!("SW1", "Switch:SW_Push", "SW_Push", "/CC", "GND"),
    ]);
    let part = b.board.part_by_designator("U1").unwrap();
    let joined = conducts::joined(b.graph(), &b.board.part(part).pins[..2]);
    assert!(matches!(joined, Conducts::NotKnown(_)), "{joined:?}");
}
