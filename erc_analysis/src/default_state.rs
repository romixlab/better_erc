//! The default state of ports (NET-9): what a pin of a controller, an FPGA or an I/O expander does from power-up until
//! firmware sets it up, and which supplies that leaves on.
//!
//! The state of a port comes from the part property [`DEFAULT_STATE`], else from the part data (`reset`, or a `pull`
//! that the datasheet has on after reset). Without either a port is taken as high-Z, as an assumption: hardly any part
//! drives its ports before firmware runs.
//!
//! [`DefaultPower`] works out the supplies with every port in that state. A port that is high-Z leaves its line to the
//! pulls on it. Where something other than a port drives a line, or a pull inside a part works against one on the
//! board, the supply behind it is not known to be on or off.

use crate::class::PartClasses;
use crate::pins::{Drive, PinUse, Pins};
use crate::power_states::{Cause, Control, Feed, Graph, Level, PowerState, PowerStates};
use crate::power_tree::PowerTree;
use erc_model::part_data::{PullSide, ResetState};
use erc_model::{Fact, NetId, PinId, Provenance, View};
use std::collections::{BTreeMap, BTreeSet};

/// The part property that states what all ports of a part do from power-up until firmware sets them up
pub const DEFAULT_STATE: &str = "default_gpio_state";

/// How often the supplies are worked out again when a pull hangs on a rail that a port switches
const ROUNDS_MAX: usize = 8;

/// A state as the part database writes it
pub fn state_named(text: &str) -> Option<ResetState> {
    Some(match text.trim().to_lowercase().as_str() {
        "high_z" => ResetState::HighZ,
        "low" => ResetState::Low,
        "high" => ResetState::High,
        "pull_up" => ResetState::PullUp,
        "pull_down" => ResetState::PullDown,
        "analog" => ResetState::Analog,
        _ => return None,
    })
}

/// The level a port gives a line that nothing else sets, `true` for high
pub fn level(state: ResetState) -> Option<bool> {
    match state {
        ResetState::High | ResetState::PullUp => Some(true),
        ResetState::Low | ResetState::PullDown => Some(false),
        ResetState::HighZ | ResetState::Analog => None,
    }
}

/// The ports of a board and what is known of them
#[derive(Clone, Copy)]
pub struct Ports<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub pins: &'a Pins,
}

impl Ports<'_> {
    /// Whether firmware or a bitstream decides what a pin does: a port of a controller, an FPGA or an I/O expander
    pub fn is_port(self, pin: PinId) -> bool {
        let drive = self.pins.drive(pin);
        if matches!(drive, None | Some(Drive::Input)) {
            return false;
        }
        let is_switched = matches!(drive, Some(Drive::Bidirectional | Drive::Tristate));
        let part = self.view.board.pin(pin).part;
        self.pins.what(pin) == Some(PinUse::Gpio)
            || is_switched && self.classes.get(part).is_programmable()
    }

    /// What the part property or the part data says a pin does until firmware sets it up
    pub fn stated(self, pin: PinId) -> Option<Fact<ResetState>> {
        let part = self.view.board.pin(pin).part;
        if let Some(text) = self.view.field_fact(part, DEFAULT_STATE)
            && let Some(state) = state_named(&text.value)
        {
            return Some(text.clone().map(|_| state));
        }
        self.pins.get(pin)?.reset.clone()
    }

    /// What a port does until firmware sets it up, high-Z as an assumption where nothing says so; `None` for a pin that
    /// is no port
    pub fn default_state(self, pin: PinId) -> Option<Fact<ResetState>> {
        if !self.is_port(pin) {
            return None;
        }
        let pulled = || {
            let pull = self.pins.get(pin)?.pull.clone()?;
            Some(pull.map(|pull| match pull.side {
                PullSide::Up => ResetState::PullUp,
                PullSide::Down => ResetState::PullDown,
            }))
        };
        let assumed = || {
            let rule = "a port is high-Z until firmware sets it up".to_owned();
            Fact::new(ResetState::HighZ, Provenance::Assumed { rule })
        };
        Some(self.stated(pin).or_else(pulled).unwrap_or_else(assumed))
    }
}

