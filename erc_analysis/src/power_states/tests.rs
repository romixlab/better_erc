use super::*;
use crate::value::Values;
use erc_model::part_data::{McuPins, PartEntry};
use erc_model::{DirFiles, ImportOptions};
use erc_parts::db::BoardParts;
use std::fmt::Write as _;
use std::path::Path;

/// A part of a test board: designator, library id, value, description and pins (name, type, net)
pub(crate) type Row<'a> = (
    &'a str,
    &'a str,
    &'a str,
    &'a str,
    &'a [(&'a str, &'a str, &'a str)],
);

/// A board from a netlist of `parts`; every part has a library symbol of its own but the two-terminal ones
pub(crate) fn board(parts: &[Row]) -> Board {
    let (mut comps, mut libs) = (String::new(), String::new());
    let mut nets: BTreeMap<&str, String> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (designator, lib_id, value, description, pins) in parts {
        let (lib, name) = lib_id.split_once(':').unwrap();
        write!(
            comps,
            r#"(comp (ref "{designator}") (value "{value}")
              (libsource (lib "{lib}") (part "{name}") (description "{description}"))
              (sheetpath (names "/") (tstamps "/")) (tstamps "{designator}"))"#
        )
        .unwrap();
        let mut rows = String::new();
        for (i, (pin, etype, net)) in pins.iter().enumerate() {
            let number = i + 1;
            write!(
                rows,
                r#"(pin (num "{number}") (name "{pin}") (type "{etype}"))"#
            )
            .unwrap();
            write!(
                nets.entry(*net).or_default(),
                r#"(node (ref "{designator}") (pin "{number}") (pintype "{etype}"))"#
            )
            .unwrap();
        }
        if seen.insert(*lib_id) {
            write!(
                libs,
                r#"(libpart (lib "{lib}") (part "{name}") (description "{description}") (pins {rows}))"#
            )
            .unwrap();
        }
    }
    let nets: String = nets
        .iter()
        .enumerate()
        .map(|(i, (name, nodes))| format!(r#"(net (code "{}") (name "{name}") {nodes})"#, i + 1))
        .collect();
    let text = format!(
        r#"(export (version "E") (design (source "t.kicad_sch") (tool "Eeschema 8.0.9"))
        (components {comps}) (libparts {libs}) (nets {nets}))"#
    );
    erc_kicad::netlist::read(&text, "t.net").unwrap().0
}

/// A board with its analyses
pub(crate) struct Bench {
    pub board: Board,
    pub tree: PowerTree,
    pub conduction: Conduction,
    pub power: Power,
    pub states: PowerStates,
}

impl Bench {
    fn new(board: Board) -> Bench {
        Bench::with_data(board, &BTreeMap::new())
    }

    /// A board with the built-in part files and those of `files`, by name
    pub fn with_parts(parts: &[Row], files: &[(&str, &str)]) -> Bench {
        let board = board(parts);
        let own = |(name, text): &(&str, &str)| ((*name).to_owned(), (*text).to_owned());
        let data = BoardParts::of(board.view(None), &files.iter().map(own).collect());
        assert!(data.errors.is_empty(), "{:?}", data.errors);
        Bench::with_data(board, &data.entries)
    }

    fn with_data(board: Board, data: &BTreeMap<PartId, PartEntry>) -> Bench {
        let view = board.view(None);
        let classes = PartClasses::of(&board);
        let values = Values::of(view, &classes);
        let power = Power::of(view, &classes, &values);
        let feeds = Feeds::of(view, &classes, &values, &power);
        let pins = Pins::of(view, &classes, &power, data, &McuPins::default());
        let tree = PowerTree::of(view, &classes, &values, &power, &feeds, &pins, data);
        let conduction = Conduction::with_circuits(view, &classes, &values, &power, &pins, data);
        let states = PowerStates::of(view, &classes, &power, &feeds, &pins, &tree, &conduction);
        Bench {
            board,
            tree,
            conduction,
            power,
            states,
        }
    }

    fn of(parts: &[Row]) -> Bench {
        Bench::new(board(parts))
    }

    fn net(&self, name: &str) -> NetId {
        self.board.net_by_name(name).unwrap()
    }

    /// Adds a state for each switch and each source by itself, `+1V8 off` and `J1 absent`, as a project may name them
    fn each(mut self) -> Bench {
        let name = |net: &NetId| self.board.net(*net).name.clone();
        let mut given: Vec<(String, Cause)> = Vec::new();
        for switched in &self.states.switched {
            let rails: Vec<String> = switched.rails.iter().map(name).collect();
            let cause = Cause::SwitchedOff(switched.driver);
            given.push((format!("{} off", rails.join(", ")), cause));
        }
        for source in &self.states.sources {
            let designator = &self.board.part(source.part).designator;
            given.push((format!("{designator} absent"), Cause::Absent(source.part)));
        }
        for (name, cause) in given {
            self.give(&name, &[cause], &[]);
        }
        self
    }

