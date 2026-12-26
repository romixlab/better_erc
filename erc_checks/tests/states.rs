//! The states of a product (NET-29) through the engine: linked boards taken off, switches that hide one another, and
//! what a run for one state keeps. The boards are netlists written here.

use erc_analysis::PartClass;
use erc_analysis::power_states::OffWhile;
use erc_checks::project_file::ProjectFile;
use erc_checks::{
    Check, CheckMeta, Config, Ctx, Finding, Report, RunError, RunOptions, registered, run_with,
};
use erc_model::{Board, BoardId, BoardLink, Design, LinkMap, NetId, PartId, Provenance};
use std::collections::BTreeMap;

const PASSIVE: &str = "passive";
const POWER_IN: &str = "power_in";

/// A part: designator, library id, value, description, and its pins with name, type and net
struct Row {
    designator: &'static str,
    lib_id: &'static str,
    value: &'static str,
    description: &'static str,
    pins: Vec<(&'static str, &'static str, &'static str)>,
}

fn part(
    designator: &'static str,
    (lib_id, value, description): (&'static str, &'static str, &'static str),
    pins: &[(&'static str, &'static str, &'static str)],
) -> Row {
    Row {
        designator,
        lib_id,
        value,
        description,
        pins: pins.to_vec(),
    }
}

/// A connector that power comes in through
fn usb(designator: &'static str, net: &'static str) -> Row {
    let kind = (
        "Connector:USB_C_Receptacle_PowerOnly_6P",
        "USB",
        "USB Type-C receptacle",
    );
    let pins = [("VBUS", PASSIVE, net), ("GND", PASSIVE, "GND")];
    part(designator, kind, &pins)
}

fn battery(designator: &'static str, net: &'static str) -> Row {
    let pins = [("+", PASSIVE, net), ("-", PASSIVE, "GND")];
    part(
        designator,
        ("Device:Battery_Cell", "Li", "Battery cell"),
        &pins,
    )
}

/// A header between two boards
fn header(designator: &'static str, nets: [&'static str; 3]) -> Row {
    let kind = (
        "Connector_Generic:Conn_01x03",
        "Conn_01x03",
        "Generic connector, single row, 01x03",
    );
    let pins = ["Pin_1", "Pin_2", "Pin_3"];
    let pins: Vec<_> = pins
        .into_iter()
        .zip(nets)
        .map(|(pin, net)| (pin, PASSIVE, net))
        .collect();
    part(designator, kind, &pins)
}

/// Screw terminals for a cable from outside
fn terminals(designator: &'static str, nets: [&'static str; 2]) -> Row {
    let kind = (
        "Connector:Screw_Terminal_01x02",
        "Screw_Terminal_01x02",
        "Generic screw terminal, single row, 01x02",
    );
    let pins = [("Pin_1", PASSIVE, nets[0]), ("Pin_2", PASSIVE, nets[1])];
    part(designator, kind, &pins)
}

/// A regulator: input, enable and output net
fn ldo(designator: &'static str, [from, enable, to]: [&'static str; 3]) -> Row {
    let kind = ("Regulator_Linear:LDO_EN_Test", "LDO", "Linear regulator");
    let pins = [
        ("IN", POWER_IN, from),
        ("GND", POWER_IN, "GND"),
        ("EN", "input", enable),
        ("OUT", "power_out", to),
    ];
    part(designator, kind, &pins)
}

fn mcu(designator: &'static str, [supply, pa0, pa1]: [&'static str; 3]) -> Row {
    let kind = ("MCU_Test:Chip", "MCU", "Microcontroller");
    let pins = [
        ("VDD", POWER_IN, supply),
        ("VSS", POWER_IN, "GND"),
        ("PA0", "bidirectional", pa0),
        ("PA1", "bidirectional", pa1),
    ];
    part(designator, kind, &pins)
}

fn sensor(designator: &'static str, supply: &'static str) -> Row {
    let pins = [("VDD", POWER_IN, supply), ("GND", POWER_IN, "GND")];
    part(designator, ("Sensor:Test", "SENSOR", "Sensor"), &pins)
}

