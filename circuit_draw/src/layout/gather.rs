//! What there is to draw: the nodes with their part in the picture, the elements, and the repeats as folded or open.

use super::{Remains, Side, Sides, Symbol, values};
use circuit_model::circuit::Object;
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Body, Class, Target};
use circuit_model::value::Off;
use erc_model::part_circuit::PartCircuit;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What a node is in the picture
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// It has lines from element to element
    Signal,
    /// It has a sign at every element that joins it
    Supply,
    Ground,
}

pub(super) struct Pin {
    pub name: String,
    pub side: Option<Side>,
    pub node: ObjectId,
}

/// A node, or the nodes that a folded repeat draws as one
pub(super) struct Net {
    pub node: ObjectId,
    pub pins: Vec<Pin>,
    /// The names of its pins, or its own for one inside
    pub label: String,
    pub role: Role,
}

pub(super) struct End {
    pub name: String,
    /// Index of the net
    pub net: usize,
    pub is_output: bool,
}

/// Where an element stands in the order of the circuit: its repeat or itself, the channel, itself
pub(super) type Key = (usize, usize, usize);

pub(super) struct Element {
    pub objects: Vec<ObjectId>,
    pub nodes: Vec<ObjectId>,
    pub symbol: Symbol,
    pub ends: Vec<End>,
    pub key: Key,
    pub names: Vec<String>,
    pub notes: Vec<String>,
}

impl Element {
    /// Its first and its second net, for a symbol with two terminals
    pub(super) fn pair(&self) -> Option<(usize, usize)> {
        match self.ends.as_slice() {
            [a, b] if self.symbol != Symbol::Block => Some((a.net, b.net)),
            _ => None,
        }
    }
}

/// A repeat of the circuit
pub(super) struct Repeat {
    pub id: ObjectId,
    /// Its place in the order: the first part of the [`Key`] of its elements
    pub at: usize,
    pub channels: usize,
    pub is_open: bool,
    pub can_fold: bool,
    /// The lines of its header
    pub header: Vec<String>,
}

pub(super) struct Gathered {
    pub nets: Vec<Net>,
    pub elements: Vec<Element>,
    pub repeats: Vec<Repeat>,
    pub left_out: Vec<ObjectId>,
}

/// A terminal of an object: its name and node, and whether it drives
struct Terminal {
    name: String,
    node: ObjectId,
    is_output: bool,
}

fn terminals(object: &Object) -> Vec<Terminal> {
    let is_element = !object.body.is_drawing()
        && !matches!(
            object.body,
            Body::Pin(_) | Body::Node(_) | Body::Parameter(_) | Body::Repeat(_)
        );
    if !is_element {
        return Vec::new();
    }
    let joins = match &object.body {
        Body::Part(part) => &part.pins,
        Body::Scripted(scripted) => &scripted.pins,
        _ => {
            let mut out = Vec::new();
            object.body.clone().refs(&mut |target, r| {
                if let (Target::Terminal(name), Some(node)) = (target, r.id()) {
                    out.push(Terminal {
                        name: name.replace('_', " "),
                        node,
                        is_output: matches!(name, "output" | "inverted"),
                    });
                }
            });
            return out;
        }
    };
    let own = joins.iter().filter_map(|(name, r)| {
        Some(Terminal {
            name: name.clone(),
            node: r.id()?,
            is_output: false,
        })
    });
    own.collect()
}

/// The nodes that hold the supply of something: those that a condition, a limit or a gate names as one
fn supplies(object: &Object) -> Vec<ObjectId> {
    let mut out = Vec::new();
    object.body.clone().refs(&mut |target, r| {
        let is_supply = matches!(
            target,
            Target::Mention("powered" | "powered_any" | "unpowered" | "passes_up_to")
                | Target::Terminal("supply")
        );
        if is_supply {
            out.extend(r.id());
        }
    });
    out
}

fn is_ground_name(name: &str) -> bool {
    let name = name.to_uppercase();
    name.contains("GND") || name.starts_with("VSS") || name.starts_with("VEE")
}

