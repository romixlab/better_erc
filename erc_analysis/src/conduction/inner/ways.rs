//! Links joined to ways: every path from pin to pin through inner nodes is one edge.

use super::elements::Link;
use super::{ElementRef, InnerEdge, Kind, Seen, Stop, Way, When};
use circuit_model::id::ObjectId;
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
    at: BTreeMap<ObjectId, Vec<&'l Link>>,
}

impl<'l> Reach<'l> {
    pub fn new(links: &'l [Link]) -> Reach<'l> {
        let mut at: BTreeMap<ObjectId, Vec<&Link>> = BTreeMap::new();
        for link in links {
            at.entry(link.a).or_default().push(link);
            at.entry(link.b).or_default().push(link);
        }
        Reach { at }
    }

    fn at(&self, node: ObjectId) -> &[&'l Link] {
        self.at.get(&node).map_or(&[], Vec::as_slice)
    }

    /// `nodes` and what links join to them, up to the nodes of `outer`
    pub fn from(&self, nodes: &[ObjectId], outer: &BTreeSet<ObjectId>) -> BTreeSet<ObjectId> {
        let mut out = BTreeSet::new();
        let mut open = nodes.to_vec();
        while let Some(node) = open.pop() {
            if out.insert(node) && !outer.contains(&node) {
                open.extend(self.at(node).iter().map(|l| far(l, node)));
            }
        }
        out
    }
}

fn far(link: &Link, node: ObjectId) -> ObjectId {
    if link.a == node { link.b } else { link.a }
}

/// Every way between two nodes with pins. Ways side by side of one kind and direction are one that conducts when any
/// does. A path that is too long, or one of too many, is a stop.
pub(super) fn ways(seen: &Seen, links: &[Link], stops: &mut Vec<Stop>) -> Vec<Way> {
    let reach = Reach::new(links);
    let mut out: Vec<Way> = Vec::new();
    let mut steps = 0;
    for (i, start) in seen.order.iter().enumerate() {
        let mut open: Vec<(ObjectId, Vec<&Link>)> = vec![(*start, Vec::new())];
        while let Some((node, path)) = open.pop() {
            if node != *start && seen.outer.contains(&node) {
                // Each path is found from both ends, and kept from the first
                if seen.order[i + 1..].contains(&node)
                    && let Some(way) = join(*start, node, &path)
                {
                    add(&mut out, way);
                }
                continue;
            }
            steps += 1;
            if path.len() == ELEMENTS_MAX || steps > STEPS_MAX || out.len() > WAYS_MAX {
                let last = path.last().or(reach.at(node).first());
                let element = last.and_then(|l| l.edge.elements.first());
                stops.extend(element.map(|element| Stop {
                    element: element.clone(),
                    why: "the ways through it are too long or too many to follow".to_owned(),
                    nodes: vec![*start, node],
                }));
                if path.len() == ELEMENTS_MAX {
                    continue;
                }
                return out;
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

/// The links of a path as one edge; `None` when diodes against each other block it
fn join(start: ObjectId, end: ObjectId, path: &[&Link]) -> Option<Way> {
    let mut forward = None;
    let mut node = start;
    for link in path {
        if matches!(link.edge.kind, Kind::Diode | Kind::Clamp) {
            let along = link.a == node;
            if forward.is_some_and(|f| f != along) {
                return None;
            }
            forward = Some(along);
        }
        node = far(link, node);
    }
    let has = |kind| path.iter().any(|l| l.edge.kind == kind);
    let kind = match () {
        () if has(Kind::Clamp) => Kind::Clamp,
        () if has(Kind::Diode) => Kind::Diode,
        () if has(Kind::Contact) => Kind::Contact,
        () => Kind::Resistor,
    };
    let edges = || path.iter().map(|l| &l.edge);
    let mut elements: Vec<ElementRef> = edges().flat_map(|e| e.elements.clone()).collect();
    let (mut a, mut b) = (start, end);
    // The order of the circuit where nothing sets the direction: one element keeps its own
    let is_backwards = match (forward, path) {
        (Some(along), _) => !along,
        (None, [only]) => only.a != start,
        (None, _) => false,
    };
    if is_backwards {
        std::mem::swap(&mut a, &mut b);
        elements.reverse();
    }
    // A limit of one element is one of the way
    let edge = InnerEdge {
        kind,
        when: When::all(edges().map(|e| e.when.clone())),
        ohms: sum(edges().map(|e| e.ohms.as_ref()), kind),
        volts: edges().find_map(|e| e.volts.clone()),
        passes_up_to: edges().find_map(|e| e.passes_up_to),
        opens_above: edges().find_map(|e| e.opens_above.clone()),
        elements,
    };
    Some(Way { a, b, edge })
}

/// The resistance of a series, where each element has one; that of a diode is its voltage, not ohms
fn sum<'f>(parts: impl Iterator<Item = Option<&'f Figure>>, kind: Kind) -> Option<Figure> {
    if matches!(kind, Kind::Diode | Kind::Clamp) {
        return None;
    }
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

/// Adds a way, or lays it beside one of its kind and direction
fn add(out: &mut Vec<Way>, way: Way) {
    let is_directed = matches!(way.edge.kind, Kind::Diode | Kind::Clamp);
    let same = out.iter_mut().find(|w| {
        let ends = (w.a, w.b) == (way.a, way.b) || (!is_directed && (w.a, w.b) == (way.b, way.a));
        w.edge.kind == way.edge.kind && ends
    });
    let Some(same) = same else {
        return out.push(way);
    };
    let (edge, more) = (&mut same.edge, way.edge);
    let when = std::mem::replace(&mut edge.when, When::Always);
    edge.when = When::any([when, more.when]);
    if edge.ohms != more.ohms {
        edge.ohms = None;
    }
    for element in more.elements {
        if !edge.elements.contains(&element) {
            edge.elements.push(element);
        }
    }
}