fn resistor(designator: &'static str, nets: [&'static str; 2]) -> Row {
    let pins = [("1", PASSIVE, nets[0]), ("2", PASSIVE, nets[1])];
    part(designator, ("Device:R", "10k", "Resistor"), &pins)
}

/// An N-channel MOSFET: gate, source and drain net
fn nmos(designator: &'static str, [gate, source, drain]: [&'static str; 3]) -> Row {
    let kind = (
        "Device:Q_NMOS_GSD",
        "NMOS",
        "N-MOSFET transistor, gate/source/drain",
    );
    let pins = [
        ("G", "input", gate),
        ("S", PASSIVE, source),
        ("D", PASSIVE, drain),
    ];
    part(designator, kind, &pins)
}

/// A P-channel MOSFET: gate, source and drain net
fn pmos(designator: &'static str, [gate, source, drain]: [&'static str; 3]) -> Row {
    let kind = (
        "Device:Q_PMOS_GSD",
        "PMOS",
        "P-MOSFET transistor, gate/source/drain",
    );
    let pins = [
        ("G", "input", gate),
        ("S", PASSIVE, source),
        ("D", PASSIVE, drain),
    ];
    part(designator, kind, &pins)
}

fn board(name: &str, rows: &[Row]) -> Board {
    let (mut comps, mut libs) = (String::new(), BTreeMap::new());
    let mut nets: BTreeMap<&str, String> = BTreeMap::new();
    for row in rows {
        let (lib, symbol) = row.lib_id.split_once(':').unwrap();
        let (designator, value, about) = (row.designator, row.value, row.description);
        comps += &format!(
            r#"(comp (ref "{designator}") (value "{value}")
              (libsource (lib "{lib}") (part "{symbol}") (description "{about}"))
              (sheetpath (names "/") (tstamps "/")) (tstamps "{designator}"))"#
        );
        let mut pins = String::new();
        for (i, (pin, kind, net)) in row.pins.iter().enumerate() {
            let number = i + 1;
            pins += &format!(r#"(pin (num "{number}") (name "{pin}") (type "{kind}"))"#);
            *nets.entry(net).or_default() +=
                &format!(r#"(node (ref "{designator}") (pin "{number}") (pintype "{kind}"))"#);
        }
        let symbol = format!(
            r#"(libpart (lib "{lib}") (part "{symbol}") (description "{about}") (pins {pins}))"#
        );
        libs.insert(row.lib_id, symbol);
    }
    let nets: String = nets
        .iter()
        .enumerate()
        .map(|(i, (name, nodes))| format!(r#"(net (code "{}") (name "{name}") {nodes})"#, i + 1))
        .collect();
    let libs: String = libs.into_values().collect();
    let text = format!(
        r#"(export (version "E") (design (source "{name}.kicad_sch") (tool "Eeschema 8.0.9"))
        (components {comps}) (libparts {libs}) (nets {nets}))"#
    );
    let mut board = erc_kicad::netlist::read(&text, "t.net").unwrap().0;
    board.name = name.to_owned();
    board
}

fn alone(rows: &[Row]) -> Design {
    Design {
        boards: vec![board("host", rows)],
        links: Vec::new(),
    }
}

/// The host with `display` on its header J9, pin by pin
fn with_display(host: &[Row], display: &[Row]) -> Design {
    let boards = vec![board("host", host), board("display", display)];
    let end = |id: usize| {
        let part = boards[id].part_by_designator("J9").unwrap();
        (BoardId::from_index(id), part)
    };
    let link = BoardLink {
        a: end(0),
        b: end(1),
        map: LinkMap::ByNumber,
        source: Provenance::ProjectFile {
            file: "t.berc.toml".to_owned(),
            key: "parts.J9".to_owned(),
        },
    };
    Design {
        links: vec![link],
        boards,
    }
}

fn check(id: &str) -> &'static dyn Check {
    let mut all = registered().into_iter();
    all.find(|c| c.meta().id == id).unwrap()
}

fn run_for(id: &str, design: &Design, states: &str, state: &[&str]) -> Result<Report, RunError> {
    let opts = RunOptions {
        config: ProjectFile::parse("t.berc.toml", states).unwrap().config,
        state: state.iter().map(|s| (*s).to_owned()).collect(),
        ..RunOptions::default()
    };
    run_with(&[check(id)], design, &opts)
}

fn found(id: &str, design: &Design, states: &str) -> Vec<Finding> {
    run_for(id, design, states, &[]).unwrap().findings
}

/// The one finding of `SEQ-10`
fn hint(design: &Design, states: &str) -> String {
    let [one] = found("SEQ-10", design, states).try_into().unwrap();
    one.message
}

const BARE: &str = "[states.bare]\ndetached = [\"display\"]\n";

#[test]
fn a_pull_that_leaves_with_its_board_is_missed() {
    let host = [
        usb("J1", "+5V"),
        mcu("U1", ["+3V3", "GATE", "PA1"]),
        ldo("U2", ["+5V", "+5V", "+3V3"]),
        nmos("Q1", ["GATE", "GND", "LOAD"]),
        header("J9", ["+3V3", "GATE", "GND"]),
    ];
    let display = [
        header("J9", ["+3V3", "GATE", "GND"]),
        resistor("R1", ["GATE", "GND"]),
        sensor("U1", "+3V3"),
    ];
    let design = with_display(&host, &display);
    assert!(found("IO-11", &design, "").is_empty());
    let [gate] = found("IO-11", &design, BARE).try_into().unwrap();
    assert_eq!(gate.states, ["bare"]);
    assert!(gate.message.contains("Q1"), "{}", gate.message);
}

#[test]
fn a_net_that_ends_at_a_detached_board_is_no_drawing_fault() {
    let nets = ["+3V3", "GATE", "GND"];
    let host = [usb("J1", "+3V3"), header("J9", nets)];
    let display = [
        header("J9", nets),
        mcu("U1", ["+3V3", "GATE", "PA1"]),
        resistor("R1", ["GATE", "GND"]),
    ];
    let design = with_display(&host, &display);
    let on_gate = |f: &Finding| f.subjects.iter().any(|s| s.name.contains("GATE"));
    assert!(!found("WIRE-1", &design, BARE).iter().any(on_gate));
    // The host alone has it: there is no board that the net goes on to
    assert!(found("WIRE-1", &alone(&host), "").iter().any(on_gate));
}

#[test]
fn a_debug_port_that_ends_at_a_detached_board_is_brought_out() {
    let nets = ["SWDIO", "SWCLK", "GND"];
    let kind = ("MCU_Test:Debug", "MCU", "Microcontroller");
    let pins = [
        ("VDD", POWER_IN, "+3V3"),
        ("VSS", POWER_IN, "GND"),
        ("SWDIO", "bidirectional", "SWDIO"),
        ("SWCLK", "input", "SWCLK"),
    ];
    let host = [
        usb("J1", "+3V3"),
        header("J9", nets),
        part("U1", kind, &pins),
    ];
    let design = with_display(&host, &[header("J9", nets), header("J2", nets)]);
    assert!(found("DBG-1", &design, BARE).is_empty());
    // A port that reaches no connector is still found
    assert_eq!(
        found(
            "DBG-1",
            &alone(&[usb("J1", "+3V3"), part("U1", kind, &pins)]),
            ""
        )
        .len(),
        1
    );
}

#[test]
fn a_debug_pull_that_leaves_with_its_board_is_missed() {
    // The part data of this controller says that its SWD pins, 57 and 63, float at reset
    let kind = ("Fixture:SAME70N", "ATSAME70N21B-AN", "Microcontroller");
    let mut pins = [("VSS", PASSIVE, "GND"); 100];
    pins[56] = ("PB6/SWDIO/TMS", "bidirectional", "SWDIO");
    pins[62] = ("PB7/SWCLK/TCK", "bidirectional", "SWCLK");
    let nets = ["SWDIO", "SWCLK", "+3V3"];
    let host = [
        usb("J1", "+3V3"),
        header("J9", nets),
        part("U1", kind, &pins),
    ];
    let pulls = [
        header("J9", nets),
        resistor("R1", ["SWDIO", "+3V3"]),
        resistor("R2", ["SWCLK", "+3V3"]),
    ];
    let design = with_display(&host, &pulls);
    assert!(found("DBG-22", &design, "").is_empty());
    let [floating] = found("DBG-22", &design, BARE).try_into().unwrap();
    assert_eq!(floating.states, ["bare"]);
}

#[test]
fn a_termination_that_leaves_with_its_board_is_missed() {
    let kind = ("Interface_CAN_LIN:TCAN1042", "TCAN1042", "CAN transceiver");
    let pins = [
        ("VCC", POWER_IN, "+3V3"),
        ("GND", POWER_IN, "GND"),
        ("CANH", "bidirectional", "CANH"),
        ("CANL", "bidirectional", "CANL"),
    ];
    let lines = ["CANH", "CANL", "GND"];
    let host = [
        usb("J1", "+3V3"),
        header("J9", lines),
        part("U1", kind, &pins),
        terminals("J2", ["CANH", "CANL"]),
    ];
    let mut end = resistor("R1", ["CANH", "CANL"]);
    end.value = "120";
    let design = with_display(&host, &[header("J9", lines), end]);
    let at_an_end = "[connectors.J2]\nbus_end = true\n";
    assert!(found("SER-13", &design, at_an_end).is_empty());
    let states = format!("{at_an_end}{BARE}");
    let [open] = found("SER-13", &design, &states).try_into().unwrap();
    assert_eq!(open.states, ["bare"]);
}

#[test]
fn a_protection_that_leaves_with_its_board_is_missed() {
    let nets = ["+3V3", "LINE", "GND"];
    let host = [
        usb("J1", "+3V3"),
        header("J9", nets),
        mcu("U1", ["+3V3", "LINE", "PA1"]),
        terminals("J2", ["LINE", "GND"]),
    ];
    let clamp = ("Device:D_TVS", "SMAJ5.0A", "Bidirectional TVS diode");
    let pins = [("A1", PASSIVE, "LINE"), ("A2", PASSIVE, "GND")];
    let display = [header("J9", nets), part("D1", clamp, &pins)];
    let design = with_display(&host, &display);
    assert!(found("CONN-1", &design, "").is_empty());
    let [bare] = found("CONN-1", &design, BARE).try_into().unwrap();
    assert_eq!(bare.states, ["bare"]);
}

#[test]
fn an_input_that_a_detached_board_drives_floats() {
    let nets = ["+3V3", "SIGNAL", "GND"];
    let buffer = |designator, input, output| {
        let kind = ("74xGxx:74LVC1G17", "74LVC1G17", "Single Schmitt buffer");
        let pins = [
            ("VCC", POWER_IN, "+3V3"),
            ("GND", POWER_IN, "GND"),
            ("A", "input", input),
            ("Y", "output", output),
        ];
        part(designator, kind, &pins)
    };
    let host = [
        usb("J1", "+3V3"),
        header("J9", nets),
        buffer("U1", "SIGNAL", "OUT"),
    ];
    let display = [
        header("J9", nets),
        buffer("U1", "IN", "SIGNAL"),
        resistor("R1", ["IN", "GND"]),
    ];
    let design = with_display(&host, &display);
    let floats = |states| {
        let all = found("IO-1", &design, states)
            .into_iter()
            .chain(found("IO-10", &design, states));
        all.filter(|f| f.fingerprint.contains("SIGNAL"))
            .collect::<Vec<_>>()
    };
    assert!(floats("").is_empty());
    let [open] = floats(BARE).try_into().unwrap();
    assert_eq!(open.states, ["bare"]);
}

/// One finding on all resistors, as checks do that name every part of one cause
struct AllResistors;

impl Check for AllResistors {
    fn meta(&self) -> &'static CheckMeta {
        check("IO-11").meta()
    }

    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let parts = (0..cx.board().parts.len()).map(PartId::from_index);
        let resistors = parts.filter(|p| cx.classes().get(*p) == PartClass::Resistor);
        let f = cx.finding(self.meta()).message("resistors");
        vec![resistors.fold(f, |f, p| f.part(p)).build()]
    }
}