fn is_supply_name(name: &str) -> bool {
    let name = name.to_uppercase();
    ["VCC", "VDD", "VPWR"].iter().any(|w| name.contains(w)) || name == "V+"
}

fn symbol(object: &Object) -> Symbol {
    let contact = |a: &Ref, off: Option<&Off>| {
        Symbol::Contact(match off {
            None => Remains::NotStated,
            Some(Off::Blocks) => Remains::Blocks,
            Some(Off::DiodeFrom { from, .. }) if from == a => Remains::DiodeFromFirst,
            Some(Off::DiodeFrom { .. }) => Remains::DiodeFromSecond,
        })
    };
    match &object.body {
        Body::Switch(s) => contact(&s.a, s.off.as_ref()),
        Body::Rest(r) => contact(&r.a, r.otherwise.as_ref()),
        Body::Resistor(_) => Symbol::Resistor,
        Body::Capacitor(_) => Symbol::Capacitor,
        Body::Inductor(_) => Symbol::Inductor,
        Body::Diode(_) => Symbol::Diode,
        Body::Zener(_) => Symbol::Clamp,
        _ => Symbol::Block,
    }
}

/// A repeat with what its nodes stand for
struct Drawn<'a> {
    repeat: Repeat,
    nodes: Vec<(&'a str, Vec<ObjectId>)>,
}

fn varies(list: &[ObjectId]) -> bool {
    list.windows(2).any(|w| w[0] != w[1])
}

/// The id that an object of a repeat has in a channel of [`PartCircuit::flat`]
fn in_channel(id: ObjectId, channel: usize) -> ObjectId {
    match channel {
        0 => id,
        nth => ObjectId::derived(&[&id.to_string(), &nth.to_string()]),
    }
}

struct Gatherer<'a> {
    circuit: &'a PartCircuit,
    flat: HashMap<ObjectId, &'a Object>,
    names: HashMap<ObjectId, Vec<&'a str>>,
}

impl<'a> Gatherer<'a> {
    /// The names of the pins at a node, or its own
    fn name(&self, node: ObjectId) -> String {
        match self.names.get(&node) {
            Some(pins) => pins.join(", "),
            None => self.circuit.name_of(&Ref::Id(node)).to_owned(),
        }
    }

    fn repeats(&self, open: &BTreeSet<ObjectId>) -> Vec<Drawn<'a>> {
        let circuit = self.circuit;
        let mut nodes: HashMap<ObjectId, Vec<(&str, Vec<ObjectId>)>> = HashMap::new();
        // The repeats whose elements join a node; `None` for an element that is in no repeat
        let mut users: HashMap<ObjectId, BTreeSet<Option<ObjectId>>> = HashMap::new();
        let mut channels_of: HashMap<ObjectId, usize> = HashMap::new();
        for object in &circuit.drawn().objects {
            if let (Some(within), Body::Node(node)) = (object.within, &object.body) {
                let list: Vec<_> = node.stands_for.iter().filter_map(Ref::id).collect();
                let most = channels_of.entry(within).or_default();
                *most = (*most).max(list.len());
                nodes
                    .entry(within)
                    .or_default()
                    .push((object.name.as_str(), list));
            }
        }
        for object in &circuit.drawn().objects {
            let channels = object.within.and_then(|w| channels_of.get(&w));
            for channel in 0..channels.copied().unwrap_or(1) {
                if let Some(own) = self.flat.get(&in_channel(object.id, channel)) {
                    for terminal in terminals(own) {
                        let by = users.entry(terminal.node).or_default();
                        by.insert(object.within);
                    }
                }
            }
        }
        let mut out = Vec::new();
        for (at, object) in circuit.drawn().objects.iter().enumerate() {
            if !matches!(object.body, Body::Repeat(_)) {
                continue;
            }
            let nodes = nodes.remove(&object.id).unwrap_or_default();
            let channels = channels_of.get(&object.id).copied().unwrap_or_default();
            let can_fold = channels > 1 && self.can_fold(object.id, &nodes, &users);
            let lists = nodes.iter().filter(|(_, list)| varies(list));
            let lines = lists.map(|(name, list)| {
                let own: Vec<String> = list.iter().map(|n| self.name(*n)).collect();
                let own: Vec<&str> = own.iter().map(String::as_str).collect();
                format!("{name} = {}", values::names(&own))
            });
            let header = [format!("{channels} channels")].into_iter().chain(lines);
            out.push(Drawn {
                repeat: Repeat {
                    id: object.id,
                    at,
                    channels,
                    is_open: !can_fold || open.contains(&object.id),
                    can_fold,
                    header: header.collect(),
                },
                nodes,
            });
        }
        out
    }

    /// Whether one channel can stand for all: nothing else joins the nodes in which they differ, no node is in two
    /// lists, and those of a list are all grounds or none is
    fn can_fold(
        &self,
        repeat: ObjectId,
        nodes: &[(&str, Vec<ObjectId>)],
        users: &HashMap<ObjectId, BTreeSet<Option<ObjectId>>>,
    ) -> bool {
        let mut listed: BTreeSet<ObjectId> = BTreeSet::new();
        for (_, list) in nodes {
            let own: BTreeSet<ObjectId> = list.iter().copied().collect();
            if own.iter().any(|n| !listed.insert(*n)) {
                return false;
            }
        }
        nodes.iter().filter(|(_, l)| varies(l)).all(|(_, list)| {
            let is_ground = |n: &ObjectId| is_ground_name(&self.name(*n));
            let grounds = list.iter().filter(|n| is_ground(n)).count();
            let is_own = |n: &ObjectId| {
                let by = users.get(n);
                by.is_none_or(|by| by.iter().all(|w| *w == Some(repeat)))
            };
            (grounds == 0 || grounds == list.len()) && list.iter().all(is_own)
        })
    }
}

