//! Signal following (NET-10): which nets conduct to which, through which parts. Nets are the nodes, the channels
//! of fitted parts the edges; an IC's logic is not an edge.
//!
//! A part of several channels (a resistor array, a dual MOSFET, a mux, a translator) gets an edge per channel, its
//! pins paired by their names, their units, the library symbol or its drawing. Channels side by side between the same
//! nets are an edge each. A part whose channels none of these pairs has no edges. Relays, load switches,
//! potentiometers and port protectors have none either.
//!
//! A part whose entry of the part database holds a circuit gets its edges from that and not from its names (NET-33):
//! [`Conduction::with_circuits`], with what the circuit says of each edge in [`Conduction::inner`].

mod contacts;
pub mod inner;
mod passives;
mod reader;
mod semiconductors;

use crate::class::PartClasses;
use crate::pins::Pins;
use crate::power::Power;
use crate::value::Values;
use erc_model::part_circuit::PartCircuit;
use erc_model::part_data::PartEntry;
use erc_model::{Board, NetId, PartClass, PartId, PinId, View};
use inner::{Inner, InnerEdge, Stopped};
use reader::{Channel, Reader};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// How a channel of a part passes a signal
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Element {
    /// Ohms, when the value reads
    Resistor(Option<f64>),
    /// Farads, when the value reads
    Capacitor(Option<f64>),
    Inductor,
    Ferrite,
    /// A net tie, a closed jumper, pins joined inside a module
    Short,
    Fuse,
    /// Conducts from `a` (anode) to `b` (cathode)
    Diode,
    /// Conducts from `b` to `a` above its breakdown, from `a` to `b` as a diode
    Zener,
    /// A TVS that conducts either way only above its breakdown, or one whose direction no source states; no mode
    /// passes it
    Clamp,
    /// Drain-source or collector-emitter channel, by the net that controls it
    Transistor {
        control: Option<NetId>,
    },
    /// A MOSFET's body diode or a diode inside a chip, from `a` to `b`
    BodyDiode,
    /// A mechanical switch or button, or an open jumper
    Switch,
    /// One channel of an analog switch, mux or pass-gate translator
    PassGate,
    /// One channel of a translator or buffer that drives its output, `a` to `b` when the direction is fixed
    Buffered,
    /// One channel of an isolator: the signal passes, no current does
    Isolated,
    /// A winding pair of a transformer, coupled for AC. A common-mode choke has none: a signal stays on its line.
    Coupled,
    /// Another way inside a chip, which [`Conduction::inner`] describes: a resistor to a supply or one that is switched,
    /// a transistor to ground, a diode behind a switch, one that protects an input. No mode passes it.
    Inner,
}

/// A channel between two nets
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub part: PartId,
    pub element: Element,
    pub a: NetId,
    pub b: NetId,
    /// The part's pins at `a` and `b`
    pub pins: (PinId, PinId),
}

impl Element {
    /// A throw of a switch or mux: of the throws on one common pin, one conducts at a time
    fn is_throw(self) -> bool {
        matches!(self, Element::Switch | Element::PassGate)
    }
}

impl Edge {
    /// The other end from `net`
    pub fn far(&self, net: NetId) -> NetId {
        if net == self.a { self.b } else { self.a }
    }

    /// The part's pin at `net`
    pub fn pin_at(&self, net: NetId) -> PinId {
        if net == self.a {
            self.pins.0
        } else {
            self.pins.1
        }
    }

    /// Whether `mode` passes the channel from `from` to its other end
    pub fn passes(&self, from: NetId, mode: Mode) -> bool {
        match self.element {
            Element::Resistor(_)
            | Element::Inductor
            | Element::Ferrite
            | Element::Short
            | Element::Fuse => true,
            Element::Diode | Element::Zener | Element::BodyDiode => from == self.a,
            Element::Transistor { .. }
            | Element::Switch
            | Element::PassGate
            | Element::Buffered
            | Element::Isolated => mode == Mode::Logic,
            Element::Capacitor(_) | Element::Coupled => mode == Mode::Ac,
            Element::Clamp | Element::Inner => false,
        }
    }
}