#[test]
fn a_cause_with_fewer_parts_on_the_boards_left_is_not_new() {
    let nets = ["+3V3", "GATE", "GND"];
    let host = [
        usb("J1", "+3V3"),
        header("J9", nets),
        resistor("R1", ["GATE", "GND"]),
        resistor("R2", ["GATE", "GND"]),
    ];
    let display = [header("J9", nets), resistor("R3", ["GATE", "GND"])];
    let design = with_display(&host, &display);
    let opts = RunOptions {
        config: ProjectFile::parse("t.berc.toml", BARE).unwrap().config,
        ..RunOptions::default()
    };
    let found = run_with(&[&AllResistors], &design, &opts).unwrap().findings;
    let [one] = found.try_into().unwrap();
    assert_eq!(one.subjects.len(), 3);
    assert!(one.states.is_empty(), "{:?}", one.states);
}

#[test]
fn a_board_that_is_off_has_no_findings_of_its_own() {
    let host = [
        usb("J1", "+3V3"),
        header("J9", ["+3V3", "GATE", "GND"]),
        mcu("U1", ["+3V3", "OWN", "PA1"]),
        nmos("Q1", ["OWN", "GND", "LOAD"]),
    ];
    let display = [
        header("J9", ["+3V3", "GATE", "GND"]),
        mcu("U1", ["+3V3", "LAMP", "PA1"]),
        nmos("Q1", ["LAMP", "GND", "LOAD"]),
    ];
    let design = with_display(&host, &display);
    assert_eq!(found("IO-11", &design, "").len(), 2);
    let bare = run_for("IO-11", &design, "", &["board:display"]).unwrap();
    assert_eq!(bare.findings.len(), 1, "{:?}", bare.findings);
    let on_host = |f: &Finding| f.subjects.iter().all(|s| s.subject.board() == BoardId(0));
    assert!(on_host(&bare.findings[0]));
}

