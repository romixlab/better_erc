//! Whether an edge of the conduction graph conducts in a power state (NET-34): yes, no, or not known with the reason.

use super::{Control, Level, PowerState, PowerStates, evaluate::Setting, pin_label};
use crate::conduction::inner::When;
use crate::conduction::{Conduction, Element, Limits, Mode};
use crate::power::Power;
use erc_model::{Board, NetId, PinId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Whether an edge conducts
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Conducts {
    /// A diode in its own direction
    Yes,
    No,
    NotKnown(Unsure),
}

/// Why it is not known whether an edge conducts
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unsure {
    /// What the circuit or the schematic does not say
    Rule(String),
    /// This pin drives the line that decides, and no state says at which level
    Driver(PinId),
    /// Whether this pin has its supply
    Supply(PinId),
    /// Whether these pins are joined: a part with a resistance is between them
    Joined(Vec<PinId>),
}

impl Unsure {
    /// The reason as a phrase that follows "not known:"
    pub fn text(&self, board: &Board) -> String {
        match self {
            Unsure::Rule(rule) => rule.clone(),
            Unsure::Driver(pin) => format!(
                "{} drives it, and no power state says at which level",
                pin_label(board, *pin)
            ),
            Unsure::Supply(pin) => {
                format!("whether {} has its supply", pin_label(board, *pin))
            }
            Unsure::Joined(pins) => {
                let names: Vec<String> = pins.iter().map(|p| pin_label(board, *p)).collect();
                format!("whether {} count as joined", names.join(" and "))
            }
        }
    }
}

impl Conducts {
    fn all(terms: impl Iterator<Item = Conducts>) -> Conducts {
        let mut out = Conducts::Yes;
        for term in terms {
            match term {
                Conducts::No => return Conducts::No,
                Conducts::NotKnown(_) if out == Conducts::Yes => out = term,
                _ => {}
            }
        }
        out
    }

    fn any(terms: impl Iterator<Item = Conducts>) -> Conducts {
        let mut out = Conducts::No;
        for term in terms {
            match term {
                Conducts::Yes => return Conducts::Yes,
                Conducts::NotKnown(_) if out == Conducts::No => out = term,
                _ => {}
            }
        }
        out
    }
}

/// What a query about edges reads beside the states
#[derive(Clone, Copy, Debug)]
pub struct Graph<'a> {
    pub board: &'a Board,
    pub power: &'a Power,
    pub conduction: &'a Conduction,
}

impl PowerStates {
    /// Whether an edge ([`Conduction::edges`]) conducts at DC in `state`. The voltages at its ends do not count: a
    /// diode that conducts one way only, and a switch that opens above a voltage, are yes.
    pub fn conducts(&self, graph: Graph, edge: usize, state: &PowerState) -> Conducts {
        let Some(own) = graph.conduction.edges.get(edge) else {
            return not_known("there is no such edge");
        };
        if let Some(inner) = graph.conduction.inner.edges.get(&edge) {
            return self.holds(graph, &inner.when, state);
        }
        match own.element {
            Element::Resistor(_)
            | Element::Inductor
            | Element::Ferrite
            | Element::Short
            | Element::Fuse
            | Element::Diode
            | Element::Zener
            | Element::BodyDiode => Conducts::Yes,
            Element::Capacitor(_) | Element::Isolated | Element::Coupled => Conducts::No,
            Element::Clamp => not_known("it conducts only above its breakdown voltage"),
            Element::Transistor { .. } | Element::Switch => self.switched(own, state),
            Element::PassGate | Element::Buffered | Element::Inner => {
                not_known("no circuit of the part says when it conducts")
            }
        }
    }

    /// A transistor or mechanical switch that a feed knows: its control in the state
    fn switched(&self, edge: &crate::conduction::Edge, state: &PowerState) -> Conducts {
        let ends = [(edge.a, edge.b), (edge.b, edge.a)];
        let mut feeds = self.feeds.iter().filter(|f| f.part == edge.part);
        // One that takes its supply along the body diode has it whatever its gate does
        let feed = feeds.find(|f| {
            ends.contains(&(f.from, f.to))
                && !(f.enable.is_some() && f.control.value == Control::Always)
        });
        match feed {
            Some(feed) => self.control(&feed.control.value, &feed.control.source, state),
            None => not_known("no supply goes through it, and what controls it is not followed"),
        }
    }

