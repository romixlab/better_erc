//! The switches that the circuits of parts describe (VIEW-15), as passages of supply power, and the levels of the pins
//! that decide them. A condition that one control and the supplies of the part do not say is kept whole, as a [`Term`].

use super::evaluate::{Levels, Setting, known};
use super::network::{Passage, Way, follows_itself};
use super::{
    Bias, Conducts, Control, Feed, Graph, Level, PowerState, PowerStates, Sources, conducts,
    pin_label,
};
use crate::conduction::Edge;
use crate::conduction::inner::{InnerEdge, Kind, When};
use crate::power_tree::ConverterKind;
use erc_model::{Fact, NetId, NetKind, PartId, PinId, Provenance};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The levels of the pins that conditions of circuits name: when each is high, or low
pub(super) type Lines = BTreeMap<(PinId, bool), Fact<Control>>;

/// Why it is not known whether a supply is there
const NO_KNOWN_SOURCE: &str = "a supply that decides has no known source";

/// A condition that decides a feed, with every pin and supply in it
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Term {
    /// What sets the level of a pin, with the pin; without one, what is the same in every state
    Level {
        pin: Option<PinId>,
        control: Fact<Control>,
    },
    /// This net has its supply, or has none
    Supply {
        net: NetId,
        on: bool,
    },
    All(Vec<Term>),
    Any(Vec<Term>),
}

impl Term {
    fn constant(control: Control, rule: &str) -> Term {
        let rule = rule.to_owned();
        let source = if control == Control::Unknown {
            Provenance::Assumed { rule }
        } else {
            Provenance::Derived { rule }
        };
        Term::Level {
            pin: None,
            control: Fact::new(control, source),
        }
    }

    /// Whether it is this control, for the two that no state changes
    fn is(&self, wanted: &Control) -> bool {
        matches!(self, Term::Level { control, .. } if control.value == *wanted)
    }

    /// All of `terms`, flat; what always holds is left out
    fn all(terms: impl IntoIterator<Item = Term>) -> Term {
        let mut out = Vec::new();
        let mut always = None;
        for term in terms {
            match term {
                term if term.is(&Control::Never) => return term,
                term if term.is(&Control::Always) => always = always.or(Some(term)),
                Term::All(terms) => out.extend(terms),
                term => out.push(term),
            }
        }
        match out.len() {
            0 => always.unwrap_or_else(|| {
                Term::constant(Control::Always, "on whenever the part has its supply")
            }),
            1 => out.swap_remove(0),
            _ => Term::All(out),
        }
    }

    /// Any of `terms`, flat; what never holds is left out
    fn any(terms: impl IntoIterator<Item = Term>) -> Term {
        let mut out = Vec::new();
        let mut never = None;
        for term in terms {
            match term {
                term if term.is(&Control::Always) => return term,
                term if term.is(&Control::Never) => never = never.or(Some(term)),
                Term::Any(terms) => out.extend(terms),
                term => out.push(term),
            }
        }
        match out.len() {
            0 => never.unwrap_or_else(|| Term::constant(Control::Never, "nothing makes it")),
            1 => out.swap_remove(0),
            _ => Term::Any(out),
        }
    }

    /// The same with `change` made to each term that is no list of others
    fn with(self, change: &dyn Fn(Term) -> Term) -> Term {
        match self {
            Term::All(terms) => Term::all(terms.into_iter().map(|t| t.with(change))),
            Term::Any(terms) => Term::any(terms.into_iter().map(|t| t.with(change))),
            term => change(term),
        }
    }

    /// The term of a feed that takes power from `from`: that net has its supply whenever the feed passes any
    fn fed_from(self, from: NetId) -> Term {
        self.with(&|term| match term {
            Term::Supply { net, on: true } if net == from => {
                Term::constant(Control::Always, "the end that power comes from")
            }
            Term::Level { pin, control } => Term::Level {
                pin,
                control: follows_itself(control, from),
            },
            term => term,
        })
    }

    /// Whether a supply is there is not known for a net that no power is known to reach
    pub(super) fn followed(self, live: &BTreeSet<NetId>) -> Term {
        self.with(&|term| match term {
            Term::Supply { net, .. } if !live.contains(&net) => {
                Term::constant(Control::Unknown, NO_KNOWN_SOURCE)
            }
            term => term,
        })
    }

