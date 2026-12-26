//! The lines of the picture: a harness each, and between two boxes of which one is a folded sheet, those of a kind
//! together.

use crate::sheets::{Folds, Place};
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{Harness, HarnessFlow, HarnessKind};
use std::collections::{BTreeMap, BTreeSet};

/// The least signals with which harnesses of little weight, joined to one line, are drawn with the others
const JOINED_SIGNALS_MIN: usize = 4;

/// The most interfaces a joined line names one by one; more are counted
const NAMES_MAX: usize = 2;

/// One or more harnesses of a kind between the same two boxes
#[derive(Debug)]
pub(crate) struct Line<'a> {
    pub a: Place<'a>,
    pub b: Place<'a>,
    pub kind: HarnessKind,
    pub flow: HarnessFlow,
    /// At least one
    pub harnesses: Vec<&'a Harness>,
}

/// The lines for `harnesses`; one between two blocks of the same folded sheet has none
pub(crate) fn lines<'a>(
    harnesses: impl Iterator<Item = &'a Harness>,
    folds: &Folds<'a>,
) -> Vec<Line<'a>> {
    let mut out: Vec<Line<'a>> = Vec::new();
    let mut joined: BTreeMap<(Place<'a>, Place<'a>, HarnessKind), usize> = BTreeMap::new();
    for harness in harnesses {
        let (a, b) = (folds.place(&harness.a), folds.place(&harness.b));
        if a == b {
            continue;
        }
        let mut line = Line {
            a,
            b,
            kind: harness.kind,
            flow: harness.flow,
            harnesses: vec![harness],
        };
        if let (Place::Block(_), Place::Block(_)) = (a, b) {
            out.push(line);
            continue;
        }
        if a > b {
            std::mem::swap(&mut line.a, &mut line.b);
            line.flow = turned(line.flow);
        }
        let at = *joined
            .entry((line.a, line.b, line.kind))
            .or_insert(out.len());
        match out.get_mut(at) {
            Some(first) => {
                first.flow = together(first.flow, line.flow);
                first.harnesses.push(harness);
            }
            None => out.push(line),
        }
    }
    out
}

fn turned(flow: HarnessFlow) -> HarnessFlow {
    match flow {
        HarnessFlow::AToB => HarnessFlow::BToA,
        HarnessFlow::BToA => HarnessFlow::AToB,
        HarnessFlow::Unknown | HarnessFlow::Both => flow,
    }
}

/// The flow of two harnesses side by side; one that is not known does not count
fn together(x: HarnessFlow, y: HarnessFlow) -> HarnessFlow {
    match (x, y) {
        (HarnessFlow::Unknown, known) | (known, HarnessFlow::Unknown) => known,
        _ if x == y => x,
        _ => HarnessFlow::Both,
    }
}

impl Line<'_> {
    /// How many signals it carries, a net to several blocks counted once; for supplies, how many of them
    pub fn count(&self) -> usize {
        if let [one] = self.harnesses[..] {
            return one.count();
        }
        let lines = || self.harnesses.iter().flat_map(|h| &h.lines);
        let mut signals: BTreeSet<&[ItemRef]> = BTreeSet::new();
        for harness in &self.harnesses {
            // A pair is one signal, by the first net of its two halves
            let mut pairs: BTreeMap<&str, &[ItemRef]> = BTreeMap::new();
            for line in harness.lines.iter().filter(|l| !l.carries.is_power()) {
                let net = &line.members[..];
                match &line.pair {
                    Some(pair) => {
                        let first = pairs.entry(pair).or_insert(net);
                        *first = net.min(first);
                    }
                    None => {
                        signals.insert(net);
                    }
                }
            }
            signals.extend(pairs.into_values());
        }
        match signals.len() {
            0 => {
                let all: BTreeSet<&[ItemRef]> = lines().map(|l| &l.members[..]).collect();
                all.len()
            }
            count => count,
        }
    }

    pub fn name(&self) -> String {
        match (&self.harnesses[..], self.kind) {
            ([one], _) => one.name.clone(),
            // One net to several blocks of the sheet
            ([first, ..], HarnessKind::Signals | HarnessKind::Supply) if self.count() == 1 => {
                first.name.clone()
            }
            (_, HarnessKind::Signals) => format!("{} signals", self.count()),
            (_, HarnessKind::Supply) => format!("{} supplies", self.count()),
            (several, kind) => {
                // One bus to three blocks of the sheet is one bus
                let names: BTreeSet<&str> = several.iter().map(|h| h.name.as_str()).collect();
                if names.len() > NAMES_MAX {
                    return format!("{} x {}", names.len(), kind.name());
                }
                names.into_iter().collect::<Vec<_>>().join(", ")
            }
        }
    }

    /// Whether it waits until one of its boxes is selected. Many single signals together have weight.
    pub fn is_minor(&self) -> bool {
        let is_joined = self.harnesses.len() > 1;
        self.harnesses.iter().all(|h| h.is_minor)
            && !(is_joined && self.count() >= JOINED_SIGNALS_MIN)
    }

    /// Every net it carries: what a click on it selects
    pub fn items(&self) -> Vec<ItemRef> {
        let items: BTreeSet<ItemRef> = self.harnesses.iter().flat_map(|h| h.items()).collect();
        items.into_iter().collect()
    }
}