/// What a query lets through
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Current at DC: resistors, windings, fuses, diodes forward, body diodes; no capacitor, switch, channel or
    /// buffer
    Dc,
    /// A logic signal: DC paths and the channels of transistors, switches, translators and isolators
    Logic,
    /// An AC signal: DC paths, capacitors and coupled windings
    Ac,
}

/// One way from the start net to another
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Path {
    pub end: NetId,
    /// Indices into [`Conduction::edges`], from the start
    pub edges: Vec<usize>,
    /// The sum of the resistors on the way; `None` when a value does not read
    pub ohms: Option<f64>,
}

/// How far a query goes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Most parts on a path
    pub parts_max: usize,
    /// Rails and grounds end a path; they are reached but not passed
    pub stop_at_power: bool,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            parts_max: 4,
            stop_at_power: true,
        }
    }
}

/// KiCad's symbols of a resistor with a sense terminal beside each end, without the library
const FOUR_TERMINAL_SYMBOLS: [&str; 2] = ["R_Shunt", "R_Shunt_US"];

/// Whether a part's symbol is KiCad's resistor with four terminals. Its edges are the resistor between the current
/// pins 1 and 4, and a short from each of them to its sense pin (2 and 3).
pub fn has_sense_terminals(board: &Board, part: PartId) -> bool {
    let part = board.part(part);
    let symbol = part.lib_id.split_once(':').map_or(&*part.lib_id, |s| s.1);
    FOUR_TERMINAL_SYMBOLS.contains(&symbol) && part.pins.len() == 4
}

/// The conduction graph of a board as one variant mounts it
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Conduction {
    pub edges: Vec<Edge>,
    /// The edges at each net
    at: BTreeMap<NetId, Vec<usize>>,
    /// What the circuits of the parts say of their edges; empty without circuits
    #[serde(default)]
    pub inner: Inner,
}

impl Conduction {
    /// The channels of the fitted parts of `view`, in part order, then the pins joined inside modules
    pub fn of(
        view: View,
        classes: &PartClasses,
        values: &Values,
        power: &Power,
        pins: &Pins,
    ) -> Conduction {
        Self::with_circuits(view, classes, values, power, pins, &BTreeMap::new())
    }

    /// [`Conduction::of`], with the circuits that the parts' entries hold
    pub fn with_circuits(
        view: View,
        classes: &PartClasses,
        values: &Values,
        power: &Power,
        pins: &Pins,
        data: &BTreeMap<PartId, PartEntry>,
    ) -> Conduction {
        let b = view.board;
        let mut graph = Conduction::default();
        for part in view.fitted_components() {
            let reader = Reader::new(view, classes.get(part), values, power, pins, part);
            let circuit = data.get(&part).and_then(|e| e.data.circuit.as_deref());
            if circuit.is_some_and(|circuit| graph.add_inner(&reader, circuit)) {
                continue;
            }
            for channel in channels(&reader) {
                graph.add(view, part, channel);
            }
        }
        for join in &b.internals.joins {
            let mut fitted = join.pins.iter().copied().filter(|p| {
                let pin = b.pin(*p);
                pin.net.is_some() && view.fitted(pin.part)
            });
            let Some(first) = fitted.next() else {
                continue;
            };
            let mut nets = BTreeSet::from([b.pin(first).net]);
            for pin in fitted {
                if nets.insert(b.pin(pin).net) {
                    graph.add(view, b.pin(pin).part, (Element::Short, first, pin));
                }
            }
        }
        graph
    }

