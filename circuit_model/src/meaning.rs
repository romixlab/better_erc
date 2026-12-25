//! Compares circuits by what they are: devices, the nodes they join, and values.
//!
//! Ids, order, drawing, sources of values, device names and the names of inner nodes do not count. Pins count by name,
//! everything else by how it hangs together. Parameters count through the values computed from them, and a repeat counts
//! as its channels.

use crate::circuit::{Circuit, ModelError};
use crate::expr::Expr;
use crate::id::{ObjectId, Ref};
use crate::kinds::*;
use crate::value::*;
use std::collections::{BTreeMap, HashMap};

/// What one circuit has and the other does not, each as a line to read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Differences {
    pub only_left: Vec<String>,
    pub only_right: Vec<String>,
}

impl Differences {
    pub fn is_empty(&self) -> bool {
        self.only_left.is_empty() && self.only_right.is_empty()
    }
}

/// Compares two circuits.
///
/// Two circuits that are the same give no differences. Otherwise the lines name the devices nearest to the difference.
/// Circuits that differ can go unnoticed only where every device
/// has the same neighbours of the same kinds in both, as in two rings of three against one ring of six.
///
/// # Errors
///
/// A repeat that cannot be written out: see [`Circuit::unrolled`].
pub fn differences(left: &Circuit, right: &Circuit) -> Result<Differences, ModelError> {
    let mut left = items(left)?;
    let mut right = items(right)?;
    // Both run as long as the one that needs longer, or their colours would not compare
    let rounds = settle(&mut left.clone()).max(settle(&mut right.clone()));
    // A difference spreads by one device each round: the first round that shows one names the fewest
    for _ in 0..rounds {
        let found = spare(&left, &right);
        if !found.is_empty() {
            return Ok(found);
        }
        left.refine();
        right.refine();
    }
    Ok(spare(&left, &right))
}

/// The items of each side that have no partner of the same colour on the other.
fn spare(left: &Side, right: &Side) -> Differences {
    let mut count: BTreeMap<u64, i64> = BTreeMap::new();
    for i in &left.items {
        *count.entry(left.colour(i)).or_default() += 1;
    }
    for i in &right.items {
        *count.entry(right.colour(i)).or_default() -= 1;
    }
    let lines = |side: &Side, sign: i64| -> Vec<String> {
        let mut count = count.clone();
        let mut out = Vec::new();
        for i in &side.items {
            if let Some(n) = count.get_mut(&side.colour(i)).filter(|n| **n * sign > 0) {
                *n -= sign;
                out.push(i.line.clone());
            }
        }
        out.sort();
        out
    };
    Differences {
        only_left: lines(left, 1),
        only_right: lines(right, -1),
    }
}

/// A pin, a device or a statement about nodes.
#[derive(Clone)]
struct Item {
    id: ObjectId,
    /// Kind and values, without what it joins.
    values: u64,
    joins: Vec<(String, ObjectId)>,
    line: String,
}

#[derive(Clone)]
struct Side {
    items: Vec<Item>,
    colours: HashMap<ObjectId, u64>,
}

fn hash(parts: &[&str]) -> u64 {
    ObjectId::derived(parts).0
}

fn mix(first: u64, mut rest: Vec<u64>) -> u64 {
    rest.sort_unstable();
    let text: Vec<String> = std::iter::once(first)
        .chain(rest)
        .map(|c| c.to_string())
        .collect();
    hash(&text.iter().map(String::as_str).collect::<Vec<_>>())
}

impl Side {
    fn colour(&self, i: &Item) -> u64 {
        let joined = i.joins.iter().map(|(role, to)| {
            mix(
                hash(&[role]),
                vec![self.colours.get(to).copied().unwrap_or(0)],
            )
        });
        mix(i.values, joined.collect())
    }

    /// Every node takes in the colours of the devices at it, every device those of its nodes.
    fn refine(&mut self) {
        let mut at: HashMap<ObjectId, Vec<u64>> = HashMap::new();
        for i in &self.items {
            let colour = self.colour(i);
            at.entry(i.id).or_default().push(colour);
            for (role, to) in &i.joins {
                at.entry(*to)
                    .or_default()
                    .push(mix(hash(&[role]), vec![colour]));
            }
        }
        for (id, seen) in at {
            let old = self.colours.get(&id).copied().unwrap_or(0);
            self.colours.insert(id, mix(old, seen));
        }
    }

    fn kinds(&self) -> usize {
        let mut c: Vec<u64> = self.colours.values().copied().collect();
        c.sort_unstable();
        c.dedup();
        c.len()
    }
}

/// Refines until no node or device is told apart any more, and gives the rounds it took.
fn settle(side: &mut Side) -> usize {
    let mut kinds = 0;
    for round in 1..=side.colours.len() + side.items.len() + 1 {
        side.refine();
        let now = side.kinds();
        if now == kinds {
            return round;
        }
        kinds = now;
    }
    side.items.len() + 1
}

/// Takes sources and names of values away and computes what parameters give.
struct Plain<'a>(&'a dyn Fn(&str) -> Option<f64>);

impl Plain<'_> {
    fn stated(&self, l: &mut Limits) {
        l.doc = None;
        l.from_figure = false;
        if let Some(e) = &mut l.expr {
            self.computed(e);
            if let Expr::Number(n) = e {
                l.typ = Some(*n);
                l.expr = None;
            }
        }
        for v in [&mut l.min, &mut l.typ, &mut l.max].into_iter().flatten() {
            *v = rounded(*v);
        }
    }

    fn computed(&self, e: &mut Expr) {
        e.each(&mut |e| {
            if let Some(n) = e.constant(self.0) {
                *e = Expr::Number(rounded(n));
            }
        });
    }
}

