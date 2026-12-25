//! Switches that a part's circuit describes: which end feeds which, and what conducts in which state.

use super::*;
use crate::conduction::inner::Kind;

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
        let graph = Graph {
            board: &self.board,
            power: &self.power,
            conduction: &self.conduction,
        };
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