    /// Calls `f` with every control in it and the pin that has it
    pub(super) fn each_control<'t>(&'t self, f: &mut dyn FnMut(Option<PinId>, &'t Fact<Control>)) {
        match self {
            Term::Level { pin, control } => f(*pin, control),
            Term::Supply { .. } => {}
            Term::All(terms) | Term::Any(terms) => terms.iter().for_each(|t| t.each_control(f)),
        }
    }

    /// The nets whose supply is in it
    pub(super) fn supplies(&self) -> BTreeSet<NetId> {
        match self {
            Term::Level { .. } => BTreeSet::new(),
            Term::Supply { net, .. } => BTreeSet::from([*net]),
            Term::All(terms) | Term::Any(terms) => terms.iter().flat_map(Term::supplies).collect(),
        }
    }

    /// Whether it does not hold without `driver` at its level, whatever the other pins do
    fn needs(&self, driver: PinId) -> bool {
        match self {
            Term::Level { control, .. } => is_driven_by(&control.value, driver),
            Term::Supply { .. } => false,
            Term::All(terms) => terms.iter().any(|t| t.needs(driver)),
            Term::Any(terms) => !terms.is_empty() && terms.iter().all(|t| t.needs(driver)),
        }
    }

    /// The source of the first control in it that is an estimate
    fn estimate(&self) -> Option<Provenance> {
        let mut out = None;
        self.each_control(&mut |_, control| {
            if out.is_none() && control.source.is_estimate() {
                out = Some(control.source.clone());
            }
        });
        out
    }
}

fn is_driven_by(control: &Control, pin: PinId) -> bool {
    matches!(control, Control::Driven { driver, .. } if *driver == pin)
}

impl Feed {
    /// Calls `f` with every control that decides it and the pin that has it: [`Feed::control`] alone, or all of
    /// [`Feed::terms`]
    pub fn each_control<'f>(&'f self, f: &mut dyn FnMut(Option<PinId>, &'f Fact<Control>)) {
        match &self.terms {
            Some(terms) => terms.each_control(f),
            None => f(self.enable, &self.control),
        }
    }

    /// Every pin that drives a control of it, also one that does not switch it by itself
    pub fn drivers(&self) -> BTreeSet<PinId> {
        let mut out = BTreeSet::new();
        self.each_control(&mut |_, control| {
            if let Control::Driven { driver, .. } = &control.value {
                out.insert(*driver);
            }
        });
        out
    }

    /// Whether this pin switches it off by itself
    pub fn is_switched_by(&self, driver: PinId) -> bool {
        match &self.terms {
            Some(terms) => terms.needs(driver),
            None => is_driven_by(&self.control.value, driver),
        }
    }

    /// Whether something that is not known decides it
    pub fn is_unclear(&self) -> bool {
        let mut out = false;
        self.each_control(&mut |_, control| out |= control.value == Control::Unknown);
        out
    }

    /// Leaves out the supplies that no power is known to reach, where no state can tell that they are off. A switch of a
    /// circuit needs them: whether it is on is then not known.
    pub(super) fn follow(&mut self, live: &BTreeSet<NetId>, is_circuit: bool) {
        let mut needed = self.bias.iter().filter(|b| b.is_required);
        let is_unknown = is_circuit && needed.any(|b| !b.rails.is_subset(live));
        self.bias = self.bias.take().and_then(|b| b.followed(live));
        if let Some(terms) = self.terms.take() {
            let terms = terms.followed(live);
            if let Some(estimate) = terms.estimate()
                && !self.control.source.is_estimate()
            {
                self.control.source = estimate;
            }
            self.terms = Some(terms);
        }
        if !is_unknown {
            return;
        }
        let own = self.terms.take().unwrap_or_else(|| Term::Level {
            pin: self.enable,
            control: self.control.clone(),
        });
        let supply = Term::constant(Control::Unknown, NO_KNOWN_SOURCE);
        match Term::all([own, supply]) {
            Term::Level { control, .. } => self.control = control,
            whole => {
                (self.enable, self.control) = first(&whole);
                self.terms = Some(whole);
            }
        }
    }
}