/// One source, a regulator that is always on, and one the MCU switches
fn switched_sensors() -> Design {
    alone(&[
        usb("J1", "+5V"),
        ldo("U1", ["+5V", "+5V", "+3V3"]),
        ldo("U2", ["+3V3", "EN_SENS", "+2V8"]),
        mcu("U3", ["+3V3", "EN_SENS", "PA1"]),
        sensor("U4", "+2V8"),
    ])
}

#[test]
fn a_switch_behind_an_absent_source_is_not_covered() {
    let design = switched_sensors();
    let asleep = "[states.sleep]\noff = [\"+2V8\"]\n";
    assert!(found("SEQ-10", &design, asleep).is_empty());
    let shelf = "[states.shelf]\nabsent = [\"J1\"]\noff = [\"+2V8\"]\n";
    assert!(hint(&design, shelf).contains("+2V8 off"));
}

#[test]
fn a_part_without_known_control_is_not_covered_by_a_lost_input() {
    let design = alone(&[
        usb("J1", "+5V"),
        ldo("U1", ["+5V", "+5V", "+3V3"]),
        ldo("U2", ["+3V3", "EN_FREE", "+2V8"]),
        mcu("U3", ["+3V3", "PA0", "PA1"]),
        sensor("U4", "+2V8"),
    ]);
    let unplugged = "[states.unplugged]\nabsent = [\"J1\"]\n";
    assert!(hint(&design, unplugged).contains("+2V8 behind U2 off"));
    let asleep = "[states.sleep]\noff = [\"+2V8\"]\n";
    assert!(found("SEQ-10", &design, asleep).is_empty());
}