    /// Why `off` can be off while `on` is on; an assumed answer starts with `perhaps`
    fn why(&self, off: &str, on: &str) -> Option<String> {
        let fact = self.states.off_while(self.net(off), self.net(on))?;
        let reason = fact.value.reason(&self.board);
        Some(if fact.source.is_estimate() {
            format!("perhaps {reason}")
        } else {
            reason
        })
    }

    /// Adds a state as the project gives it: what differs from everything on, and the nets with a voltage
    fn give(&mut self, name: &str, causes: &[Cause], volts: &[(&str, f64)]) {
        let state = GivenState {
            name: name.to_owned(),
            causes: causes.iter().copied().collect(),
            volts: self.volts(volts),
            source: Provenance::ProjectFile {
                file: "t.berc.toml".to_owned(),
                key: format!("states.{name}"),
            },
        };
        let graph = Graph {
            board: &self.board,
            power: &self.power,
            conduction: &self.conduction,
        };
        self.states.give(vec![state], &self.tree, graph);
    }

    fn graph(&self) -> Graph<'_> {
        Graph {
            board: &self.board,
            power: &self.power,
            conduction: &self.conduction,
        }
    }

    fn volts(&self, volts: &[(&str, f64)]) -> BTreeMap<NetId, Span> {
        let exact = |v: f64| Span {
            min: v,
            nominal: v,
            max: v,
        };
        volts
            .iter()
            .map(|(n, v)| (self.net(n), exact(*v)))
            .collect()
    }

    fn stated(&self, net: &str) -> Cause {
        Cause::Stated(self.net(net))
    }

    fn absent(&self, designator: &str) -> Cause {
        Cause::Absent(self.board.part_by_designator(designator).unwrap())
    }

    /// The driver of the supply of a rail switched off
    fn off(&self, rail: &str) -> Cause {
        let rail = self.net(rail);
        let mut switched = self.states.switched.iter();
        Cause::SwitchedOff(switched.find(|s| s.rails.contains(&rail)).unwrap().driver)
    }

    /// The level of a net with these causes together
    fn with(&self, causes: &[Cause], net: &str) -> Option<Level> {
        let causes = causes.iter().copied().collect();
        let state = self.states.state(
            "t".to_owned(),
            causes,
            &BTreeMap::new(),
            &self.tree,
            self.graph(),
        );
        state.level(self.net(net))
    }

    /// With `rail` switched off alone
    fn without(&self, rail: &str) -> PowerState {
        let causes = BTreeSet::from([self.off(rail)]);
        let volts = BTreeMap::new();
        self.states
            .state("t".to_owned(), causes, &volts, &self.tree, self.graph())
    }

    /// The rails of each switch
    fn groups(&self) -> BTreeSet<Vec<&str>> {
        let name = |n: &NetId| self.board.net(*n).name.as_str();
        let switched = self.states.switched.iter();
        switched
            .map(|s| s.rails.iter().map(name).collect())
            .collect()
    }

    fn state(&self, name: &str) -> &PowerState {
        self.states.states.iter().find(|s| s.name == name).unwrap()
    }

    fn level(&self, state: &str, net: &str) -> Option<Level> {
        self.state(state).level(self.net(net))
    }

    fn sources(&self) -> Vec<&str> {
        let sources = self.states.sources.iter();
        sources
            .map(|s| self.board.part(s.part).designator.as_str())
            .collect()
    }

    fn state_names(&self) -> BTreeSet<&str> {
        self.states.states.iter().map(|s| s.name.as_str()).collect()
    }
}

const P: &str = "passive";

/// A two-terminal part's row
macro_rules! two {
    ($d:expr, $lib:expr, $value:expr, $a:expr, $b:expr) => {
        ($d, $lib, $value, "", &[("~", P, $a), ("~", P, $b)])
    };
}

/// A Schottky diode's row, from anode to cathode
macro_rules! diode {
    ($d:expr, $a:expr, $k:expr) => {
        (
            $d,
            "Device:D_Schottky",
            "SS34",
            "Schottky diode",
            &[("K", P, $k), ("A", P, $a)],
        )
    };
}

/// A USB-C port's row
macro_rules! usb {
    ($d:expr, $net:expr) => {
        (
            $d,
            "Connector:USB_C_Receptacle_PowerOnly_6P",
            "USB",
            "USB Type-C receptacle",
            &[("VBUS", P, $net), ("GND", P, "GND")],
        )
    };
}

/// A battery's row
macro_rules! battery {
    ($d:expr, $net:expr) => {
        (
            $d,
            "Device:Battery_Cell",
            "18650",
            "Battery cell",
            &[("+", P, $net), ("-", P, "GND")],
        )
    };
}