/// Whether a feed passes power while no firmware runs
#[derive(Clone, Debug, PartialEq)]
pub struct Settled {
    pub is_on: bool,
    /// The ports whose default state decides it, with that state; empty for a feed that no port switches
    pub ports: Vec<(PinId, Fact<ResetState>)>,
}

/// The supplies with every port in its default state
#[derive(Clone, Debug)]
pub struct DefaultPower {
    /// For each of [`PowerStates::feeds`] whether it passes power; `None` where that is not known
    pub feeds: Vec<Option<Settled>>,
    /// The board with what other pins than ports switch on, and with it off
    bounds: [PowerState; 2],
}

impl DefaultPower {
    /// Works out the supplies with every port in its default state and what `changed` names absent or off beside it.
    /// `None` when they do not settle, as with an enable pulled up to the rail it switches off.
    pub fn of(
        ports: Ports,
        states: &PowerStates,
        tree: &PowerTree,
        graph: Graph,
        changed: &BTreeSet<Cause>,
    ) -> Option<DefaultPower> {
        let state = |off: &BTreeSet<PinId>| {
            let off = off.iter().map(|pin| Cause::SwitchedOff(*pin));
            let causes = changed.iter().copied().chain(off).collect();
            states.state(String::new(), causes, &BTreeMap::new(), tree, graph)
        };
        let mut off = BTreeSet::new();
        for _ in 0..ROUNDS_MAX {
            let most = state(&off);
            let lines = Lines::of(ports, states, &most);
            if lines.off != off {
                off = lines.off;
                continue;
            }
            let least = state(&off.union(&lines.open).copied().collect());
            let settled = |feed: &Feed| {
                let [one, other] = [&most, &least].map(|state| settled(ports, feed, state));
                one.filter(|one| other.is_some_and(|other| other.is_on == one.is_on))
            };
            return Some(DefaultPower {
                feeds: states.feeds.iter().map(settled).collect(),
                bounds: [most, least],
            });
        }
        None
    }

    /// Whether a net surely has power, whatever the pins that are no ports do
    pub fn is_on(&self, net: NetId) -> bool {
        self.bounds.iter().all(|state| state.is_on(net))
    }
}

/// The pins that switch supplies, by what their lines do in the default state
struct Lines {
    /// Those whose line is not at the level it has with everything on
    off: BTreeSet<PinId>,
    /// Those whose line is at a level nobody knows
    open: BTreeSet<PinId>,
}

impl Lines {
    fn of(ports: Ports, states: &PowerStates, state: &PowerState) -> Lines {
        // With everything on a driver is at the level that switches on the first feed it drives
        let mut usual: BTreeMap<PinId, bool> = BTreeMap::new();
        let mut now: BTreeMap<PinId, bool> = BTreeMap::new();
        for feed in &states.feeds {
            feed.each_control(&mut |_, control| {
                if let Control::Driven { driver, high, .. } = &control.value {
                    usual.entry(*driver).or_insert(*high);
                }
            });
            if let Control::Driven { driver, high, .. } = &feed.control.value
                && let Some(settled) = settled(ports, feed, state)
            {
                now.entry(*driver).or_insert(settled.is_on == *high);
            }
        }
        let is_off = |(pin, usual): (&PinId, &bool)| {
            let is_changed = now.get(pin).is_some_and(|now| now != usual);
            is_changed.then_some(*pin)
        };
        Lines {
            off: usual.iter().filter_map(is_off).collect(),
            open: usual
                .keys()
                .copied()
                .filter(|p| !now.contains_key(p))
                .collect(),
        }
    }
}