impl PowerStates {
    /// The control that holds a feed off in a state: of several the first that does, else [`Feed::control`]
    pub fn held_by<'f>(&self, feed: &'f Feed, state: &PowerState) -> &'f Control {
        let mut held = None;
        if let Some(terms) = &feed.terms {
            let setting = Setting::of(&state.causes, false);
            terms.each_control(&mut |_, control| {
                let part = Some(feed.part);
                let levels = &state.levels;
                let level = || self.decides(&control.value, part, levels, levels, setting);
                if held.is_none() && level() == Level::Off {
                    held = Some(&control.value);
                }
            });
        }
        held.unwrap_or(&feed.control.value)
    }

    /// Whether a term of a feed through `part` holds
    pub(super) fn term(
        &self,
        term: &Term,
        part: PartId,
        (levels, before): (&Levels, &Levels),
        setting: Setting,
    ) -> Level {
        let of = |term: &Term| self.term(term, part, (levels, before), setting);
        match term {
            Term::Level { control, .. } => {
                self.decides(&control.value, Some(part), levels, before, setting)
            }
            Term::Supply { net, on } => {
                let at = |levels: &Levels| levels.get(net).copied().unwrap_or(Level::Off);
                // What is on while a rail is off goes by the round before, as an inverted enable does
                let level = match (on, at(if *on { levels } else { before })) {
                    (true, level) => level,
                    (false, Level::Off) => Level::On,
                    (false, Level::Unknown) => Level::Unknown,
                    (false, Level::On) => Level::Off,
                };
                if setting.guess { known(level) } else { level }
            }
            Term::All(terms) => terms.iter().map(of).min().unwrap_or(Level::On),
            Term::Any(terms) => terms.iter().map(of).max().unwrap_or(Level::Off),
        }
    }
}