#[test]
fn two_supplies_of_one_rail_are_named_together() {
    let design = alone(&[
        usb("J1", "+5V"),
        ldo("U1", ["+5V", "+5V", "+3V3"]),
        ldo("U2", ["+3V3", "EN_A", "+2V8"]),
        ldo("U5", ["+3V3", "EN_B", "+2V8"]),
        mcu("U3", ["+3V3", "EN_A", "EN_B"]),
        sensor("U4", "+2V8"),
    ]);
    let said = hint(&design, "");
    let both = "+2V8 via U3.3 + +2V8 via U3.4 off together (takes down +2V8)";
    assert!(said.contains(both), "{said}");
    let asleep = "[states.sleep]\noff = [\"+2V8 via U3.3\", \"+2V8 via U3.4\"]\n";
    assert!(found("SEQ-10", &design, asleep).is_empty());
}

/// `+2V8` from a battery of its own, or from the regulator the MCU switches
fn sensors_with_two_supplies() -> Vec<Row> {
    vec![
        usb("J1", "+5V"),
        battery("BT1", "+2V8"),
        ldo("U1", ["+5V", "+5V", "+3V3"]),
        ldo("U2", ["+3V3", "EN_SENS", "+2V8"]),
        mcu("U3", ["+3V3", "EN_SENS", "PA1"]),
        sensor("U4", "+2V8"),
    ]
}

