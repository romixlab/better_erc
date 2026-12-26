//! Links joined to ways: every path from pin to pin through inner nodes is one edge.

use super::{ElementRef, InnerEdge, Kind, OpensAbove, Role, Seen, Stop, Way, When};
use circuit_model::id::ObjectId;
use erc_model::PinId;
use erc_model::part_data::Figure;
use std::collections::{BTreeMap, BTreeSet};

/// The most elements in series on a way
const ELEMENTS_MAX: usize = 8;

/// The most ways of a part
const WAYS_MAX: usize = 512;

/// The most steps a search takes: a mesh of inner nodes has more paths than anybody reads
const STEPS_MAX: usize = 20_000;

/// The links at each node
pub(super) struct Reach<'l> {
    at: BTreeMap<ObjectId, Vec<&'l Way>>,
}

impl<'l> Reach<'l> {
    pub fn new(links: &'l [Way]) -> Reach<'l> {
        let mut at: BTreeMap<ObjectId, Vec<&Way>> = BTreeMap::new();
        for link in links {
            at.entry(link.a).or_default().push(link);
            at.entry(link.b).or_default().push(link);
        }
        Reach { at }
    }

    fn at(&self, node: ObjectId) -> &[&'l Way] {
        self.at.get(&node).map_or(&[], Vec::as_slice)
    }

    /// `nodes` and what links join to them, up to the nodes of `outer`
    pub fn from(&self, nodes: &[ObjectId], outer: &BTreeSet<ObjectId>) -> BTreeSet<ObjectId> {
        let mut out = BTreeSet::new();
        let mut open = nodes.to_vec();
        while let Some(node) = open.pop() {
            if out.insert(node) && !outer.contains(&node) {
                // No current goes through a buffer
                let joining = self.at(node).iter();
                let joining = joining.filter(|l| !matches!(l.edge.kind, Kind::Buffer { .. }));
                open.extend(joining.map(|l| far(l, node)));
            }
        }
        out
    }
}

fn far(link: &Way, node: ObjectId) -> ObjectId {
    if link.a == node { link.b } else { link.a }
}

/// Every way between two nodes with pins. Ways side by side of one kind and direction are one that conducts when any
/// does. A path that is too long is a stop. Where there are too many, the search ends with one stop for all nodes it has
/// not searched to their end.
pub(super) fn ways(seen: &Seen, links: &[Way], stops: &mut Vec<Stop>) -> Vec<Way> {
    let reach = Reach::new(links);
    let mut out: Vec<Way> = Vec::new();
    let mut steps = 0;
    for (i, start) in seen.order.iter().enumerate() {
        let mut open: Vec<(ObjectId, Vec<&Way>)> = vec![(*start, Vec::new())];
        while let Some((node, path)) = open.pop() {
            if node != *start && seen.outer.contains(&node) {
                // Each path is found from both ends, and kept from the first
                if seen.order[i + 1..].contains(&node) {
                    match join(*start, node, &path) {
                        Joined::Way(way) => add(&mut out, *start, way),
                        Joined::Stop(stop) => stops.push(stop),
                        Joined::Nothing => {}
                    }
                }
                continue;
            }
            steps += 1;
            if steps > STEPS_MAX || out.len() > WAYS_MAX {
                let left = seen.order[i..].iter().copied();
                stops.extend(unsearched(&reach, left, path.last().copied()));
                return out;
            }
            if path.len() == ELEMENTS_MAX {
                let element = path.last().and_then(|l| l.edge.elements.first());
                stops.extend(element.map(|element| Stop {
                    element: element.clone(),
                    why: "the ways through it are too long to follow".to_owned(),
                    nodes: vec![*start, node],
                }));
                continue;
            }
            for link in reach.at(node) {
                let next = far(link, node);
                let is_passed = next == *start || path.iter().any(|l| l.a == next || l.b == next);
                // The first link of a path starts at `start`, which no later one may meet again
                if !is_passed {
                    let mut path = path.clone();
                    path.push(link);
                    open.push((next, path));
                }
            }
        }
    }
    out
}

/// The stop of a search that ended early, at the link `last`: whether any two of the nodes `left` conduct is not known.
/// A node without links joins nothing, searched or not.
fn unsearched(
    reach: &Reach,
    left: impl Iterator<Item = ObjectId>,
    last: Option<&Way>,
) -> Option<Stop> {
    let nodes: Vec<ObjectId> = left.filter(|node| !reach.at(*node).is_empty()).collect();
    let first = nodes.first().and_then(|node| reach.at(*node).first());
    let element = last.or(first.copied())?.edge.elements.first()?;
    Some(Stop {
        element: element.clone(),
        why: "the part has too many ways to follow them all".to_owned(),
        nodes,
    })
}

/// What the links of a path are together
enum Joined {
    Way(Way),
    /// Diodes or buffers against each other, or a gate and its own supply: nothing passes at any voltage
    Nothing,
    Stop(Stop),
}

/// Which links of a path have a direction, and which way
#[derive(Default)]
struct Directions {
    /// From the start of the path, and from its end
    diodes: [bool; 2],
    clamps: [bool; 2],
    buffers: [bool; 2],
}

impl Directions {
    fn of(start: ObjectId, path: &[&Way]) -> Directions {
        let mut out = Directions::default();
        let mut node = start;
        for link in path {
            let way = usize::from(link.a != node);
            match link.edge.kind {
                Kind::Diode => out.diodes[way] = true,
                Kind::Clamp => out.clamps[way] = true,
                Kind::Buffer { .. } => out.buffers[way] = true,
                Kind::Contact | Kind::Resistor => {}
            }
            node = far(link, node);
        }
        out
    }