    /// Whether a condition holds in a state
    pub fn holds(&self, graph: Graph, when: &When, state: &PowerState) -> Conducts {
        let supply = |pin: &PinId, wanted: Level| {
            let net = graph.board.pin(*pin).net;
            match net.and_then(|net| state.level(net)) {
                None | Some(Level::Unknown) => Conducts::NotKnown(Unsure::Supply(*pin)),
                Some(level) if level == wanted => Conducts::Yes,
                Some(_) => Conducts::No,
            }
        };
        let line = |pin: &PinId, high: bool| match self.lines.get(&(*pin, high)) {
            Some(fact) => self.control(&fact.value, &fact.source, state),
            None => not_known("the level of the pin is not followed"),
        };
        match when {
            When::Always => Conducts::Yes,
            When::High(pin) => line(pin, true),
            When::Low(pin) => line(pin, false),
            When::Powered(pin) => supply(pin, Level::On),
            When::Unpowered(pin) => supply(pin, Level::Off),
            When::Joined(pins) => joined(graph, pins),
            When::All(terms) => Conducts::all(terms.iter().map(|t| self.holds(graph, t, state))),
            When::Any(terms) => Conducts::any(terms.iter().map(|t| self.holds(graph, t, state))),
            When::NotKnown(why) => not_known(why),
        }
    }

    fn control(
        &self,
        control: &Control,
        source: &erc_model::Provenance,
        state: &PowerState,
    ) -> Conducts {
        if let Control::Driven { driver, idle, .. } = control
            && !self.usual.contains_key(driver)
        {
            // A driver that switches no supply has no level of its own in a state, but without its supply the pulls
            // decide
            let is_dead = self.drivers_dead(control, &state.levels);
            return match idle.as_deref().filter(|_| is_dead) {
                Some(idle) => self.control(idle, source, state),
                None => Conducts::NotKnown(Unsure::Driver(*driver)),
            };
        }
        let setting = Setting::of(&state.causes, false);
        match self.decides(control, None, &state.levels, &state.levels, setting) {
            Level::On => Conducts::Yes,
            Level::Off => Conducts::No,
            Level::Unknown => Conducts::NotKnown(match source {
                erc_model::Provenance::Assumed { rule }
                | erc_model::Provenance::Derived { rule } => Unsure::Rule(rule.clone()),
                _ => Unsure::Rule("the level of the line that controls it".to_owned()),
            }),
        }
    }
}

fn not_known(rule: &str) -> Conducts {
    Conducts::NotKnown(Unsure::Rule(rule.to_owned()))
}

/// Whether pins are joined outside their part: on one net, or over links without a resistance
pub(super) fn joined(graph: Graph, pins: &[PinId]) -> Conducts {
    let nets: BTreeSet<Option<NetId>> = pins.iter().map(|p| graph.board.pin(*p).net).collect();
    let mut nets = nets.into_iter();
    let Some(Some(first)) = nets.next() else {
        return Conducts::No;
    };
    let limits = Limits {
        stop_at_power: false,
        ..Limits::default()
    };
    let reached = graph.conduction.reach(graph.power, first, Mode::Dc, limits);
    Conducts::all(nets.map(|net| {
        let path = reached.iter().find(|path| Some(path.end) == net);
        match path {
            None => Conducts::No,
            Some(path) => {
                let is_link = path.edges.iter().all(|i| {
                    matches!(
                        graph.conduction.edges[*i].element,
                        Element::Short | Element::Resistor(Some(0.0))
                    )
                });
                if is_link {
                    Conducts::Yes
                } else {
                    Conducts::NotKnown(Unsure::Joined(pins.to_vec()))
                }
            }
        }
    }))
}
