//! The circuit inside a part (VIEW-15) as edges between its pins (NET-33). Each way from pin to pin through inner nodes
//! is one edge, with the condition it conducts on, its resistance and the elements it comes from. An element that
//! cannot be reduced is in [`Inner::stopped`] with the pins it may join, and never left out silently.
//!
//! The steps, a file each: [`parts`] puts nested parts in place, [`elements`] makes links of the elements, [`logic`]
//! follows a gate signal back to pins, [`rest`] adds what the circuit states outright, [`ways`] joins links to ways.

mod elements;
mod logic;
mod parts;
mod rest;
#[cfg(test)]
mod tests;
mod ways;
mod words;

use super::Element;
use super::reader::{Channel, Reader};
use crate::pins::pin_text::{Same, same_pin};
use circuit_model::circuit::Object;
use circuit_model::id::{ObjectId, Ref};
use erc_model::part_circuit::PartCircuit;
use erc_model::part_data::Figure;
use erc_model::{NetKind, PartId, PinId, Provenance};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What the circuits of a board's parts say beside the edges; empty for a design without circuits
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Inner {
    /// The edges that come from a circuit, by their index in [`super::Conduction::edges`]
    pub edges: BTreeMap<usize, InnerEdge>,
    pub stopped: Vec<Stopped>,
    /// The parts whose edges come from a circuit and from no guess by names
    pub parts: BTreeSet<PartId>,
    /// When each element of a part's circuit conducts by itself, by its id in [`PartCircuit::flat`]: a switch by its
    /// contact and not by its body diode, a `rest` by its `closed`. A nested part has the condition that all of its elements share, else
    /// [`When::NotKnown`]. A gate with several inputs is no way for a signal, and has none.
    pub conditions: BTreeMap<PartId, BTreeMap<u64, When>>,
    /// The names of the circuit's pins that the symbol of the part has
    pub found: BTreeMap<PartId, BTreeSet<String>>,
}

/// What one way through a part is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// A switch or transistor, with or without a resistor in series
    Contact,
    Resistor,
    /// Conducts from the edge's `a` to its `b`
    Diode,
    /// Conducts from `b` to `a` above its voltage, from `a` to `b` as a diode
    Clamp,
    /// A gate drives the edge's `b` as its `a` says. No current flows from one to the other.
    Buffer {
        /// A direction pin chooses which end drives, and the condition says only that one of them does
        both_ways: bool,
    },
}

/// What a circuit says of one edge
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InnerEdge {
    pub kind: Kind,
    pub when: When,
    /// The resistance of the whole way, where every element on it has one and no other way lies beside it
    pub ohms: Option<Figure>,
    /// The forward voltage of a diode, the voltage of a clamp
    pub volts: Option<Figure>,
    /// The whole way passes signals only up to about the supply of each of these pins. Empty: no such limit is known
    /// for the whole way, so the full voltage may pass.
    pub passes_up_to: Vec<PinId>,
    /// The whole way opens above each of these. Empty: nothing is known to open it, so it may stay closed at any
    /// voltage.
    pub opens_above: Vec<OpensAbove>,
    /// A limit of voltage is known that is not in the two lists: only some of the ways side by side have it, the
    /// symbol does not have its pin, or it is the gate voltage of a transistor. Less than the full voltage may pass.
    pub has_other_limit: bool,
    /// The elements on the way, from `a` to `b`
    pub elements: Vec<ElementRef>,
}

impl InnerEdge {
    /// Whether a block diagram, and no table or text, is all that shows one of its elements
    pub fn is_from_figure(&self) -> bool {
        self.elements.iter().any(|e| e.from_figure)
    }

    /// Where it is written; assumed where only a block diagram shows it
    pub fn source(&self) -> Provenance {
        let mut docs: Vec<&str> = self.elements.iter().map(|e| e.doc.as_str()).collect();
        docs.dedup();
        let doc = docs.join(", ");
        if self.is_from_figure() {
            Provenance::Assumed {
                rule: format!("a block diagram shows it, {doc}"),
            }
        } else {
            Provenance::Datasheet { doc }
        }
    }