/// Whether a feed passes power with the ports on its line in their default state and the rails as in `state`
fn settled(ports: Ports, feed: &Feed, state: &PowerState) -> Option<Settled> {
    // No single line decides such a feed
    if feed.terms.is_some() {
        return None;
    }
    let Control::Driven {
        driver,
        high,
        others,
        idle,
    } = &feed.control.value
    else {
        let is_on = passes(&feed.control.value, state)?;
        let ports = Vec::new();
        return Some(Settled { is_on, ports });
    };
    let pins = std::iter::once(driver).chain(others);
    let on_line: Vec<(PinId, Fact<ResetState>)> = pins
        .map(|pin| Some((*pin, ports.default_state(*pin)?)))
        .collect::<Option<_>>()?;
    // Whether the pulls switch it on says the level they give the line
    let pulls = idle.as_deref().and_then(|idle| passes(idle, state));
    let pulls = pulls.map(|is_on| BTreeSet::from([is_on == *high]));
    let states = on_line.iter().map(|(_, state)| state.value);
    Some(Settled {
        is_on: line_level(states, pulls)? == *high,
        ports: on_line,
    })
}

/// The level of a line, `true` for high, with the ports on it in these states and the levels that its pulls ask for;
/// `pulls` is `None` when what else is on the line is not known. A port that drives wins over every pull. `None` for a
/// line that nothing sets, or that is asked for both levels.
pub fn line_level(
    ports: impl IntoIterator<Item = ResetState>,
    pulls: Option<BTreeSet<bool>>,
) -> Option<bool> {
    let is_driving = |state: &ResetState| matches!(state, ResetState::High | ResetState::Low);
    let (driving, rest): (Vec<_>, Vec<_>) = ports.into_iter().partition(is_driving);
    let mut levels: BTreeSet<bool> = driving.into_iter().filter_map(level).collect();
    if levels.is_empty() {
        levels = pulls?;
        levels.extend(rest.into_iter().filter_map(level));
    }
    let mut levels = levels.into_iter();
    let one = levels.next()?;
    levels.next().is_none().then_some(one)
}