    /// Adds a channel between two pins; one with an end on no net, or both ends on one net, is no edge. Neither is
    /// one beside a short of the same part, nor a second throw between the same nets on one common pin: one of them
    /// conducts at a time. Other equal channels of a part (the elements of an array, the halves of a dual MOSFET) are
    /// edges side by side.
    fn add(&mut self, view: View, part: PartId, (element, pin_a, pin_b): Channel) -> Option<usize> {
        let b = view.board;
        let (net_a, net_b) = (b.pin(pin_a).net?, b.pin(pin_b).net?);
        if net_a == net_b {
            return None;
        }
        let mut own = self.edges.iter().rev().take_while(|e| e.part == part);
        let repeated = own.any(|e| {
            let same = (e.a, e.b) == (net_a, net_b);
            let shares_pin = e.pins.0 == pin_a || e.pins.1 == pin_b;
            (e.element == Element::Short && (same || (e.a, e.b) == (net_b, net_a)))
                || (e.element == element && e.pins == (pin_a, pin_b))
                || (e.element == element && same && element.is_throw() && shares_pin)
        });
        // What a circuit says of two inner ways differs, and its ways side by side are one already
        if repeated && element != Element::Inner {
            return None;
        }
        let i = self.edges.len();
        self.edges.push(Edge {
            part,
            element,
            a: net_a,
            b: net_b,
            pins: (pin_a, pin_b),
        });
        self.at.entry(net_a).or_default().push(i);
        self.at.entry(net_b).or_default().push(i);
        Some(i)
    }

    /// Adds the ways of a part's circuit; `false` when none of its pins is on the symbol, so that the names decide
    fn add_inner(&mut self, reader: &Reader, circuit: &PartCircuit) -> bool {
        let Some(reduced) = inner::reduce(reader, circuit) else {
            return false;
        };
        for (channel, edge) in reduced.channels {
            if let Some(i) = self.add(reader.view, reader.part, channel) {
                self.inner.edges.insert(i, edge);
            }
        }
        self.inner.stopped.extend(reduced.stopped);
        self.inner
            .conditions
            .insert(reader.part, reduced.conditions);
        self.inner.found.insert(reader.part, reduced.found);
        self.inner.parts.insert(reader.part);
        true
    }

    /// What a circuit says of an edge of this graph, with the edge's index; `None` for one that no circuit gave
    pub fn inner_of(&self, edge: &Edge) -> Option<(usize, &InnerEdge)> {
        if !self.inner.parts.contains(&edge.part) {
            return None;
        }
        let at_net = self.at.get(&edge.a)?.iter();
        let mut own = at_net.filter_map(|i| Some((*i, self.inner.edges.get(i)?)));
        own.find(|(i, _)| self.edges[*i] == *edge)
    }