    /// Its elements in words: `switch S1 and resistor R2`
    pub fn names(&self) -> String {
        let names: Vec<&str> = self.elements.iter().map(|e| e.name.as_str()).collect();
        names.join(" and ")
    }
}

/// An element of a circuit, as a finding or a trace names it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementRef {
    /// Its id in [`PartCircuit::flat`]
    pub object: u64,
    /// `switch S1`, or `switch` for one without a name
    pub name: String,
    pub doc: String,
    pub from_figure: bool,
}

impl ElementRef {
    fn of(object: &Object) -> ElementRef {
        let word = object.body.word();
        ElementRef {
            object: object.id.0,
            name: match object.name.as_str() {
                "" => word.to_owned(),
                name => format!("{word} {name}"),
            },
            doc: object.doc.clone(),
            from_figure: object.from_figure,
        }
    }
}

/// Above which voltage a switch opens by itself
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpensAbove {
    /// The pins it watches
    pub pins: Vec<PinId>,
    pub volts: Option<Figure>,
    /// The pin whose resistor to ground chooses the row of `table`
    pub set_by: Option<PinId>,
    /// Ohms at `set_by`, and the voltage they choose
    pub table: Vec<(f64, Figure)>,
}

/// When an edge conducts, in terms of the part's pins
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum When {
    Always,
    High(PinId),
    Low(PinId),
    /// The pin has its supply
    Powered(PinId),
    Unpowered(PinId),
    /// These pins are joined outside the part
    Joined(Vec<PinId>),
    All(Vec<When>),
    Any(Vec<When>),
    /// Names the element or pin that the reduction stopped at
    NotKnown(String),
}

impl When {
    /// All of `terms`, flat
    pub fn all(terms: impl IntoIterator<Item = When>) -> When {
        let mut out: Vec<When> = Vec::new();
        for term in terms {
            let terms = match term {
                When::Always => continue,
                When::All(terms) => terms,
                term => vec![term],
            };
            for term in terms {
                if !out.contains(&term) {
                    out.push(term);
                }
            }
        }
        match out.len() {
            0 => When::Always,
            1 => out.swap_remove(0),
            _ => When::All(out),
        }
    }

    /// Any of `terms`, flat; of no terms, never
    pub fn any(terms: impl IntoIterator<Item = When>) -> When {
        let mut out: Vec<When> = Vec::new();
        for term in terms {
            let terms = match term {
                When::Always => return When::Always,
                When::Any(terms) => terms,
                term => vec![term],
            };
            for term in terms {
                if !out.contains(&term) {
                    out.push(term);
                }
            }
        }
        match out.len() {
            1 => out.swap_remove(0),
            _ => When::Any(out),
        }
    }

    /// Calls `f` with every condition that is no list of others
    pub fn each<'w>(&'w self, f: &mut dyn FnMut(&'w When)) {
        match self {
            When::All(terms) | When::Any(terms) => terms.iter().for_each(|t| t.each(f)),
            term => f(term),
        }
    }

    /// The first thing in it that is not known
    pub fn not_known(&self) -> Option<&str> {
        let mut found = None;
        self.each(&mut |term| {
            if let (When::NotKnown(why), None) = (term, found) {
                found = Some(why.as_str());
            }
        });
        found
    }
}

/// An element that could not be reduced
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stopped {
    pub part: PartId,
    pub element: ElementRef,
    pub why: String,
    /// The pins it may join: whether two of them conduct is not known
    pub pins: Vec<PinId>,
}

/// What a circuit gives for its part
pub(super) struct Reduced {
    pub channels: Vec<(Channel, InnerEdge)>,
    pub stopped: Vec<Stopped>,
    /// [`Inner::conditions`] of the part
    pub conditions: BTreeMap<u64, When>,
    /// [`Inner::found`] of the part
    pub found: BTreeSet<String>,
}