/// The nets by the node that they are found by; nodes that a folded repeat draws as one have one net
#[derive(Default)]
struct Nets {
    /// The first node of the list for each node of a folded one
    stands_in: HashMap<ObjectId, ObjectId>,
    at: HashMap<ObjectId, usize>,
    all: Vec<Net>,
}

impl Nets {
    fn index(&mut self, node: ObjectId) -> usize {
        let node = self.stands_in.get(&node).copied().unwrap_or(node);
        *self.at.entry(node).or_insert_with(|| {
            self.all.push(Net {
                node,
                pins: Vec::new(),
                label: String::new(),
                role: Role::Signal,
            });
            self.all.len() - 1
        })
    }

    fn find(&self, node: ObjectId) -> Option<usize> {
        let node = self.stands_in.get(&node).unwrap_or(&node);
        self.at.get(node).copied()
    }
}

pub(super) fn gather(circuit: &PartCircuit, sides: &Sides, open: &BTreeSet<ObjectId>) -> Gathered {
    let gatherer = Gatherer {
        circuit,
        flat: circuit.flat().objects.iter().map(|o| (o.id, o)).collect(),
        names: circuit.pins_by_node().into_iter().collect(),
    };
    let repeats = gatherer.repeats(open);
    let mut nets = Nets::default();
    for drawn in repeats.iter().filter(|d| !d.repeat.is_open) {
        for (_, list) in &drawn.nodes {
            if let Some(first) = list.first() {
                nets.stands_in.extend(list.iter().map(|n| (*n, *first)));
            }
        }
    }
    for (object, pin) in circuit.flat().pins() {
        if let Some(node) = pin.node.id() {
            let net = nets.index(node);
            nets.all[net].pins.push(Pin {
                name: object.name.clone(),
                side: sides.get(&object.name).copied(),
                node,
            });
        }
    }
    let mut left_out = Vec::new();
    let mut elements = Vec::new();
    let by_id: HashMap<ObjectId, &Repeat> =
        repeats.iter().map(|d| (d.repeat.id, &d.repeat)).collect();
    for (nth, object) in circuit.drawn().objects.iter().enumerate() {
        let repeat = object.within.and_then(|w| by_id.get(&w));
        let (at, channels, is_open) = match repeat {
            Some(r) => (r.at, r.channels, r.is_open),
            None => (nth, 1, true),
        };
        let own = (0..channels).filter_map(|c| gatherer.flat.get(&in_channel(object.id, c)));
        let own: Vec<&Object> = own.copied().collect();
        if is_open {
            for (channel, flat) in own.iter().enumerate() {
                let key = (at, channel, nth);
                elements.extend(element(circuit, flat, &[*flat], key, &mut nets));
            }
        } else {
            elements.extend(element(circuit, object, &own, (at, 0, nth), &mut nets));
        }
        let is_lost = object.body.class() == Class::Device as u16
            && own.iter().all(|o| terminals(o).is_empty());
        if is_lost {
            left_out.extend(own.iter().map(|o| o.id));
        }
    }
    elements.sort_by_key(|e: &Element| e.key);
    roles(circuit, &elements, &mut nets);
    for net in &mut nets.all {
        let pins: Vec<&str> = net.pins.iter().map(|p| p.name.as_str()).collect();
        net.label = match pins.as_slice() {
            [] => circuit.name_of(&Ref::Id(net.node)).to_owned(),
            pins => values::names(pins),
        };
    }
    Gathered {
        nets: nets.all,
        elements,
        repeats: repeats.into_iter().map(|d| d.repeat).collect(),
        left_out,
    }
}