impl Sources<'_> {
    /// The contacts of circuits that join two supplies. A load switch counts whatever its nets are called.
    pub(super) fn circuits(self) -> Vec<Passage> {
        let mut out = Vec::new();
        let edges = &self.conduction.edges;
        let inner = &self.conduction.inner.edges;
        let mut diodes: BTreeMap<PartId, Vec<(&Edge, &InnerEdge)>> = BTreeMap::new();
        for (i, inner) in inner.iter().filter(|(_, inner)| inner.kind == Kind::Diode) {
            let edge = &edges[*i];
            diodes.entry(edge.part).or_default().push((edge, inner));
        }
        for (i, inner) in inner {
            let edge = &edges[*i];
            let is_supply = (self.power.is_rail(edge.a) && self.power.is_rail(edge.b))
                || self.is_load_switch(edge.part);
            if inner.kind != Kind::Contact
                || !is_supply
                || !self.carries(edge.a)
                || !self.carries(edge.b)
            {
                continue;
            }
            // The diode that is left while the contact is open
            let beside = diodes.get(&edge.part).into_iter().flatten();
            let diodes = beside.filter(|(diode, _)| {
                [(edge.a, edge.b), (edge.b, edge.a)].contains(&(diode.a, diode.b))
            });
            let diodes = diodes.map(|(diode, inner)| self.diode(diode, inner));
            let way = Way::Circuit(diodes.collect());
            let mut terms = Terms {
                estimate: inner.is_from_figure().then(|| inner.source()),
                ..Terms::default()
            };
            self.take(&inner.when, [edge.a, edge.b], &mut terms);
            let Decided {
                enable, control, ..
            } = terms.decided(None);
            out.push(Passage {
                part: edge.part,
                a: edge.a,
                b: edge.b,
                enable,
                bias: terms.bias(),
                control,
                way,
                terms: Some(terms),
            });
        }
        out
    }

    /// A diode beside a contact
    fn diode(self, edge: &Edge, inner: &InnerEdge) -> Diode {
        let mut terms = Terms {
            estimate: inner.is_from_figure().then(|| Provenance::Assumed {
                rule: "a block diagram shows the body diode".to_owned(),
            }),
            ..Terms::default()
        };
        let is_always = inner.when == When::Always;
        if is_always {
            let along = Term::constant(Control::Always, "through the body diode");
            terms.whole.push(along);
        } else {
            self.take(&inner.when, [edge.a, edge.b], &mut terms);
        }
        let mut own = self.tree.of_part(edge.part);
        Diode {
            from: edge.a,
            is_always,
            is_forward: own.any(|c| {
                let is_input = c.power_input == Some(edge.a) || c.inputs.contains(&edge.a);
                is_input && c.output == Some(edge.b)
            }),
            bias: terms.bias(),
            terms,
        }
    }

    fn is_load_switch(self, part: PartId) -> bool {
        let mut own = self.tree.of_part(part);
        own.any(|c| c.kind == ConverterKind::LoadSwitch)
    }

    /// Adds a condition of a switch between `ends`, of which each part has to hold
    fn take(self, when: &When, ends: [NetId; 2], out: &mut Terms) {
        match when {
            When::Powered(pin) => match self.view.board.pin(*pin).net {
                Some(net) if self.carries(net) => {
                    out.powered.insert(net);
                }
                _ => out.whole.push(self.term(when)),
            },
            When::All(terms) => terms.iter().for_each(|term| self.take(term, ends, out)),
            // Power goes in at one of these pins, so one has its supply
            When::Any(terms) if self.is_any_end(terms, ends) => {}
            when => out.whole.push(self.term(when)),
        }
    }

    /// Whether a list of supplies has both ends of a switch in it
    fn is_any_end(self, terms: &[When], ends: [NetId; 2]) -> bool {
        let has = |end: &NetId| {
            let mut pins = terms.iter().filter_map(|term| match term {
                When::Powered(pin) => Some(*pin),
                _ => None,
            });
            pins.any(|pin| self.view.board.pin(pin).net == Some(*end))
        };
        ends.iter().all(has)
    }

    fn term(self, when: &When) -> Term {
        let supply = |pin: &PinId, on: bool| match self.view.board.pin(*pin).net {
            Some(net) if self.power.is_ground(net) => {
                let control = if on { Control::Never } else { Control::Always };
                let label = pin_label(self.view.board, *pin);
                Term::constant(control, &format!("{label} is on ground"))
            }
            Some(net) if self.view.board.net(net).kind != NetKind::Unconnected => {
                Term::Supply { net, on }
            }
            _ => {
                let label = pin_label(self.view.board, *pin);
                Term::constant(Control::Unknown, &format!("{label} is not connected"))
            }
        };
        let level = |pin: &PinId, high: bool| Term::Level {
            pin: Some(*pin),
            control: self.line_high(*pin, high),
        };
        match when {
            When::Always => Term::all([]),
            When::High(pin) => level(pin, true),
            When::Low(pin) => level(pin, false),
            When::Powered(pin) => supply(pin, true),
            When::Unpowered(pin) => supply(pin, false),
            When::Joined(pins) => self.joined(pins),
            When::All(terms) => Term::all(terms.iter().map(|term| self.term(term))),
            When::Any(terms) => Term::any(terms.iter().map(|term| self.term(term))),
            When::NotKnown(why) => Term::constant(Control::Unknown, why),
        }
    }

    /// Whether pins are joined outside their part: the same in every state
    fn joined(self, pins: &[PinId]) -> Term {
        let graph = Graph {
            board: self.view.board,
            power: self.power,
            conduction: self.conduction,
        };
        match conducts::joined(graph, pins) {
            Conducts::Yes => Term::constant(Control::Always, "the pins are joined"),
            Conducts::No => {
                Term::constant(Control::Never, "the pins that switch it are not joined")
            }
            Conducts::NotKnown(why) => Term::constant(Control::Unknown, &why.text(self.view.board)),
        }
    }

    /// The levels of every pin that a condition of a circuit names
    pub(super) fn lines(self) -> Lines {
        let mut wanted: BTreeSet<(PinId, bool)> = BTreeSet::new();
        for inner in self.conduction.inner.edges.values() {
            inner.when.each(&mut |term| match term {
                When::High(pin) => {
                    wanted.insert((*pin, true));
                }
                When::Low(pin) => {
                    wanted.insert((*pin, false));
                }
                _ => {}
            });
        }
        let line = |(pin, high)| ((pin, high), self.line_high(pin, high));
        wanted.into_iter().map(line).collect()
    }
}

/// A diode between the ends of a contact, which may conduct while the contact is open
pub(super) struct Diode {
    /// Its anode
    pub from: NetId,
    /// No condition is on it
    pub is_always: bool,
    /// It conducts from the input to the output that the pins of the part name
    pub is_forward: bool,
    pub bias: Option<Bias>,
    pub terms: Terms,
}

/// A condition taken apart for a passage: each of its parts has to hold
#[derive(Clone, Default)]
pub(super) struct Terms {
    /// All but the supplies that have to be there
    whole: Vec<Term>,
    /// The supplies that all have to be there
    powered: BTreeSet<NetId>,
    /// Why the passage as a whole is an estimate
    estimate: Option<Provenance>,
}

/// What decides a feed, as [`Feed`] has it
pub(super) struct Decided {
    pub enable: Option<PinId>,
    pub control: Fact<Control>,
    pub terms: Option<Term>,
}