/// A circuit with its pins found on the part
struct Seen<'r> {
    circuit: &'r PartCircuit,
    reader: &'r Reader<'r>,
    /// The part's pins at each node, one for each net
    pins: BTreeMap<ObjectId, Vec<PinId>>,
    /// The nodes with pins of the circuit
    outer: BTreeSet<ObjectId>,
    /// The same in the order of the circuit's pins
    order: Vec<ObjectId>,
    /// The names of the circuit's pins that the symbol has
    found: BTreeSet<String>,
    /// A connected pin of the symbol has no name of the circuit: it may be one that the circuit has under another name
    has_unclaimed: bool,
}

/// The edges of a part by its circuit; `None` when no pin of the symbol has a name of the circuit
pub(super) fn reduce(reader: &Reader, circuit: &PartCircuit) -> Option<Reduced> {
    let (whole, mut stops) = parts::in_place(circuit);
    let seen = Seen::new(reader, &whole)?;
    let mut links = elements::links(&seen, &mut stops);
    let conditions = elements::conditions(&seen, &links);
    rest::add_links(&seen, &mut links, &mut stops);
    let mut found = ways::ways(&seen, &links, &mut stops);
    rest::add_ways(&seen, &mut found);
    stops.extend(seen.missing(&found));
    stops.extend(seen.split());
    let joins = ways::Reach::new(&links);
    let stopped = stops.into_iter().map(|stop| Stopped {
        part: reader.part,
        pins: seen.pins_reached(&joins, &stop.nodes),
        element: stop.element,
        why: stop.why,
    });
    let contacts = found.iter().filter(|way| way.edge.kind == Kind::Contact);
    let contacts: BTreeSet<_> = contacts
        .flat_map(|way| [(way.a, way.b), (way.b, way.a)])
        .collect();
    Some(Reduced {
        stopped: stopped.collect(),
        channels: found
            .into_iter()
            .flat_map(|way| seen.channels(way, &contacts))
            .collect(),
        conditions,
        found: seen.found,
    })
}

/// A way that is still between nodes: one element, one half of it, or several in series
struct Way {
    a: ObjectId,
    b: ObjectId,
    edge: InnerEdge,
    role: Role,
}

/// What a way between two nodes is to its element
enum Role {
    /// What the element is there for, or several elements together
    Main,
    /// A diode that a transistor or a switch has beside its contact
    Side,
    /// The resistance that is left of a switch while it is open
    Leak,
    /// The signal through a gate that has these nodes as supply and ground
    Gate(Vec<ObjectId>),
}

/// An element that a step could not reduce, by the nodes it touches
struct Stop {
    element: ElementRef,
    why: String,
    nodes: Vec<ObjectId>,
}