    /// What the path is, and whether it goes from its end to its start; `Err` with the reason where no kind of way says
    /// what it does, `None` where nothing passes
    fn kind(&self) -> Result<Option<(Kind, bool)>, &'static str> {
        let is_none = |two: [bool; 2]| two == [false, false];
        if !is_none(self.buffers) {
            // A diode or clamp beside a buffer shapes a signal, and carries no current through it
            let is_one_way = self.buffers != [true, true];
            let is_plain = is_none(self.diodes) && is_none(self.clamps);
            let kind = Kind::Buffer { both_ways: false };
            return Ok((is_one_way && is_plain).then_some((kind, self.buffers[1])));
        }
        match (self.diodes, self.clamps) {
            ([true, true], _) => Ok(None),
            ([false, false], [false, false]) => Ok(Some((Kind::Contact, false))),
            ([false, false], [true, true]) => {
                Err("clamps against each other conduct either way, but only above a voltage")
            }
            ([false, false], [_, is_back]) => Ok(Some((Kind::Clamp, is_back))),
            // The diode blocks the way in which the clamp would break down, so its voltage never counts
            ([_, is_back], clamps) if !clamps[usize::from(!is_back)] => {
                Ok(Some((Kind::Diode, is_back)))
            }
            _ => Err("a clamp against a diode conducts one way, but only above a voltage"),
        }
    }
}

/// The links of a path together
fn join(start: ObjectId, end: ObjectId, path: &[&Way]) -> Joined {
    let has = |kind| path.iter().any(|l| l.edge.kind == kind);
    let (kind, is_against) = match Directions::of(start, path).kind() {
        // With one of its switches open a way is a resistor, and no contact
        Ok(Some((Kind::Contact, _)))
            if !has(Kind::Contact) || path.iter().any(|l| matches!(l.role, Role::Leak)) =>
        {
            (Kind::Resistor, false)
        }
        Ok(Some(found)) => found,
        Ok(None) => return Joined::Nothing,
        Err(why) => {
            let mut clamps = path.iter().filter(|l| l.edge.kind == Kind::Clamp);
            let element = clamps.find_map(|l| l.edge.elements.first());
            return element.map_or(Joined::Nothing, |element| {
                Joined::Stop(Stop {
                    element: element.clone(),
                    why: why.to_owned(),
                    nodes: vec![start, end],
                })
            });
        }
    };
    // A pull-up at the output of a gate leads to the supply of the gate, which is nothing that it drives
    if matches!(kind, Kind::Buffer { .. }) {
        let driven = if is_against { start } else { end };
        let is_own =
            |l: &&Way| matches!(&l.role, Role::Gate(supplies) if supplies.contains(&driven));
        if path.iter().any(is_own) {
            return Joined::Nothing;
        }
    }
    let edges = || path.iter().map(|l| &l.edge);
    let mut elements: Vec<ElementRef> = edges().flat_map(|e| e.elements.clone()).collect();
    let (mut a, mut b) = (start, end);
    // The order of the circuit where nothing sets the direction: one element keeps its own
    let is_backwards = match (kind, path) {
        (Kind::Contact | Kind::Resistor, [only]) => only.a != start,
        _ => is_against,
    };
    if is_backwards {
        std::mem::swap(&mut a, &mut b);
        elements.reverse();
    }
    // Each limit of an element in series is one of the way
    let mut passes_up_to: Vec<PinId> = Vec::new();
    let mut opens_above: Vec<OpensAbove> = Vec::new();
    for edge in edges() {
        union(&mut passes_up_to, &edge.passes_up_to);
        union(&mut opens_above, &edge.opens_above);
    }
    // A diode has a voltage and no ohms. That of a clamp that conducts forward is not its own voltage.
    let volts = match kind {
        Kind::Diode if has(Kind::Clamp) => None,
        Kind::Diode | Kind::Clamp => {
            let own = edges().filter(|e| e.kind == kind);
            sum(own.map(|e| e.volts.as_ref()))
        }
        Kind::Contact | Kind::Resistor | Kind::Buffer { .. } => None,
    };
    let ohms = match kind {
        Kind::Contact | Kind::Resistor => sum(edges().map(|e| e.ohms.as_ref())),
        Kind::Diode | Kind::Clamp | Kind::Buffer { .. } => None,
    };
    let edge = InnerEdge {
        kind,
        when: When::all(edges().map(|e| e.when.clone())),
        ohms,
        volts,
        passes_up_to,
        opens_above,
        has_other_limit: edges().any(|e| e.has_other_limit),
        elements,
    };
    Joined::Way(Way {
        a,
        b,
        edge,
        role: Role::Main,
    })
}