/// Whether a control that no pin drives lets power pass; `None` when that is not known
fn passes(control: &Control, state: &PowerState) -> Option<bool> {
    match control {
        Control::Always => Some(true),
        Control::Never => Some(false),
        Control::Rails { rails, inverted } => {
            let levels = rails
                .iter()
                .map(|net| state.level(*net).unwrap_or(Level::Off));
            match levels.min()? {
                Level::On => Some(!inverted),
                Level::Off => Some(*inverted),
                Level::Unknown => None,
            }
        }
        Control::Driven { .. } | Control::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power_states::tests::{Bench, Row};
    use erc_model::part_data::McuPins;

    const R: &str = "Device:R";

    /// The supplies of a board with a connector for +5V, a regulator for +3V3, an MCU on it and the parts of `more`; each
    /// feed as `part to net on`, with the number of ports that decide it
    fn found(more: &[Row]) -> Vec<String> {
        let mut rows: Vec<Row> = vec![
            (
                "J1",
                "Connector:USB_C_Receptacle_PowerOnly_6P",
                "USB",
                "USB Type-C receptacle",
                &[("VBUS", "passive", "+5V"), ("GND", "passive", "GND")],
            ),
            (
                "U1",
                "Regulator_Linear:LDO_Test",
                "LDO",
                "Linear regulator",
                &[
                    ("IN", "power_in", "+5V"),
                    ("GND", "power_in", "GND"),
                    ("OUT", "power_out", "+3V3"),
                ],
            ),
            (
                "U2",
                "MCU_Test:Chip",
                "MCU",
                "Microcontroller",
                &[
                    ("VDD", "power_in", "+3V3"),
                    ("VSS", "power_in", "GND"),
                    ("PA0", "bidirectional", "EN"),
                ],
            ),
        ];
        rows.extend_from_slice(more);
        let bench = Bench::with_parts(&rows, &[]);
        let view = bench.board.view(None);
        let classes = PartClasses::of(&bench.board);
        let (none, mcu) = (BTreeMap::new(), McuPins::default());
        let pins = Pins::of(view, &classes, &bench.power, &none, &mcu);
        let ports = Ports {
            view,
            classes: &classes,
            pins: &pins,
        };
        let graph = Graph {
            board: &bench.board,
            power: &bench.power,
            conduction: &bench.conduction,
        };
        let changed = BTreeSet::new();
        let power = DefaultPower::of(ports, &bench.states, &bench.tree, graph, &changed).unwrap();
        let feeds = bench.states.feeds.iter().zip(&power.feeds);
        let mut out: Vec<String> = feeds
            .filter(|(feed, _)| bench.board.net(feed.to).name == "+1V8")
            .map(|(_, settled)| match settled {
                None => "unknown".to_owned(),
                Some(s) => format!("on {} by {} ports", s.is_on, s.ports.len()),
            })
            .collect();
        let is_on = power.is_on(bench.board.net_by_name("+1V8").unwrap());
        out.push(format!("has power {is_on}"));
        out
    }

    /// A regulator from +3V3 to +1V8 with its enable on EN
    const SWITCHED: Row = (
        "U3",
        "Regulator_Linear:LDO_EN_Test",
        "LDO",
        "Linear regulator",
        &[
            ("IN", "power_in", "+3V3"),
            ("GND", "power_in", "GND"),
            ("EN", "input", "EN"),
            ("OUT", "power_out", "+1V8"),
        ],
    );

    #[test]
    fn a_port_without_data_leaves_the_line_to_its_pull() {
        let up: Row = (
            "R1",
            R,
            "10k",
            "",
            &[("~", "passive", "EN"), ("~", "passive", "+3V3")],
        );
        assert_eq!(
            found(&[SWITCHED, up]),
            ["on true by 1 ports", "has power true"]
        );
        let down: Row = (
            "R1",
            R,
            "10k",
            "",
            &[("~", "passive", "EN"), ("~", "passive", "GND")],
        );
        assert_eq!(
            found(&[SWITCHED, down]),
            ["on false by 1 ports", "has power false"]
        );
    }

    #[test]
    fn a_line_without_a_pull_is_not_known() {
        assert_eq!(found(&[SWITCHED]), ["unknown", "has power false"]);
    }

    #[test]
    fn a_line_that_a_connector_drives_too_is_not_known() {
        let rows: [Row; 3] = [
            SWITCHED,
            (
                "R1",
                R,
                "10k",
                "",
                &[("~", "passive", "EN"), ("~", "passive", "+3V3")],
            ),
            (
                "J2",
                "Connector_Generic:Conn_01x02",
                "Conn",
                "Generic connector",
                &[("Pin_1", "passive", "EN"), ("Pin_2", "passive", "GND")],
            ),
        ];
        assert_eq!(found(&rows), ["unknown", "has power false"]);
    }

    #[test]
    fn a_driving_port_wins_over_pulls_and_two_pulls_are_not_known() {
        let line = |ports: &[ResetState], pulls: &[bool]| {
            line_level(ports.iter().copied(), Some(pulls.iter().copied().collect()))
        };
        assert_eq!(line(&[ResetState::Low], &[true]), Some(false));
        assert_eq!(line(&[ResetState::HighZ], &[true]), Some(true));
        assert_eq!(line(&[ResetState::PullDown], &[true]), None);
        assert_eq!(line(&[ResetState::PullDown], &[]), Some(false));
        assert_eq!(line(&[ResetState::High, ResetState::Low], &[]), None);
        assert_eq!(line(&[ResetState::HighZ], &[]), None);
        assert_eq!(line_level([ResetState::PullUp], None), None);
        assert_eq!(line_level([ResetState::High], None), Some(true));
    }

    #[test]
    fn states_go_by_their_names() {
        assert_eq!(state_named(" Pull_Up "), Some(ResetState::PullUp));
        assert_eq!(state_named("floating"), None);
        assert_eq!(level(ResetState::PullDown), Some(false));
        assert_eq!(level(ResetState::Analog), None);
    }
}