/// A regulator's row: input, enable and output net
macro_rules! ldo {
    ($d:expr, $from:expr, $enable:expr, $to:expr) => {
        (
            $d,
            "Regulator_Linear:LDO_EN_Test",
            "LDO",
            "Linear regulator",
            &[
                ("IN", "power_in", $from),
                ("GND", "power_in", "GND"),
                ("EN", "input", $enable),
                ("OUT", "power_out", $to),
            ],
        )
    };
}

/// An MCU's row: its supply and the net of `PA0`
macro_rules! mcu {
    ($d:expr, $supply:expr, $pa0:expr) => {
        (
            $d,
            "MCU_Test:Chip",
            "MCU",
            "Microcontroller",
            &[
                ("VDD", "power_in", $supply),
                ("VSS", "power_in", "GND"),
                ("PA0", "bidirectional", $pa0),
            ],
        )
    };
}

/// A P-channel MOSFET's row: gate, source and drain net
macro_rules! pmos {
    ($d:expr, $g:expr, $s:expr, $drain:expr) => {
        (
            $d,
            "Device:Q_PMOS_GSD",
            "PMOS",
            "P-MOSFET transistor, gate/source/drain",
            &[("G", "input", $g), ("S", P, $s), ("D", P, $drain)],
        )
    };
}

// Behind the macros, which are only known below them
mod circuits;
mod ways;

fn fixture() -> Bench {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/analyses");
    let options = ImportOptions::default();
    let imported =
        erc_kicad::project::read(&DirFiles(dir), "power_states.kicad_sch", &options).unwrap();
    Bench::new(imported.design.boards.into_iter().next().unwrap())
}

#[test]
fn the_sources_are_what_comes_from_outside() {
    let b = fixture();
    let found: BTreeSet<&str> = b.sources().into_iter().collect();
    let expected = BTreeSet::from(["BT1", "J1"]);
    assert_eq!(found, expected, "J2 is a signal, J3 hands +3V3 out");
}

#[test]
fn only_all_on_and_off_are_listed_by_themselves() {
    let b = fixture();
    let names: Vec<&str> = b.states.states.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, [ALL_ON, OFF]);
    let groups = b.groups();
    assert_eq!(
        groups,
        BTreeSet::from([vec!["+1V8"], vec!["+3V3_SD"], vec!["+2V8"]])
    );
}

#[test]
fn no_rail_has_power_in_off() {
    let b = fixture();
    let off = b.state(OFF);
    assert_eq!(
        off.causes,
        BTreeSet::from([b.absent("J1"), b.absent("BT1")])
    );
    let nets: Vec<NetId> = b.state(ALL_ON).levels.keys().copied().collect();
    assert!(!nets.is_empty());
    assert!(nets.iter().all(|net| off.is_off(*net)));
}

#[test]
fn a_switch_no_listed_state_changes_answers_nothing() {
    let mut b = fixture();
    assert_eq!(b.why("+1V8", "+3V3"), None);
    b.give("idle", &[b.off("+2V8")], &[]);
    assert_eq!(b.why("+1V8", "+3V3"), None);
    b.give("sleep", &[b.off("+1V8")], &[]);
    assert!(b.why("+1V8", "+3V3").is_some());
}

#[test]
fn a_firmware_pin_switches_a_regulator() {
    let b = fixture().each();
    let why = b.why("+1V8", "+3V3");
    assert_eq!(why.as_deref(), Some("U2.3 (PA0) switches off U3.3 (EN)"));
    assert_eq!(b.why("+3V3", "+1V8"), None, "it is made from +3V3");
    assert!(b.states.needs(b.net("+1V8"), b.net("+3V3")));
    assert!(!b.states.needs(b.net("+3V3"), b.net("+1V8")));
    let switches = b.states.switches(b.net("+1V8"));
    assert_eq!(switches.len(), 1);
    assert!(b.states.switches(b.net("+3V3")).is_empty());
}

#[test]
fn a_firmware_pin_switches_a_transistor_through_another() {
    let b = fixture().each();
    let why = b.why("+3V3_SD", "+3V3");
    assert_eq!(why.as_deref(), Some("U2.4 (PA1) switches off Q1.1 (G)"));
    let state = b.state("+3V3_SD off");
    let unpowered = b.states.unpowered(state, &b.tree, &b.board);
    let sensor = b.board.part_by_designator("U8").unwrap();
    assert_eq!(unpowered, BTreeSet::from([sensor]));
}

#[test]
fn a_header_pin_switches_a_regulator() {
    let b = fixture().each();
    let why = b.why("+2V8", "+VSYS");
    assert_eq!(why.as_deref(), Some("J2.1 (Pin_1) switches off U6.3 (EN)"));
}

#[test]
fn either_source_keeps_the_common_rail_on() {
    let b = fixture().each();
    assert_eq!(b.why("+5V_USB", "+3V3").as_deref(), Some("J1 is absent"));
    assert_eq!(b.why("+VBAT", "+3V3").as_deref(), Some("BT1 is absent"));
    assert_eq!(b.why("+3V3", "+5V_USB"), None);
    assert_eq!(b.why("+VSYS", "+VBAT"), None);
    assert_eq!(b.why("+3V3", "+VSYS"), None, "an enable on its own input");
}