/// The figures of a series together, where each element has one
fn sum<'f>(parts: impl Iterator<Item = Option<&'f Figure>>) -> Option<Figure> {
    let parts: Vec<&Figure> = parts.collect::<Option<_>>()?;
    let first = parts.first()?;
    let total = |of: fn(&Figure) -> Option<f64>| parts.iter().map(|f| of(f)).sum::<Option<f64>>();
    let mut docs: Vec<&str> = parts.iter().map(|f| f.doc.as_str()).collect();
    docs.dedup();
    Some(if parts.len() == 1 {
        (*first).clone()
    } else {
        Figure {
            min: total(|f| f.min),
            typ: total(|f| f.typ),
            max: total(|f| f.max),
            doc: docs.join(", "),
        }
    })
}

pub(super) fn union<T: Clone + PartialEq>(all: &mut Vec<T>, more: &[T]) {
    for one in more {
        if !all.contains(one) {
            all.push(one.clone());
        }
    }
}

/// Keeps what `other` has too; whether one of the two had more
fn keep_common<T: PartialEq>(own: &mut Vec<T>, other: &[T]) -> bool {
    let before = own.len();
    own.retain(|one| other.contains(one));
    own.len() < before || own.len() < other.len()
}

/// Adds a way that the search from `start` found, or lays it beside one of its kind and direction. Two buffers that
/// drive against each other are one channel, whose direction a pin chooses: it begins at `start`. Of two side by side
/// the whole has only the voltages and limits that both have: where one opens, the other may stay closed. It has no
/// resistance, which depends on how many of them conduct, unless one is a short at all times.
pub(super) fn add(out: &mut Vec<Way>, start: ObjectId, mut way: Way) {
    let is_directed = matches!(way.edge.kind, Kind::Diode | Kind::Clamp);
    let is_buffer = |way: &Way| matches!(way.edge.kind, Kind::Buffer { .. });
    let same = out.iter_mut().find(|w| {
        let ends = (w.a, w.b) == (way.a, way.b) || (!is_directed && (w.a, w.b) == (way.b, way.a));
        ends && (w.edge.kind == way.edge.kind || (is_buffer(w) && is_buffer(&way)))
    });
    let Some(same) = same else {
        return out.push(way);
    };
    if is_buffer(&way) && same.a != way.a {
        if same.a != start {
            std::mem::swap(same, &mut way);
        }
        same.edge.kind = Kind::Buffer { both_ways: true };
    }
    let (edge, more) = (&mut same.edge, way.edge);
    let is_short = |edge: &InnerEdge| {
        let ohms = edge.ohms.as_ref().and_then(|ohms| ohms.typ);
        edge.when == When::Always && ohms == Some(0.0)
    };
    if is_short(&more) {
        edge.ohms = more.ohms;
    } else if !is_short(edge) {
        edge.ohms = None;
    }
    let when = std::mem::replace(&mut edge.when, When::Always);
    edge.when = When::any([when, more.when]);
    if edge.volts != more.volts {
        edge.volts = None;
    }
    let passes_differ = keep_common(&mut edge.passes_up_to, &more.passes_up_to);
    let opens_differ = keep_common(&mut edge.opens_above, &more.opens_above);
    edge.has_other_limit |= more.has_other_limit || passes_differ || opens_differ;
    union(&mut edge.elements, &more.elements);
}