/// Twelve digits: a value computed from parameters may differ from a written one in the last bits.
fn rounded(n: f64) -> f64 {
    format!("{n:.11e}").parse().unwrap_or(n)
}

impl Fields for Plain<'_> {
    fn limits(&mut self, _: &'static str, v: &mut Option<Limits>) {
        if let Some(v) = v {
            self.stated(v);
        }
    }
    fn joins(&mut self, _: &'static str, v: &mut Vec<(String, Ref)>) {
        v.sort();
    }
    fn values(&mut self, _: &'static str, v: &mut Vec<(String, Expr)>) {
        v.iter_mut().for_each(|(_, e)| self.computed(e));
        v.sort_by(|a, b| a.0.cmp(&b.0));
    }
    fn model(&mut self, name: &'static str, v: &mut Option<Model>) {
        if let Some(m) = v {
            m.name.clear();
            self.values(name, &mut m.values);
        }
        if v.as_ref().is_some_and(|m| m.values.is_empty()) {
            *v = None;
        }
    }
    fn wave(&mut self, _: &'static str, v: &mut Wave) {
        v.each(&mut |e| self.computed(e));
    }
    fn control(&mut self, _: &'static str, v: &mut Option<Control>) {
        if let Some(v) = v {
            [&mut v.threshold, &mut v.hysteresis]
                .into_iter()
                .flatten()
                .for_each(|e| self.computed(e));
        }
    }
    fn off(&mut self, _: &'static str, v: &mut Option<Off>) {
        if let Some(Off::DiodeFrom { from_figure, .. }) = v {
            *from_figure = false;
        }
    }
    fn opens_above(&mut self, _: &'static str, v: &mut Option<OpensAbove>) {
        if let Some(v) = v {
            v.doc = None;
            v.volts
                .iter_mut()
                .chain(v.table.iter_mut().map(|p| &mut p.volts))
                .for_each(|l| self.stated(l));
        }
    }
    fn expr(&mut self, _: &'static str, v: &mut Expr) {
        self.computed(v);
    }
}

/// The parameters of a circuit that are numbers, or computed from others that are.
fn parameters(c: &Circuit) -> HashMap<&str, f64> {
    let mut known: HashMap<&str, f64> = HashMap::new();
    let all: Vec<(&str, &Limits)> = c
        .objects
        .iter()
        .filter_map(|o| match &o.body {
            Body::Parameter(p) => p.value.as_ref().map(|v| (o.name.as_str(), &v.limits)),
            _ => None,
        })
        .collect();
    // Each pass finds those whose parts are known; one that needs itself is never found
    loop {
        let before = known.len();
        for (name, l) in &all {
            if known.contains_key(name) {
                continue;
            }
            let value = match &l.expr {
                Some(e) => e.constant(&|n| known.get(n).copied()),
                None => l.typ,
            };
            known.extend(value.map(|v| (*name, v)));
        }
        if known.len() == before {
            return known;
        }
    }
}

fn items(c: &Circuit) -> Result<Side, ModelError> {
    let c = c.unrolled()?;
    let known = parameters(&c);
    let coupled = c
        .objects
        .iter()
        .any(|o| matches!(o.body, Body::Coupling(_)));
    let names: HashMap<ObjectId, &str> =
        c.objects.iter().map(|o| (o.id, o.name.as_str())).collect();
    let mut side = Side {
        items: Vec::new(),
        colours: c.objects.iter().map(|o| (o.id, 0)).collect(),
    };
    for o in &c.objects {
        let mut body = o.body.clone();
        let mut name = "";
        let mut same_ends = false;
        match &mut body {
            Body::Pin(p) => {
                p.number.clear();
                p.direction = None;
                name = &o.name;
            }
            Body::Node(_)
            | Body::Parameter(_)
            | Body::Wire(_)
            | Body::Label(_)
            | Body::Repeat(_) => continue,
            Body::Resistor(_) | Body::Switch(_) | Body::Rest(_) => same_ends = true,
            Body::Capacitor(c) => same_ends = c.initial.is_none(),
            Body::Inductor(l) => same_ends = l.initial.is_none() && !coupled,
            Body::Fet(f) => f.bulk = f.bulk.take().or_else(|| Some(f.source.clone())),
            _ => {}
        }
        body.walk(&mut Plain(&|n| known.get(n).copied()));
        let mut shown = body.clone();
        let mut joins = Vec::new();
        body.refs(&mut |target, r| {
            let role = match target {
                Target::Terminal("a" | "b") if same_ends => "end".to_owned(),
                Target::Terminal("pins") | Target::Mention("expr") => format!("{}", joins.len()),
                Target::Terminal(n) | Target::Mention(n) => n.to_owned(),
                Target::Device => "device".to_owned(),
            };
            joins.extend(r.id().map(|id| (role, id)));
            *r = Ref::Name(String::new());
        });
        shown.refs(&mut |_, r| {
            if let Some(n) = r.id().and_then(|id| names.get(&id)) {
                *r = Ref::Name((*n).to_owned());
            }
        });
        let lost = o.unread.as_ref().map_or("", |u| &u.shown);
        side.items.push(Item {
            id: o.id,
            values: hash(&[body.word(), name, &crate::text::line(body.clone()), lost]),
            joins,
            line: format!("{} {} {}", o.body.word(), o.name, crate::text::line(shown))
                .replace("  ", " "),
        });
    }
    Ok(side)
}