#[test]
fn a_power_good_output_passes_the_loss_on() {
    let b = fixture().each();
    assert_eq!(b.why("+2V5", "+3V3").as_deref(), Some("J1 is absent"));
    assert_eq!(b.why("+1V2", "+2V5"), None);
}

#[test]
fn an_enable_nothing_drives_may_switch() {
    let mut b = fixture();
    assert!(b.states.has_origin(b.net("+1V5")));
    let u7 = b.board.part_by_designator("U7").unwrap();
    let unclear = vec![(u7, BTreeSet::from([b.net("+1V5")]))];
    assert_eq!(b.states.unclear_switches(), unclear);
    assert_eq!(b.why("+1V5", "+3V3"), None, "no state has it off");

    b.give("sleep", &[b.stated("+1V5")], &[]);
    assert!(b.states.unclear_switches().is_empty());
    let why = b.why("+1V5", "+3V3");
    assert_eq!(
        why.as_deref(),
        Some("the project file has it off in the state `sleep`")
    );
}

#[test]
fn an_active_low_load_switch_on_the_usb_port() {
    let b = Bench::of(&[
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        (
            "U1",
            "Power_Management:Switch",
            "SWITCH",
            "Load switch",
            &[
                ("VIN", "power_in", "+5V_USB"),
                ("VOUT", "power_out", "+5V_SYS"),
                ("ENB", "input", "/PATH"),
                ("GND", "power_in", "GND"),
            ],
        ),
        mcu!("U2", "+VBAT", "/PATH"),
    ])
    .each();
    let why = b.why("+5V_SYS", "+5V_USB");
    assert_eq!(why.as_deref(), Some("U2.3 (PA0) switches off U1.3 (ENB)"));
    let feed = b.states.switches(b.net("+5V_SYS"))[0];
    assert!(matches!(
        feed.control.value,
        Control::Driven { high: false, .. }
    ));
    assert!(b.why("+5V_SYS", "+VBAT").is_some());
}

#[test]
fn a_reverse_polarity_transistor_is_no_switch() {
    let b = Bench::of(&[
        usb!("J1", "+5V_IN"),
        pmos!("Q1", "/GATE", "+5V", "+5V_IN"),
        two!("R1", "Device:R", "100k", "/GATE", "GND"),
    ])
    .each();
    assert_eq!(b.why("+5V", "+5V_IN"), None);
    assert!(b.states.needs(b.net("+5V"), b.net("+5V_IN")));
}

#[test]
fn of_back_to_back_transistors_the_second_switches() {
    let b = Bench::of(&[
        usb!("J1", "+5V_IN"),
        battery!("BT1", "+VBAT"),
        pmos!("Q1", "/GATE", "/MID", "+5V_IN"),
        pmos!("Q2", "/GATE", "/MID", "+5V"),
        two!("R1", "Device:R", "100k", "/GATE", "/MID"),
        (
            "Q3",
            "Device:Q_NMOS_GSD",
            "NMOS",
            "N-MOSFET transistor, gate/source/drain",
            &[("G", "input", "/PATH"), ("S", P, "GND"), ("D", P, "/GATE")],
        ),
        mcu!("U1", "+VBAT", "/PATH"),
    ])
    .each();
    let why = b.why("+5V", "+5V_IN");
    assert_eq!(why.as_deref(), Some("U1.3 (PA0) switches off Q2.1 (G)"));
}

#[test]
fn a_supply_that_is_on_while_another_is_absent() {
    let b = Bench::of(&[
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        pmos!("Q1", "+5V_USB", "+VBAT", "+VAUX"),
        two!("R1", "Device:R", "100k", "+5V_USB", "GND"),
    ])
    .each();
    let why = b.why("+VAUX", "+VBAT");
    assert_eq!(why.as_deref(), Some("every supply is present"));
    assert_eq!(b.why("+VBAT", "+VAUX"), None);
    assert_eq!(b.why("+5V_USB", "+VAUX").as_deref(), Some("J1 is absent"));
}

#[test]
fn one_pin_switches_two_supplies_together() {
    let b = Bench::of(&[
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+VBAT", "/RUN", "+1V8"),
        ldo!("U2", "+VBAT", "/RUN", "+2V5"),
        mcu!("U3", "+VBAT", "/RUN"),
    ])
    .each();
    assert_eq!(b.why("+1V8", "+2V5"), None);
    assert_eq!(b.why("+2V5", "+1V8"), None);
    assert_eq!(b.groups(), BTreeSet::from([vec!["+1V8", "+2V5"]]));
}