impl<'r> Seen<'r> {
    fn new(reader: &'r Reader<'r>, circuit: &'r PartCircuit) -> Option<Seen<'r>> {
        let of_part = &reader.view.board.part(reader.part).pins;
        let pin = |id: &PinId| reader.view.board.pin(*id);
        let mut claimed: BTreeSet<PinId> = BTreeSet::new();
        let mut by_object: BTreeMap<ObjectId, Vec<PinId>> = BTreeMap::new();
        // A symbol's pin goes to the circuit's pin of its whole name before one that shares a function with it
        for wanted in [Same::Exact, Same::Function] {
            for (object, own) in circuit.flat().pins() {
                if by_object.contains_key(&object.id) {
                    continue;
                }
                let fits = |id: &&PinId| {
                    let by_number = !own.number.is_empty() && own.number == pin(id).number;
                    !claimed.contains(*id)
                        && (by_number || same_pin(&object.name, &pin(id).name) == Some(wanted))
                };
                let found: Vec<PinId> = of_part.iter().filter(fits).copied().collect();
                if !found.is_empty() {
                    claimed.extend(&found);
                    by_object.insert(object.id, found);
                }
            }
        }
        if claimed.is_empty() {
            return None;
        }
        let mut of_part = of_part.iter();
        let has_unclaimed = of_part.any(|id| pin(id).net.is_some() && !claimed.contains(id));
        let names = circuit.flat().pins();
        let found = names.filter(|(object, _)| by_object.contains_key(&object.id));
        let found = found.map(|(object, _)| object.name.clone()).collect();
        let mut pins: BTreeMap<ObjectId, Vec<PinId>> = BTreeMap::new();
        let mut outer = BTreeSet::new();
        let mut order = Vec::new();
        for (object, own) in circuit.flat().pins() {
            let Some(node) = own.node.id() else { continue };
            if outer.insert(node) {
                order.push(node);
            }
            let at = pins.entry(node).or_default();
            for id in by_object.remove(&object.id).unwrap_or_default() {
                let net = pin(&id).net;
                let is_known = at
                    .iter()
                    .any(|other| net.is_some() && pin(other).net == net);
                if !is_known {
                    at.push(id);
                }
            }
        }
        // A connected pin speaks for its node before an open one
        for at in pins.values_mut() {
            at.sort_by_key(|id| pin(id).net.is_none());
        }
        Some(Seen {
            circuit,
            reader,
            pins,
            outer,
            order,
            found,
            has_unclaimed,
        })
    }

    /// The part's pin that a condition's node is
    fn pin(&self, node: &Ref) -> Result<PinId, String> {
        let name = self.circuit.name_of(node);
        match node.id() {
            Some(id) if self.outer.contains(&id) => self
                .pins
                .get(&id)
                .and_then(|pins| pins.first())
                .copied()
                .ok_or_else(|| format!("the symbol has no pin {name}")),
            _ => Err(format!("{name} is no pin")),
        }
    }

    fn figure(
        &self,
        object: &Object,
        limits: Option<&circuit_model::value::Limits>,
    ) -> Option<Figure> {
        self.circuit.figure(object, limits?)
    }

    /// The pins at `nodes` or joined to them by links
    fn pins_reached(&self, joins: &ways::Reach, nodes: &[ObjectId]) -> Vec<PinId> {
        let mut out: Vec<PinId> = Vec::new();
        for node in joins.from(nodes, &self.outer) {
            out.extend(self.pins.get(&node).into_iter().flatten());
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Whether the board has a node on a ground
    fn is_ground(&self, node: &Ref) -> bool {
        let pins = node.id().and_then(|id| self.pins.get(&id));
        let mut nets = pins
            .into_iter()
            .flatten()
            .filter_map(|pin| self.reader.view.board.pin(*pin).net);
        nets.any(|net| self.reader.power.is_ground(net))
    }

    /// The nodes with pins that the board has on different nets
    fn split(&self) -> Vec<Stop> {
        let board = self.reader.view.board;
        let is_connected = |pin: &&PinId| {
            let net = board.pin(**pin).net;
            net.is_some_and(|net| board.net(net).kind != NetKind::Unconnected)
        };
        let mut told = BTreeSet::new();
        let mut out = Vec::new();
        for (object, own) in self.circuit.flat().pins() {
            let Some(node) = own.node.id() else { continue };
            // The pins of a node are one for each net
            let pins = self.pins.get(&node).into_iter().flatten();
            if pins.filter(is_connected).count() > 1 && told.insert(node) {
                out.push(Stop {
                    element: parts::element_of(object),
                    why: "the chip joins them".to_owned(),
                    nodes: vec![node],
                });
            }
        }
        out
    }

    /// The ends of ways whose pin the symbol does not have, so that the way is no edge
    fn missing(&self, ways: &[Way]) -> Vec<Stop> {
        // Every connected pin has its place in the circuit: the entry is of a family, and this one has fewer channels
        if !self.has_unclaimed {
            return Vec::new();
        }
        let mut out: BTreeMap<ObjectId, Stop> = BTreeMap::new();
        for way in ways {
            for (node, other) in [(way.a, way.b), (way.b, way.a)] {
                let has_pin = self.pins.get(&node).is_some_and(|pins| !pins.is_empty());
                let Some(element) = way.edge.elements.first().filter(|_| !has_pin) else {
                    continue;
                };
                let node_ref = Ref::Id(node);
                let name = self.circuit.name_of(&node_ref);
                let stop = out.entry(node).or_insert_with(|| Stop {
                    element: element.clone(),
                    why: format!("the symbol has no pin {name}"),
                    nodes: Vec::new(),
                });
                stop.nodes.push(other);
            }
        }
        // A way without any pin on the symbol joins nothing on the board
        let mut out: Vec<Stop> = out.into_values().collect();
        let has_pin = |node: &ObjectId| self.pins.get(node).is_some_and(|pins| !pins.is_empty());
        out.retain(|stop| stop.nodes.iter().any(has_pin));
        out
    }

    /// A way as channels between the part's pins, one for each pair of nets; `contacts` are the nodes that a contact is
    /// between
    fn channels(
        &self,
        way: Way,
        contacts: &BTreeSet<(ObjectId, ObjectId)>,
    ) -> Vec<(Channel, InnerEdge)> {
        let has_contact = contacts.contains(&(way.a, way.b));
        let at = |node| self.pins.get(&node).map_or(&[][..], Vec::as_slice);
        let mut out = Vec::new();
        for a in at(way.a) {
            for b in at(way.b) {
                let element = match self.element(&way.edge, *a, *b) {
                    Element::BodyDiode if !has_contact && self.protects_input(*a, *b) => {
                        Element::Inner
                    }
                    element => element,
                };
                out.push(((element, *a, *b), way.edge.clone()));
            }
        }
        out
    }

    /// Whether a diode between two pins protects a signal pin against a supply or a ground: no signal and no supply is
    /// meant to pass it
    fn protects_input(&self, a: PinId, b: PinId) -> bool {
        use crate::pins::PinUse::{
            ExposedPad, Ground, InternalSupply, PowerOutput, Supply, SwitchNode,
        };
        let is_supply = |pin: PinId| match self.reader.pins.what(pin) {
            Some(Ground | Supply | InternalSupply | PowerOutput | SwitchNode | ExposedPad) => true,
            Some(_) => false,
            None => {
                let net = self.reader.view.board.pin(pin).net;
                net.is_some_and(|net| self.reader.power.is_power_net(net))
            }
        };
        is_supply(a) != is_supply(b)
    }

    /// How the callers that know no circuits see a way
    fn element(&self, edge: &InnerEdge, a: PinId, b: PinId) -> Element {
        let net = |pin| self.reader.view.board.pin(pin).net;
        let is =
            |test: &dyn Fn(erc_model::NetId) -> bool| [a, b].into_iter().filter_map(net).any(test);
        // A channel of a switch that the board ties to ground is no switch to ground
        let is_channel = |pin| {
            use crate::pins::PinUse::{AnalogInput, AnalogOutput, Channel, Data, Gpio, Sense};
            let what = self.reader.pins.what(pin);
            matches!(
                what,
                Some(AnalogInput | AnalogOutput | Channel | Data | Gpio | Sense)
            )
        };
        let is_ground =
            |pin| net(pin).is_some_and(|n| self.reader.power.is_ground(n)) && !is_channel(pin);
        let to_ground = is_ground(a) || is_ground(b);
        let to_power = is(&|n| self.reader.power.is_power_net(n));
        match edge.kind {
            Kind::Buffer { .. } => Element::Buffered,
            Kind::Contact if !to_ground => Element::PassGate,
            Kind::Resistor if edge.when == When::Always && !to_power => {
                Element::Resistor(edge.ohms.as_ref().and_then(|o| o.typ))
            }
            Kind::Diode if edge.when == When::Always => Element::BodyDiode,
            Kind::Clamp if edge.when == When::Always => Element::Clamp,
            Kind::Contact | Kind::Resistor | Kind::Diode | Kind::Clamp => Element::Inner,
        }
    }
}
