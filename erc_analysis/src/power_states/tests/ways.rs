//! Which way power goes: from a source through its feeds to the nets behind them.

use super::*;

impl Bench {
    /// What brings a net its power in a state, by designator: the sources on it, then the feeds into it
    fn brought(&self, state: &PowerState, net: &str) -> (Vec<&str>, Vec<&str>) {
        let name = |part: PartId| self.board.part(part).designator.as_str();
        let origins = self.states.ways(state).origins(self.net(net));
        let sources = origins.sources.iter().map(|s| name(s.part));
        let feeds = origins.feeds.iter().map(|f| name(f.part));
        (sources.collect(), feeds.collect())
    }

    /// The parts that take power on from a net in a state
    fn taken_on(&self, state: &PowerState, net: &str) -> Vec<&str> {
        let onward = self.states.ways(state).onward(self.net(net));
        let parts = onward.iter().map(|f| f.part);
        parts
            .map(|part| self.board.part(part).designator.as_str())
            .collect()
    }
}

/// A port, a ferrite behind it and a regulator behind that
fn chain() -> Bench {
    Bench::of(&[
        usb!("J1", "+5V_USB"),
        two!("FB1", "Device:FerriteBead", "600R", "+5V_USB", "+5V"),
        ldo!("U1", "+5V", "+5V", "+3V3"),
        mcu!("U2", "+3V3", "/LED"),
    ])
}

#[test]
fn power_goes_from_the_port_through_the_parts_behind_it() {
    let b = chain();
    let on = b.state(ALL_ON);
    assert_eq!(b.brought(on, "+5V_USB"), (vec!["J1"], vec![]));
    assert_eq!(b.brought(on, "+5V"), (vec![], vec!["FB1"]));
    assert_eq!(b.brought(on, "+3V3"), (vec![], vec!["U1"]));
    assert_eq!(b.taken_on(on, "+5V_USB"), ["FB1"]);
    assert_eq!(b.taken_on(on, "+5V"), ["U1"], "not back through the bead");
    assert!(b.taken_on(on, "+3V3").is_empty());
}

#[test]
fn nothing_brings_power_to_a_net_that_is_off() {
    let b = chain();
    let off = b.state(OFF);
    for net in ["+5V_USB", "+5V", "+3V3"] {
        assert_eq!(b.brought(off, net), (vec![], vec![]), "{net}");
        assert!(b.taken_on(off, net).is_empty(), "{net}");
    }
}

#[test]
fn a_rail_behind_two_diodes_has_the_sources_that_are_there() {
    let b = Bench::of(&[
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        diode!("D1", "+5V_USB", "+VSYS"),
        diode!("D2", "+VBAT", "+VSYS"),
        ldo!("U1", "+VSYS", "+VSYS", "+3V3"),
    ])
    .each();
    let both = BTreeSet::from(["D1", "D2"]);
    let feeds = |state: &str| -> BTreeSet<&str> {
        let (sources, feeds) = b.brought(b.state(state), "+VSYS");
        assert!(sources.is_empty());
        feeds.into_iter().collect()
    };
    assert_eq!(feeds(ALL_ON), both);
    assert_eq!(feeds("J1 absent"), BTreeSet::from(["D2"]));
    assert_eq!(feeds("BT1 absent"), BTreeSet::from(["D1"]));
}

#[test]
fn a_regulator_that_is_switched_off_brings_nothing() {
    let b = Bench::of(&[
        usb!("J1", "+5V_USB"),
        ldo!("U1", "+5V_USB", "+5V_USB", "+3V3"),
        mcu!("U2", "+3V3", "/EN"),
        ldo!("U3", "+5V_USB", "/EN", "+1V8"),
    ])
    .each();
    assert_eq!(b.brought(b.state(ALL_ON), "+1V8"), (vec![], vec!["U3"]));
    let off = b.state("+1V8 off");
    assert_eq!(b.brought(off, "+1V8"), (vec![], vec![]));
    assert_eq!(b.taken_on(off, "+5V_USB"), ["U1"]);
}