#[test]
fn three_sources_keep_a_common_rail_on() {
    let b = Bench::of(&[
        usb!("J1", "+5V_A"),
        usb!("J2", "+5V_B"),
        battery!("BT1", "+VBAT"),
        diode!("D1", "+5V_A", "+VSYS"),
        diode!("D2", "+5V_B", "+VSYS"),
        diode!("D3", "+VBAT", "+VSYS"),
    ])
    .each();
    assert_eq!(b.why("+VSYS", "+VBAT"), None);
    assert_eq!(b.why("+5V_A", "+VSYS").as_deref(), Some("J1 is absent"));
}

#[test]
fn a_rail_from_nowhere_answers_nothing() {
    let b = Bench::of(&[
        battery!("BT1", "+VBAT"),
        mcu!("U1", "+VBAT", "/A"),
        mcu!("U2", "+3V3", "/A"),
    ])
    .each();
    assert!(!b.states.has_origin(b.net("+3V3")));
    assert_eq!(b.why("+3V3", "+VBAT"), None);
    assert!(!b.states.needs(b.net("+3V3"), b.net("+VBAT")));
    let level = b.states.states[0].level(b.net("+3V3"));
    assert_eq!(level, Some(Level::Unknown));
}

#[test]
fn a_battery_on_a_net_without_a_rail_name() {
    let b = Bench::of(&[
        battery!("BT1", "Net-(BT1-+)"),
        pmos!("Q1", "/PWR_ON", "+VSYS", "Net-(BT1-+)"),
        ldo!("U1", "+VSYS", "+VSYS", "+3V3"),
    ]);
    assert!(b.states.has_origin(b.net("+3V3")));
}

/// A battery with a regulator that is always on, an MCU on it, and a regulator the MCU switches
fn sleeper() -> Bench {
    Bench::of(&[
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+VBAT", "+VBAT", "+3V3"),
        two!("R1", "Device:R", "0", "+3V3", "+3V3A"),
        mcu!("U2", "+3V3", "/RUN"),
        mcu!("U4", "+3V3A", "/OTHER"),
        ldo!("U3", "+3V3", "/RUN", "+1V8"),
    ])
}

#[test]
fn a_state_of_the_project_says_what_is_off_and_at_which_voltage() {
    let mut b = sleeper();
    b.give("sleep", &[b.off("+1V8")], &[("+3V3", 1.8)]);
    assert_eq!(b.level("sleep", "+1V8"), Some(Level::Off));
    for net in ["+3V3", "+3V3A", "+VBAT"] {
        assert_eq!(b.level("sleep", net), Some(Level::On), "{net}");
    }
    let volts = |state: &str, net: &str| b.state(state).voltage(b.net(net)).map(|s| s.nominal);
    assert_eq!(volts("sleep", "+3V3"), Some(1.8));
    assert_eq!(volts("sleep", "+3V3A"), Some(1.8), "through 0 Ohm");
    assert_eq!(volts("sleep", "+VBAT"), None);
    assert_eq!(volts(ALL_ON, "+3V3"), None);
}

#[test]
fn a_rail_stated_off_takes_down_what_it_feeds() {
    let mut b = sleeper();
    b.give("shelf", &[b.stated("+3V3")], &[("+VBAT", 3.7)]);
    for net in ["+3V3", "+3V3A", "+1V8"] {
        assert_eq!(b.level("shelf", net), Some(Level::Off), "{net}");
    }
    assert_eq!(b.level("shelf", "+VBAT"), Some(Level::On));
    // The schematic has no way to it: the enable of U1 is on its own input
    let why = b.why("+3V3", "+VBAT");
    assert_eq!(
        why.as_deref(),
        Some("the project file has it off in the state `shelf`")
    );
}

#[test]
fn a_voltage_does_not_switch_on_what_the_state_has_off() {
    let mut b = sleeper();
    b.give("odd", &[b.absent("BT1")], &[("+3V3", 1.8)]);
    assert_eq!(b.level("odd", "+3V3"), Some(Level::Off));
    assert_eq!(b.state("odd").voltage(b.net("+3V3")), None);
}

#[test]
fn a_voltage_says_that_a_rail_of_unknown_supply_is_on() {
    let mut b = Bench::of(&[
        mcu!("U1", "+3V3", "/A"),
        battery!("BT1", "+VBAT"),
        two!("R1", "Device:R", "0", "+3V3", "+3V3A"),
        mcu!("U2", "+3V3A", "/B"),
    ]);
    b.give("plain", &[], &[]);
    b.give("low", &[], &[("+3V3", 1.8)]);
    assert_eq!(b.level("plain", "+3V3"), Some(Level::Unknown));
    assert_eq!(b.level("low", "+3V3"), Some(Level::On));
    assert_eq!(b.level("low", "+3V3A"), Some(Level::On));
}