#[test]
fn a_source_and_a_supply_of_one_rail_are_named_together() {
    let design = alone(&sensors_with_two_supplies());
    let said = hint(&design, "");
    let both = "BT1 absent + +2V8 off together (takes down +2V8)";
    assert!(said.contains(both), "{said}");
}

#[test]
fn a_switch_that_takes_down_no_rail_is_named() {
    let design = alone(&[
        usb("J1", "+3V3"),
        mcu("U3", ["+3V3", "EN_LAMP", "PA1"]),
        pmos("Q1", ["EN_LAMP", "+3V3", "LAMP"]),
        sensor("U4", "LAMP"),
    ]);
    let said = hint(&design, "");
    assert!(said.contains("LAMP off"), "{said}");
}

#[test]
fn the_list_of_states_is_judged_with_every_board_attached() {
    // Without the display, whose regulator feeds +3V3 back, the only source is no longer the state Off
    let host = [
        usb("J1", "+5V"),
        mcu("U1", ["+3V3", "PA0", "PA1"]),
        header("J9", ["+5V", "+3V3", "GND"]),
    ];
    let display = [
        header("J9", ["+5V", "+3V3", "GND"]),
        ldo("U1", ["+5V", "+5V", "+3V3"]),
    ];
    let design = with_display(&host, &display);
    assert!(hint(&design, "").contains("display detached"));
    assert!(found("SEQ-10", &design, BARE).is_empty());
}

#[test]
fn a_switch_whose_rail_stays_on_is_a_state_with_a_note() {
    let design = alone(&sensors_with_two_supplies());
    let stays = "+2V8 stays on: another supply feeds it";
    let report = run_for("IO-11", &design, "", &["supply:+2V8"]).unwrap();
    let said = |r: &Report| r.notes.iter().any(|n| n.message.contains(stays));
    assert!(said(&report), "{:?}", report.notes);
    let wrong = run_for("IO-11", &design, "", &["supply:+9V"]);
    assert!(matches!(wrong, Err(RunError::UnknownSwitches(_))));

    // The other board has no such net, which hides nothing
    let mut two = design;
    two.boards.push(board("other", &[usb("J1", "+5V")]));
    let states = "[states.sleep]\noff = [\"+2V8\"]\n";
    let report = run_for("IO-11", &two, states, &[]).unwrap();
    assert!(said(&report), "{:?}", report.notes);
    let unknown = report
        .notes
        .iter()
        .any(|n| n.message.contains("no board has"));
    assert!(!unknown, "{:?}", report.notes);
}

#[test]
fn a_finding_on_several_lines_holds_in_the_states_of_any() {
    let why = |states: &[&str]| OffWhile {
        on: NetId(0),
        off: NetId(1),
        state: String::new(),
        states: states.iter().map(|s| (*s).to_owned()).collect(),
        causes: Vec::new(),
        switches: Vec::new(),
        opened: Vec::new(),
    };
    let design = switched_sensors();
    let config = Config::default();
    let cx = Ctx::new(&design, BoardId(0), None, &config);
    let states = |whys: &[OffWhile]| {
        let f = cx.finding(check("BKF-12").meta()).while_any_off(whys);
        f.build().states
    };
    assert_eq!(states(&[why(&["s1"]), why(&["s2"])]), ["s1", "s2"]);
    assert!(
        states(&[why(&["s1"]), why(&[])]).is_empty(),
        "with everything on too"
    );
}