    /// The edge that joins two pins of a part by its circuit, or an element that may
    pub fn between(&self, part: PartId, a: PinId, b: PinId) -> Between<'_> {
        let own = self.inner.edges.keys().copied();
        let edges: Vec<usize> = own
            .filter(|i| {
                let e = &self.edges[*i];
                e.part == part && (e.pins == (a, b) || e.pins == (b, a))
            })
            .collect();
        let mut stopped = self.inner.stopped.iter();
        let stopped =
            stopped.find(|s| s.part == part && s.pins.contains(&a) && s.pins.contains(&b));
        match (edges.is_empty(), stopped) {
            (false, _) => Between::Edges(edges),
            (true, Some(stopped)) => Between::NotKnown(stopped),
            (true, None) => Between::Nothing,
        }
    }

    /// The channels at a net
    pub fn edges_at(&self, net: NetId) -> impl Iterator<Item = &Edge> {
        self.at
            .get(&net)
            .into_iter()
            .flatten()
            .map(|i| &self.edges[*i])
    }

    /// The shortest path to every net `from` conducts to, nearest first, `from` left out. Of paths equally short, the
    /// one over the parts first on the board wins. A path never passes a net twice, nor from one throw of a switch or
    /// mux to another over their common pin.
    pub fn reach(&self, power: &Power, from: NetId, mode: Mode, limits: Limits) -> Vec<Path> {
        struct Step {
            /// The nets passed, the last one reached at the end
            nets: Vec<NetId>,
            edges: Vec<usize>,
            /// The pin the path came in by, when it came through a throw
            throw: Option<PinId>,
        }
        let mut out: Vec<Path> = Vec::new();
        let mut found = BTreeSet::from([from]);
        // A net entered by a throw's pin leaves fewer ways on than one entered otherwise, so both are followed
        let mut seen: BTreeSet<(NetId, Option<PinId>)> = BTreeSet::from([(from, None)]);
        let mut queue = VecDeque::from([Step {
            nets: vec![from],
            edges: Vec::new(),
            throw: None,
        }]);
        while let Some(step) = queue.pop_front() {
            let Some(&net) = step.nets.last() else {
                continue;
            };
            if step.edges.len() >= limits.parts_max {
                continue;
            }
            for &i in self.at.get(&net).into_iter().flatten() {
                let edge = &self.edges[i];
                let other_throw = edge.element.is_throw() && step.throw == Some(edge.pin_at(net));
                let far = edge.far(net);
                if other_throw || !edge.passes(net, mode) || step.nets.contains(&far) {
                    continue;
                }
                let throw = edge.element.is_throw().then(|| edge.pin_at(far));
                if seen.contains(&(far, None)) || !seen.insert((far, throw)) {
                    continue;
                }
                let mut edges = step.edges.clone();
                edges.push(i);
                if found.insert(far) {
                    out.push(Path {
                        end: far,
                        ohms: self.ohms(&edges),
                        edges: edges.clone(),
                    });
                }
                if limits.stop_at_power && power.is_power_net(far) {
                    continue;
                }
                let mut nets = step.nets.clone();
                nets.push(far);
                queue.push_back(Step { nets, edges, throw });
            }
        }
        out
    }

    /// The sum of the resistors among `edges`; `None` when a value does not read
    fn ohms(&self, edges: &[usize]) -> Option<f64> {
        edges
            .iter()
            .map(|i| match self.edges[*i].element {
                Element::Resistor(ohms) => ohms,
                _ => Some(0.0),
            })
            .sum()
    }

    /// The parts on a path, from the start
    pub fn parts<'a>(&'a self, path: &'a Path) -> impl Iterator<Item = PartId> + 'a {
        path.edges.iter().map(|i| self.edges[*i].part)
    }
}

/// What a part's circuit has between two of its pins
#[derive(Clone, Debug, PartialEq)]
pub enum Between<'c> {
    /// Indices into [`Conduction::edges`]
    Edges(Vec<usize>),
    /// Nothing in the circuit joins them; also for a part without a circuit
    Nothing,
    NotKnown(&'c Stopped),
}

/// The channels of one part by its class
fn channels(r: &Reader) -> Vec<Channel> {
    let mut out = passives::joined_pins(r);
    match r.class {
        PartClass::Resistor | PartClass::Thermistor { .. } => out.extend(passives::resistors(r)),
        PartClass::Capacitor { .. } => out.extend(passives::capacitors(r)),
        PartClass::Inductor | PartClass::FerriteBead => out.extend(passives::windings(r)),
        PartClass::Transformer => out.extend(passives::transformer(r)),
        PartClass::Fuse { .. } => out.extend(passives::fuse(r)),
        PartClass::NetTie if out.is_empty() => out = passives::net_tie(r),
        PartClass::Jumper => out.extend(passives::jumper(r)),
        PartClass::Connector { .. } => out.extend(semiconductors::jack_leds(r)),
        PartClass::Diode { kind } => out.extend(semiconductors::diodes(r, kind)),
        c if c.is_transistor() => out.extend(semiconductors::transistors(r)),
        PartClass::Switch { kind } => out.extend(contacts::mechanical(r, kind)),
        PartClass::AnalogSwitch => out.extend(contacts::analog(r)),
        PartClass::Ic => out.extend(contacts::named_contacts(r)),
        PartClass::Translator { class } => out.extend(contacts::translator(r, class)),
        PartClass::Isolator => out.extend(contacts::isolator(r)),
        PartClass::Unknown if r.says(&["common mode", "common-mode", "choke"]) => {
            out.extend(passives::windings(r));
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests;