#[test]
fn a_state_of_the_project_has_no_name_of_the_first_two() {
    let mut b = sleeper();
    b.give(OFF, &[], &[]);
    b.give(ALL_ON, &[b.absent("BT1")], &[]);
    b.give("sleep", &[b.off("+1V8")], &[]);
    let states = b.states.states.iter();
    let names: Vec<(&str, bool)> = states
        .map(|s| (s.name.as_str(), s.source.is_some()))
        .collect();
    assert_eq!(names, [(ALL_ON, false), (OFF, false), ("sleep", true)]);
}

#[test]
fn a_board_without_a_supply_takes_a_state_of_the_project() {
    let mut b = Bench::of(&[two!("R1", "Device:R", "10k", "/A", "/B")]);
    assert_eq!(b.state_names(), BTreeSet::from([ALL_ON, OFF]));
    b.give("sleep", &[], &[]);
    assert_eq!(b.level("sleep", "/A"), None);
}

/// Two supplies from two sources: `+3V3` from the USB with `+1V8` switched behind it, `+2V8` switched from the battery
fn two_ways() -> Bench {
    Bench::of(&[
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+5V_USB", "/EN_A", "+3V3"),
        ldo!("U3", "+3V3", "/EN_B", "+1V8"),
        ldo!("U4", "+VBAT", "/EN_C", "+2V8"),
        ldo!("U5", "+VBAT", "+VBAT", "+3V0"),
        (
            "U2",
            "MCU_Test:Wide",
            "MCU",
            "Microcontroller",
            &[
                ("VDD", "power_in", "+3V0"),
                ("VSS", "power_in", "GND"),
                ("PA0", "bidirectional", "/EN_A"),
                ("PA1", "bidirectional", "/EN_B"),
                ("PA2", "bidirectional", "/EN_C"),
            ],
        ),
    ])
}

#[test]
fn two_switches_are_off_together() {
    let b = two_ways();
    let both = [b.off("+1V8"), b.off("+2V8")];
    assert_eq!(b.with(&both, "+1V8"), Some(Level::Off));
    assert_eq!(b.with(&both, "+2V8"), Some(Level::Off));
    assert_eq!(b.with(&both, "+3V3"), Some(Level::On));
    // One alone leaves the other supply on
    assert_eq!(b.with(&both[..1], "+2V8"), Some(Level::On));
}

#[test]
fn a_rail_is_off_by_its_own_switch_or_by_one_before_it() {
    let b = two_ways();
    let (own, before) = (b.off("+1V8"), b.off("+3V3"));
    let by = |causes: &[Cause]| {
        let causes = causes.iter().copied().collect();
        b.states.off_by(b.net("+1V8"), &causes)
    };
    assert_eq!(by(&[own]), [own]);
    assert_eq!(by(&[before]), [before]);
    assert_eq!(by(&[b.absent("J1")]), [b.absent("J1")]);
    assert_eq!(by(&[own, before]).len(), 2);
    assert!(by(&[b.off("+2V8")]).is_empty(), "it is on");
}

#[test]
fn a_switch_behind_one_that_is_off_has_no_effect() {
    let b = two_ways();
    let taken = |change: Cause, causes: &[Cause]| {
        let causes = causes.iter().copied().collect();
        b.states.taken_by(&BTreeSet::from([change]), &causes)
    };
    let (own, before) = (b.off("+1V8"), b.off("+3V3"));
    assert_eq!(taken(own, &[before]), [before]);
    assert_eq!(taken(own, &[before, own]), [before], "also once it is off");
    assert_eq!(taken(own, &[b.absent("J1")]), [b.absent("J1")]);
    assert!(taken(own, &[]).is_empty());
    assert!(taken(own, &[b.off("+2V8")]).is_empty());
    assert!(taken(before, &[own]).is_empty(), "it still takes +3V3 down");
}

#[test]
fn a_regulator_with_an_enable_of_its_own_is_a_switch_of_its_own() {
    let b = two_ways();
    let expected = BTreeSet::from([vec!["+3V3"], vec!["+1V8"], vec!["+2V8"]]);
    assert_eq!(b.groups(), expected);
    // It is off with the switch before it too
    assert!(b.without("+3V3").is_off(b.net("+1V8")));
}

/// A load switch that an MCU turns on, with `+SW` behind it, and `more`
fn behind_a_switch(more: &[Row]) -> Bench {
    let mut parts: Vec<Row> = vec![
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+VBAT", "+VBAT", "+3V3"),
        (
            "U2",
            "MCU_Test:Two",
            "MCU",
            "Microcontroller",
            &[
                ("VDD", "power_in", "+3V3"),
                ("VSS", "power_in", "GND"),
                ("PA0", "bidirectional", "/RUN"),
                ("PA1", "bidirectional", "/OTHER"),
            ],
        ),
        ldo!("U3", "+VBAT", "/RUN", "+SW"),
    ];
    parts.extend(more);
    Bench::of(&parts)
}