impl Terms {
    /// The supplies that have to be there
    fn bias(&self) -> Option<Bias> {
        (!self.powered.is_empty()).then(|| Bias {
            rails: self.powered.clone(),
            is_required: true,
        })
    }

    /// What decides a feed from this end, or without an end what decides the switch
    pub(super) fn decided(&self, from: Option<NetId>) -> Decided {
        let terms = self.whole.iter().cloned();
        let terms = terms.map(|term| match from {
            Some(from) => term.fed_from(from),
            None => term,
        });
        let whole = join_rails(Term::all(terms));
        let (mut decided, estimate) = match whole {
            Term::Level { pin, control } => {
                let decided = Decided {
                    enable: pin,
                    control,
                    terms: None,
                };
                (decided, None)
            }
            whole => {
                let (enable, control) = first(&whole);
                let estimate = whole.estimate();
                let decided = Decided {
                    enable,
                    control,
                    terms: Some(whole),
                };
                (decided, estimate)
            }
        };
        if let Some(estimate) = self.estimate.clone().or(estimate) {
            decided.control.source = estimate;
        }
        decided
    }
}

/// The pins that follow rails, all of them in one list, as one control
fn join_rails(whole: Term) -> Term {
    let Term::All(terms) = whole else {
        return whole;
    };
    let mut joined: Option<(Option<PinId>, Fact<Control>)> = None;
    let mut out = Vec::new();
    for term in terms {
        let Term::Level { pin, control } = term else {
            out.push(term);
            continue;
        };
        let Control::Rails {
            rails: more,
            inverted: false,
        } = &control.value
        else {
            out.push(Term::Level { pin, control });
            continue;
        };
        match &mut joined {
            Some((_, first)) => {
                if let Control::Rails { rails, .. } = &mut first.value {
                    rails.extend(more);
                }
                let rule = format!("{} and {}", rule(&first.source), rule(&control.source));
                first.source = if first.source.is_estimate() || control.source.is_estimate() {
                    Provenance::Assumed { rule }
                } else {
                    Provenance::Derived { rule }
                };
            }
            None => joined = Some((pin, control)),
        }
    }
    out.extend(joined.map(|(pin, control)| Term::Level { pin, control }));
    Term::all(out)
}

/// The words of a rule, or those of any other source
fn rule(source: &Provenance) -> String {
    match source {
        Provenance::Derived { rule } | Provenance::Assumed { rule } => rule.clone(),
        source => source.to_string(),
    }
}

/// The control that stands for a whole condition, with its pin: one that has to hold, the least certain first. A
/// condition that has other parts than controls is [`Control::Unknown`], unless a driver has to switch it on too, so that
/// whoever reads one control alone never takes the feed for one that is always on.
fn first(whole: &Term) -> (Option<PinId>, Fact<Control>) {
    let rank = |control: &Control| match control {
        Control::Driven { .. } => 0,
        Control::Unknown => 1,
        Control::Rails { inverted: true, .. } => 2,
        Control::Rails {
            inverted: false, ..
        } => 3,
        Control::Always | Control::Never => 4,
    };
    let terms = match whole {
        Term::All(terms) => terms.as_slice(),
        term => std::slice::from_ref(term),
    };
    let is_level = |term: &Term| matches!(term, Term::Level { .. });
    let levels = terms.iter().filter_map(|term| match term {
        Term::Level { pin, control } => Some((*pin, control)),
        _ => None,
    });
    levels
        .min_by_key(|(_, control)| rank(&control.value))
        .filter(|(_, c)| rank(&c.value) == 0 || terms.iter().all(is_level))
        .map(|(pin, control)| (pin, control.clone()))
        .unwrap_or_else(|| {
            let source = Provenance::Derived {
                rule: "several conditions decide it".to_owned(),
            };
            (None, Fact::new(Control::Unknown, source))
        })
}

/// A supply that a passage takes power on from is there; the passage alone may bring up another one
pub(super) fn from_end(bias: Option<Bias>, from: NetId) -> Option<Bias> {
    let mut bias = bias?;
    bias.rails.remove(&from);
    (!bias.rails.is_empty()).then_some(bias)
}

/// An enable tied to the end that power comes from switches nothing; one tied to the other end waits for itself
pub(super) fn control_from(control: Fact<Control>, from: NetId) -> Fact<Control> {
    follows_itself(control, from)
}
