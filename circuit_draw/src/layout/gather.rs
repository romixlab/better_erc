//! What there is to draw: the nodes with their part in the picture, the elements, and the repeats as folded or open.

use super::{Look, Remains, Side, Symbol, values};
use crate::picture::ElementState;
use circuit_model::circuit::Object;
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Body, Class, Target};
use circuit_model::value::Off;
use erc_model::part_circuit::PartCircuit;
use std::collections::{BTreeSet, HashMap};

/// What a node is in the picture
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// It has lines from element to element
    Signal,
    /// It has a sign at every element that joins it
    Supply,
    /// A supply below ground: a sign as well, but that of no ground
    Negative,
    Ground,
}

impl Role {
    /// Whether its pins and signs are at the bottom
    pub(super) fn is_below(self) -> bool {
        matches!(self, Role::Negative | Role::Ground)
    }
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
    /// The name that a repeat has for them, where all of its channels are drawn as one
    pub short: Option<String>,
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
    /// How often it is drawn
    pub times: usize,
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
                        name: match name {
                            "inputs" => "in".to_owned(),
                            "output" => "out".to_owned(),
                            name => name.replace('_', " "),
                        },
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

/// The nodes that hold the supply of something: those that a condition or a gate names as one
fn supplies(object: &Object) -> Vec<ObjectId> {
    let mut out = Vec::new();
    object.body.clone().refs(&mut |target, r| {
        let is_supply = matches!(
            target,
            Target::Mention("powered" | "powered_any" | "unpowered") | Target::Terminal("supply")
        );
        if is_supply {
            out.extend(r.id());
        }
    });
    out
}

/// Whether a name is `word` for one of several: with a letter before it (`AGND`), or a number, a voltage, a letter or a
/// block after it (`VCC5V`, `VCCA`, `VDD_IO`). `VCC_EN` and `GND_DET` are signals.
fn is_word(name: &str, word: &str) -> bool {
    const BLOCKS: [&str; 5] = ["IO", "INT", "AUX", "CORE", "PWR"];
    let Some((before, after)) = name.split_once(word) else {
        return false;
    };
    let after = after.trim_start_matches(['_', ' ']);
    let mut letters = after.chars();
    let is_one_of = match letters.next() {
        None => true,
        Some(first) if first.is_ascii_digit() => {
            letters.all(|c| c.is_ascii_digit() || matches!(c, '.' | 'V'))
        }
        Some(first) if first.is_ascii_alphabetic() => {
            letters.all(|c| c.is_ascii_digit()) || BLOCKS.contains(&after)
        }
        Some(_) => false,
    };
    let is_plain = |c: char| c.is_ascii_alphabetic();
    is_one_of && before.len() <= 1 && before.chars().all(is_plain)
}

/// The sign that a name asks for. Of a name with several functions (`EP/GND`) one is enough.
fn sign_of(name: &str) -> Option<Role> {
    let name = name.to_uppercase();
    let is_any = |words: &[&str]| {
        let mut functions = name.split('/').map(str::trim);
        functions.any(|f| words.iter().any(|w| is_word(f, w)))
    };
    // `VCC-`: the same words with a sign at their end
    let of_sign = |sign: char| {
        let mut functions = name.split('/').filter_map(|f| f.trim().strip_suffix(sign));
        functions.any(|f| f == "V" || is_word(f, "VCC") || is_word(f, "VDD"))
    };
    if is_any(&["GND", "VSS"]) {
        Some(Role::Ground)
    } else if is_any(&["VEE"]) || of_sign('-') {
        Some(Role::Negative)
    } else if is_any(&["VCC", "VDD", "VPWR"]) || of_sign('+') {
        Some(Role::Supply)
    } else {
        None
    }
}

/// The sign of a node with pins of these names: that of a ground before that of a supply
fn sign_of_all<'n>(names: impl Iterator<Item = &'n str>) -> Option<Role> {
    let signs: Vec<Role> = names.filter_map(sign_of).collect();
    let order = [Role::Ground, Role::Negative, Role::Supply];
    order.into_iter().find(|role| signs.contains(role))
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
struct Drawn {
    repeat: Repeat,
    /// The channels that the part has, by their number in the circuit: those of a list are drawn as one
    groups: Vec<Vec<usize>>,
    /// The nodes that each list has for the channels of a group, with its name, group by group
    merged: Vec<(String, Vec<ObjectId>)>,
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
    /// The names of the pins that the part has; `None` for all
    has: Option<&'a BTreeSet<String>>,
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

    fn has_pin(&self, name: &str) -> bool {
        self.has.is_none_or(|has| has.contains(name))
    }

    /// The channels of a repeat that the part has: one whose own nodes have pins, of which the part has none, is of
    /// another package
    fn channels(&self, count: usize, nodes: &[(&str, Vec<ObjectId>)]) -> Vec<usize> {
        let is_there = |channel: &usize| {
            let lists = nodes.iter().filter(|(_, list)| varies(list));
            let own = lists.filter_map(|(_, list)| list.get(*channel));
            let mut pins = own
                .filter_map(|node| self.names.get(node))
                .flatten()
                .peekable();
            pins.peek().is_none() || pins.any(|name| self.has_pin(name))
        };
        (0..count).filter(is_there).collect()
    }

    /// The channels in groups: each alone in an open repeat, else those together whose elements all do the same
    fn groups(
        &self,
        repeat: ObjectId,
        (channels, is_open): (&[usize], bool),
        state: Option<&dyn Fn(ObjectId) -> ElementState>,
    ) -> Vec<Vec<usize>> {
        if is_open {
            return channels.iter().map(|c| vec![*c]).collect();
        }
        let Some(state) = state else {
            return vec![channels.to_vec()];
        };
        let objects = self.circuit.drawn().objects.iter();
        let own: Vec<ObjectId> = objects
            .filter(|o| o.within == Some(repeat))
            .filter(|o| {
                self.flat
                    .get(&o.id)
                    .is_some_and(|o| !terminals(o).is_empty())
            })
            .map(|o| o.id)
            .collect();
        let mut groups: Vec<(Vec<ElementState>, Vec<usize>)> = Vec::new();
        for channel in channels {
            let does: Vec<_> = own
                .iter()
                .map(|id| state(in_channel(*id, *channel)))
                .collect();
            match groups.iter_mut().find(|(others, _)| *others == does) {
                Some((_, group)) => group.push(*channel),
                None => groups.push((does, vec![*channel])),
            }
        }
        groups.into_iter().map(|(_, group)| group).collect()
    }

    fn repeats(&self, look: &Look<'_>) -> Vec<Drawn> {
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
        let mut there: HashMap<ObjectId, Vec<usize>> = HashMap::new();
        for (repeat, lists) in &mut nodes {
            let count = channels_of.get(repeat).copied().unwrap_or_default();
            let own = self.channels(count, lists);
            for (_, list) in lists {
                *list = own.iter().filter_map(|c| list.get(*c)).copied().collect();
            }
            there.insert(*repeat, own);
        }
        for object in &circuit.drawn().objects {
            let channels = object.within.and_then(|w| there.get(&w));
            for channel in channels.map_or(&[0][..], Vec::as_slice).iter().copied() {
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
            let own = there.remove(&object.id).unwrap_or_default();
            let channels = own.len();
            let can_fold = channels > 1 && self.can_fold(object.id, &nodes, &users);
            let lists = nodes.iter().filter(|(_, list)| varies(list));
            let lines = lists.map(|(name, list)| {
                let own: Vec<String> = list.iter().map(|n| self.name(*n)).collect();
                let own: Vec<&str> = own.iter().map(String::as_str).collect();
                format!("{name} = {}", values::names(&own))
            });
            let is_open = !can_fold || look.open.contains(&object.id);
            let groups = self.groups(object.id, (&own, is_open), look.state);
            let count = match (is_open, groups.len()) {
                (true, _) | (_, 1) => format!("{channels} channels"),
                (false, states) => format!("{channels} channels in {states} states"),
            };
            let header = [count].into_iter().chain(lines).collect();
            // The place of each channel in the lists, which have only those that the part has
            let place = |channel: &usize| own.iter().position(|c| c == channel);
            let merged = match is_open {
                true => Vec::new(),
                false => groups
                    .iter()
                    .flat_map(|group| {
                        nodes.iter().map(move |(name, list)| {
                            let own = group.iter().filter_map(|c| list.get(place(c)?));
                            ((*name).to_owned(), own.copied().collect())
                        })
                    })
                    .collect(),
            };
            out.push(Drawn {
                repeat: Repeat {
                    id: object.id,
                    at,
                    channels,
                    times: groups.len(),
                    is_open,
                    can_fold,
                    header,
                },
                groups,
                merged,
            });
        }
        out
    }

    /// Whether one channel can stand for all: nothing else joins the nodes in which they differ, no node is in two
    /// lists, and those of a list all have the same sign or none has one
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
            let sign = |n: &ObjectId| match self.names.get(n) {
                Some(pins) => sign_of_all(pins.iter().copied()),
                None => sign_of(self.circuit.name_of(&Ref::Id(*n))),
            };
            let has_one_sign = list.windows(2).all(|w| sign(&w[0]) == sign(&w[1]));
            let is_own = |n: &ObjectId| {
                let by = users.get(n);
                by.is_none_or(|by| by.iter().all(|w| *w == Some(repeat)))
            };
            has_one_sign && list.iter().all(is_own)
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
                short: None,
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

/// What there is to draw of the circuit
pub(super) fn gather(circuit: &PartCircuit, look: &Look<'_>) -> Gathered {
    let gatherer = Gatherer {
        circuit,
        has: look.pins.as_ref(),
        flat: circuit.flat().objects.iter().map(|o| (o.id, o)).collect(),
        names: circuit.pins_by_node().into_iter().collect(),
    };
    let repeats = gatherer.repeats(look);
    let mut nets = Nets::default();
    for (_, list) in repeats.iter().flat_map(|d| &d.merged) {
        if let Some(first) = list.first() {
            nets.stands_in.extend(list.iter().map(|n| (*n, *first)));
        }
    }
    let pins = circuit.flat().pins();
    for (object, pin) in pins.filter(|(o, _)| gatherer.has_pin(&o.name)) {
        if let Some(node) = pin.node.id() {
            let net = nets.index(node);
            nets.all[net].pins.push(Pin {
                name: object.name.clone(),
                side: look.sides.get(&object.name).copied(),
                node,
            });
        }
    }
    let mut left_out = Vec::new();
    let mut elements = Vec::new();
    let by_id: HashMap<ObjectId, &Drawn> = repeats.iter().map(|d| (d.repeat.id, d)).collect();
    for (nth, object) in circuit.drawn().objects.iter().enumerate() {
        let repeat = object.within.and_then(|w| by_id.get(&w));
        let whole = [vec![0]];
        let (at, groups) = match repeat {
            Some(d) => (d.repeat.at, d.groups.as_slice()),
            None => (nth, &whole[..]),
        };
        let mut own: Vec<&Object> = Vec::new();
        for (nth_group, group) in groups.iter().enumerate() {
            let channels = group.iter();
            let channels =
                channels.filter_map(|c| gatherer.flat.get(&in_channel(object.id, *c)).copied());
            let channels: Vec<&Object> = channels.collect();
            // One channel has the names of its own nodes, several have those of the repeat
            let said = match channels.as_slice() {
                [one] => *one,
                _ => object,
            };
            let key = (at, nth_group, nth);
            let mut drawn = element(circuit, said, &channels, key, &mut nets);
            if let Some(drawn) = &mut drawn
                && groups.len() > 1
                && channels.len() > 1
            {
                drawn
                    .names
                    .insert(0, format!("{} channels", channels.len()));
            }
            elements.extend(drawn);
            own.extend(channels);
        }
        let is_lost = object.body.class() == Class::Device as u16
            && !own.is_empty()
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
    let whole = repeats.iter().filter(|d| d.repeat.times == 1);
    for (name, list) in whole.flat_map(|d| &d.merged).filter(|(_, l)| varies(l)) {
        if let Some(net) = list.first().and_then(|n| nets.find(*n)) {
            let net = &mut nets.all[net];
            // A node inside has no pins to name: the first channel's own name would say that it is alone
            if net.pins.is_empty() && !net.label.is_empty() {
                net.label.clone_from(name);
            }
            net.short = Some(name.clone());
        }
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

/// Finds the supplies and the grounds: by their names, and a supply also by what the circuit says of it. The side of a
/// pin says nothing of it. A node that a contact joins with another one is a way through the chip and has lines,
/// whatever its name: the input of a load switch.
fn roles(circuit: &PartCircuit, elements: &[Element], nets: &mut Nets) {
    let mut supplied: BTreeSet<usize> = BTreeSet::new();
    for object in &circuit.flat().objects {
        let own = supplies(object);
        supplied.extend(own.into_iter().filter_map(|n| nets.find(n)));
    }
    let signs: Vec<Option<Role>> = nets
        .all
        .iter()
        .map(|net| match net.pins.is_empty() {
            true => sign_of(circuit.name_of(&Ref::Id(net.node))),
            false => sign_of_all(net.pins.iter().map(|p| p.name.as_str())),
        })
        .collect();
    let is_below = |net: usize| signs[net].is_some_and(Role::is_below);
    let mut through: BTreeSet<usize> = BTreeSet::new();
    for element in elements {
        if let (Symbol::Contact(_), Some((a, b))) = (element.symbol, element.pair())
            && !is_below(a)
            && !is_below(b)
        {
            through.extend([a, b]);
        }
        let driven = element.ends.iter().filter(|e| e.is_output);
        through.extend(driven.map(|e| e.net));
    }
    for (i, net) in nets.all.iter_mut().enumerate() {
        let is_free = !through.contains(&i);
        net.role = match signs[i] {
            Some(below) if below.is_below() => below,
            Some(supply) if is_free => supply,
            None if is_free && supplied.contains(&i) => Role::Supply,
            _ => Role::Signal,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_name_that_is_a_supply_or_a_ground_has_a_sign() {
        let all: [(Option<Role>, &[&str]); 4] = [
            (
                Some(Role::Ground),
                &["GND", "AGND", "PGND1", "GND_2", "GNDA", "VSS", "EP/GND"],
            ),
            (Some(Role::Negative), &["VEE", "V-", "Vcc-"]),
            (
                Some(Role::Supply),
                &[
                    "VCC", "VCCA", "VCC5V", "VDD3.3", "VDDIO", "AVDD", "VCC_5V", "VPWR", "V+",
                ],
            ),
            (
                None,
                &[
                    "VCC_EN", "GND_DET", "IdGndDrv", "NOGND", "EN", "IN-", "D0+", "-",
                ],
            ),
        ];
        for (sign, names) in all {
            for name in names {
                assert_eq!(sign_of(name), sign, "{name}");
            }
        }
        assert_eq!(sign_of_all(["EP", "GND"].into_iter()), Some(Role::Ground));
    }
}