#[test]
fn a_regulator_without_enable_goes_with_the_switch_before_it() {
    let b = behind_a_switch(&[(
        "U4",
        "Regulator_Linear:LDO_Test",
        "LDO",
        "Linear regulator",
        &[
            ("IN", "power_in", "+SW"),
            ("GND", "power_in", "GND"),
            ("OUT", "power_out", "+1V8"),
        ],
    )]);
    assert_eq!(b.groups(), BTreeSet::from([vec!["+SW", "+1V8"]]));
}

#[test]
fn an_enable_tied_to_the_input_goes_with_the_switch_before_it() {
    let b = behind_a_switch(&[ldo!("U4", "+SW", "+SW", "+1V8")]);
    assert_eq!(b.groups(), BTreeSet::from([vec!["+SW", "+1V8"]]));
}

#[test]
fn an_enable_pulled_to_the_switched_rail_goes_with_the_switch() {
    let b = behind_a_switch(&[
        ldo!("U4", "+SW", "/EN", "+1V8"),
        two!("R1", "Device:R", "100k", "+SW", "/EN"),
    ]);
    assert_eq!(b.groups(), BTreeSet::from([vec!["+SW", "+1V8"]]));
}

#[test]
fn an_enable_on_the_same_line_goes_with_the_switch() {
    let b = behind_a_switch(&[
        ldo!("U4", "+SW", "/RUN", "+1V8"),
        ldo!("U5", "+VBAT", "/RUN", "+2V5"),
    ]);
    assert_eq!(b.groups(), BTreeSet::from([vec!["+1V8", "+2V5", "+SW"]]));
}

#[test]
fn an_enable_on_another_line_is_another_switch() {
    let b = behind_a_switch(&[ldo!("U4", "+SW", "/OTHER", "+1V8")]);
    assert_eq!(b.groups(), BTreeSet::from([vec!["+SW"], vec!["+1V8"]]));
    assert!(b.without("+SW").is_off(b.net("+1V8")));
    assert!(!b.without("+1V8").is_off(b.net("+SW")));
}

#[test]
fn a_chain_goes_with_the_switch_before_it_at_any_depth() {
    let b = behind_a_switch(&[
        ldo!("U4", "+SW", "+SW", "+2V5"),
        ldo!("U5", "+2V5", "+2V5", "+1V2"),
        // Its supply is on without the switch, its enable is not
        ldo!("U6", "+VBAT", "+2V5", "+1V0"),
        ldo!("U7", "+VBAT", "+VBAT", "+3V0"),
    ]);
    let expected = BTreeSet::from([vec!["+SW", "+1V0", "+1V2", "+2V5"]]);
    assert_eq!(b.groups(), expected);
}

#[test]
fn a_rail_goes_with_the_switch_of_its_supply_not_of_its_enable() {
    let b = behind_a_switch(&[
        ldo!("U4", "+VBAT", "/OTHER", "+5V"),
        ldo!("U5", "+5V", "+SW", "+1V8"),
    ]);
    let expected = BTreeSet::from([vec!["+SW"], vec!["+5V", "+1V8"]]);
    assert_eq!(b.groups(), expected);
    assert!(b.without("+SW").is_off(b.net("+1V8")));
}

#[test]
fn an_answer_lists_every_state_it_holds_in() {
    let mut b = two_ways().each();
    b.give("sleep", &[b.off("+1V8"), b.off("+2V8")], &[]);
    let states = |b: &Bench, off: &str, on: &str| {
        let fact = b.states.off_while(b.net(off), b.net(on)).unwrap();
        fact.value.states
    };
    assert_eq!(
        states(&b, "+1V8", "+VBAT"),
        ["+3V3 off", "+1V8 off", "J1 absent", "sleep"]
    );
    assert_eq!(
        states(&b, "+2V8", "+5V_USB"),
        ["+2V8 off", "BT1 absent", "sleep"]
    );
}

/// A board whose connector J5 lost the linked board `radio`, which brought `+5V_IN` there, and a battery supply
fn without_radio(is_taken_off: bool) -> Bench {
    let mut board = board(&[
        (
            "J5",
            "Connector_Generic:Conn_01x02",
            "RADIO",
            "Generic connector",
            &[("1", P, "+5V_IN"), ("2", P, "GND")],
        ),
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+5V_IN", "+5V_IN", "+3V3"),
        mcu!("U2", "+3V3", "/A"),
        ldo!("U3", "+VBAT", "+VBAT", "+1V8"),
        mcu!("U4", "+1V8", "/B"),
    ]);
    if is_taken_off {
        let j5 = board.part_by_designator("J5").unwrap();
        board.open.insert(j5, "radio".to_owned());
    }
    Bench::new(board)
}

