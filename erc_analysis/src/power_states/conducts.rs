//! Whether an edge of the conduction graph conducts in a power state (NET-34): yes, no, or not known with the reason.

use super::{Control, Level, PowerState, PowerStates, evaluate::Setting, pin_label};
use crate::conduction::inner::{Kind, When};
use crate::conduction::{Conduction, Edge, Element};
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
    fn switched(&self, edge: &Edge, state: &PowerState) -> Conducts {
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
            let level = |net| match state.level(net) {
                None if graph.power.is_ground(net) => Some(Level::Off),
                level => level,
            };
            match net.and_then(level) {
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

/// The least resistance to a rail or a ground that is a pull, and no way that joins the two
const PULL_OHMS_MIN: f64 = 1e3;

/// How an edge joins its ends
#[derive(Clone, Copy, PartialEq, Eq)]
enum Link {
    Sure,
    /// It has a resistance, or conducts at times only
    Unsure,
    No,
}

fn link(graph: Graph, edge: &Edge) -> Link {
    // What holds a line at a supply or protects it does not make the two one net
    let to_power = graph.power.is_power_net(edge.a) != graph.power.is_power_net(edge.b);
    match edge.element {
        Element::Short | Element::Resistor(Some(0.0)) => Link::Sure,
        Element::Resistor(Some(ohms)) if to_power && ohms >= PULL_OHMS_MIN => Link::No,
        Element::Resistor(_) | Element::Inductor | Element::Ferrite | Element::Fuse => Link::Unsure,
        // A closed jumper to ground joins as well as one between two signals
        Element::Transistor { .. } | Element::Switch | Element::PassGate => Link::Unsure,
        Element::Inner if is_contact(graph, edge) => Link::Unsure,
        Element::Diode | Element::Zener | Element::BodyDiode if !to_power => Link::Unsure,
        _ => Link::No,
    }
}

fn is_contact(graph: Graph, edge: &Edge) -> bool {
    let inner = graph.conduction.inner_of(edge);
    inner.is_some_and(|(_, inner)| inner.kind == Kind::Contact)
}

/// Whether pins are joined outside their part: on one net, or over links without a resistance. A pull to a supply joins
/// nothing. Over any other resistance, a diode or a switch it is not known.
pub(super) fn joined(graph: Graph, pins: &[PinId]) -> Conducts {
    let nets: Option<BTreeSet<NetId>> = pins.iter().map(|p| graph.board.pin(*p).net).collect();
    // A pin on no net is joined to nothing
    let Some(nets) = nets else {
        return Conducts::No;
    };
    let (Some(first), Some(pin)) = (nets.first(), pins.first()) else {
        return Conducts::No;
    };
    let own = graph.board.pin(*pin).part;
    let has_all = |weakest: Link| {
        let mut seen = BTreeSet::from([*first]);
        let mut open = vec![*first];
        while let Some(net) = open.pop() {
            if nets.is_subset(&seen) {
                break;
            }
            for edge in graph.conduction.edges_at(net) {
                let found = link(graph, edge);
                let is_way = found == Link::Sure || found == weakest;
                if edge.part != own && is_way && seen.insert(edge.far(net)) {
                    open.push(edge.far(net));
                }
            }
        }
        nets.is_subset(&seen)
    };
    if has_all(Link::Sure) {
        Conducts::Yes
    } else if has_all(Link::Unsure) {
        Conducts::NotKnown(Unsure::Joined(pins.to_vec()))
    } else {
        Conducts::No
    }
}