/// One drawn element for the objects of `channels`; `said` is the object that its texts tell of
fn element(
    circuit: &PartCircuit,
    said: &Object,
    channels: &[&Object],
    key: Key,
    nets: &mut Nets,
) -> Option<Element> {
    let first = channels.first()?;
    let ends: Vec<End> = terminals(first)
        .into_iter()
        .map(|t| End {
            net: nets.index(t.node),
            name: t.name,
            is_output: t.is_output,
        })
        .collect();
    if ends.is_empty() {
        return None;
    }
    let symbol = match ends.as_slice() {
        [a, b] if a.net != b.net => symbol(first),
        _ => Symbol::Block,
    };
    let mut lines = values::lines(circuit, said);
    if symbol == Symbol::Block {
        lines.names.push(values::title(&said.body));
    }
    if matches!(said.body, Body::Rest(_)) {
        lines.notes.push("stated as a whole".to_owned());
    }
    let nodes = channels.iter().flat_map(|o| terminals(o));
    Some(Element {
        objects: channels.iter().map(|o| o.id).collect(),
        nodes: nodes.map(|t| t.node).collect(),
        symbol,
        ends,
        key,
        names: lines.names,
        notes: lines.notes,
    })
}

/// Finds the supplies and the grounds. A node that a contact joins with another one is a way through the chip and has
/// lines, whatever its name: the input of a load switch.
fn roles(circuit: &PartCircuit, elements: &[Element], nets: &mut Nets) {
    let mut supplied: BTreeSet<usize> = BTreeSet::new();
    for object in &circuit.flat().objects {
        let own = supplies(object);
        supplied.extend(own.into_iter().filter_map(|n| nets.find(n)));
    }
    let is_named = |net: &Net, test: fn(&str) -> bool| match net.pins.is_empty() {
        true => test(circuit.name_of(&Ref::Id(net.node))),
        false => net.pins.iter().any(|p| test(&p.name)),
    };
    let grounds: Vec<bool> = nets
        .all
        .iter()
        .map(|n| is_named(n, is_ground_name))
        .collect();
    let mut through: BTreeSet<usize> = BTreeSet::new();
    for element in elements {
        if let (Symbol::Contact(_), Some((a, b))) = (element.symbol, element.pair())
            && !grounds[a]
            && !grounds[b]
        {
            through.extend([a, b]);
        }
        let driven = element.ends.iter().filter(|e| e.is_output);
        through.extend(driven.map(|e| e.net));
    }
    for (i, net) in nets.all.iter_mut().enumerate() {
        let stands = |side| !net.pins.is_empty() && net.pins.iter().all(|p| p.side == Some(side));
        let is_free = !through.contains(&i);
        net.role = if grounds[i] || (is_free && stands(Side::Bottom)) {
            Role::Ground
        } else if is_free
            && (supplied.contains(&i) || stands(Side::Top) || is_named(&*net, is_supply_name))
        {
            Role::Supply
        } else {
            Role::Signal
        };
    }
}