#[test]
fn the_power_a_board_brought_is_gone_with_it() {
    let mut b = without_radio(true);
    assert!(b.states.states.is_empty(), "the project names none");
    let resting = b.states.resting().unwrap().clone();
    assert_eq!(resting.name, "radio detached");
    let level = |net: &str| resting.level(b.net(net));
    assert_eq!(level("+5V_IN"), Some(Level::Off));
    assert_eq!(level("+3V3"), Some(Level::Off));
    assert_eq!(level("+1V8"), Some(Level::On));
    assert_eq!(b.sources(), ["BT1"], "an open connector brings nothing");
    assert_eq!(b.why("+3V3", "+1V8"), None);
    b.give("indoors", &[], &[]);
    assert_eq!(b.why("+3V3", "+1V8").as_deref(), Some("radio is detached"));
    assert_eq!(b.state_names(), BTreeSet::from(["indoors"]));
    assert!(!b.states.needs(b.net("+1V8"), b.net("+3V3")));
}

#[test]
fn a_connector_that_is_not_open_still_brings_power() {
    let b = without_radio(false).each();
    assert_eq!(b.sources(), ["BT1", "J5"]);
    assert_eq!(b.level(ALL_ON, "+3V3"), Some(Level::On));
    assert_eq!(b.level("J5 absent", "+3V3"), Some(Level::Off));
}

#[test]
fn a_board_that_took_power_leaves_the_rails_on() {
    let mut board = board(&[
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+VBAT", "+VBAT", "+3V3"),
        mcu!("U2", "+3V3", "/A"),
        (
            "J5",
            "Connector_Generic:Conn_01x02",
            "SENSOR",
            "Generic connector",
            &[("1", P, "+3V3"), ("2", P, "GND")],
        ),
    ]);
    let j5 = board.part_by_designator("J5").unwrap();
    board.open.insert(j5, "sensor".to_owned());
    let mut b = Bench::new(board);
    b.give("alone", &[], &[]);
    assert_eq!(b.level("alone", "+3V3"), Some(Level::On));
    assert_eq!(b.why("+3V3", "+VBAT"), None);
}

#[test]
fn a_regulator_without_its_bias_supply_is_off() {
    let b = Bench::of(&[
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        (
            "U1",
            "Regulator_Linear:LDO_BIAS_Test",
            "LDO",
            "Linear regulator",
            &[
                ("IN", "power_in", "+VBAT"),
                ("BIAS", "power_in", "+5V_USB"),
                ("GND", "power_in", "GND"),
                ("OUT", "power_out", "+1V0"),
            ],
        ),
    ])
    .each();
    assert_eq!(b.level(ALL_ON, "+1V0"), Some(Level::On));
    assert_eq!(b.level("J1 absent", "+VBAT"), Some(Level::On));
    assert_eq!(b.why("+1V0", "+VBAT").as_deref(), Some("J1 is absent"));
    assert!(b.states.needs(b.net("+1V0"), b.net("+5V_USB")));
}

/// A regulator on the battery that an MCU on the USB supply switches, with a resistor from the enable to `pull`
fn switched_from_usb(pull: Option<&str>) -> Bench {
    let mut parts: Vec<Row> = vec![
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+5V_USB", "+5V_USB", "+3V3"),
        mcu!("U2", "+3V3", "/RUN"),
        ldo!("U3", "+VBAT", "/RUN", "+1V8"),
    ];
    let pins;
    if let Some(net) = pull {
        pins = [("~", P, "/RUN"), ("~", P, net)];
        parts.push(("R1", "Device:R", "100k", "", &pins));
    }
    Bench::of(&parts)
}

#[test]
fn the_pull_decides_when_the_switching_mcu_has_no_supply() {
    let cases = [
        (None, Level::Unknown),
        (Some("GND"), Level::Off),
        (Some("+VBAT"), Level::On),
        (Some("+3V3"), Level::Off),
    ];
    for (pull, expected) in cases {
        let b = switched_from_usb(pull).each();
        assert_eq!(b.level(ALL_ON, "+1V8"), Some(Level::On), "{pull:?}");
        assert_eq!(b.level("J1 absent", "+3V3"), Some(Level::Off), "{pull:?}");
        assert_eq!(b.level("J1 absent", "+1V8"), Some(expected), "{pull:?}");
        assert_eq!(b.level("+1V8 off", "+1V8"), Some(Level::Off), "{pull:?}");
    }
}

#[test]
fn an_mcu_that_holds_its_own_supply_can_let_it_go() {
    let b = Bench::of(&[
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+VBAT", "/KEEP", "+3V3"),
        mcu!("U2", "+3V3", "/KEEP"),
        two!("R1", "Device:R", "100k", "/KEEP", "GND"),
    ])
    .each();
    assert_eq!(b.level(ALL_ON, "+3V3"), Some(Level::On));
    assert_eq!(b.level("+3V3 off", "+3V3"), Some(Level::Off));
    let why = b.why("+3V3", "+VBAT");
    assert_eq!(why.as_deref(), Some("U2.3 (PA0) switches off U1.3 (EN)"));
}
