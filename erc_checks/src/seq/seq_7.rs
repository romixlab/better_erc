//! `SEQ-7` Supply order of a multi-rail part not enforced

use super::seq_13::breaks;
use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::pins::named_pins;
use erc_analysis::power_states::{Control, Feed, OffWhile};
use erc_analysis::power_tree::Converter;
use erc_analysis::value::format_si;
use erc_model::part_data::{SupplyLevel, SupplyOrder, SupplyRelation};
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

pub struct Seq7;

static META: CheckMeta = CheckMeta {
    id: "SEQ-7",
    category: "SEQ",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// Most pin names a message gives for one supply
const NAMED_MAX: usize = 3;

/// A supply of the part: the nets of one rail, and the part's pins on them
pub(super) struct Supply {
    pub net: NetId,
    pub rail: BTreeSet<NetId>,
    pub pins: Vec<PinId>,
}

/// What breaks the order of two supplies
enum Broken {
    /// The first one is made from the other or enabled by it
    Reversed,
    /// The first one can be off while the other is on
    Off(Box<Fact<OffWhile>>),
    /// Two converters that start by themselves
    Free([PartId; 2]),
}

impl Check for Seq7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each pair of supplies that the part data of a part puts in order, one finding per pair of rails: the first comes
    /// up after the other, can be off while the other is on, or both start by themselves. Quiet when a pin of another
    /// part decides about one of them, which firmware or a sequencer may do in the right order. After them each pair of
    /// supplies that have to rise together and do not.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let Some(entry) = cx.part_data().get(part) else {
                continue;
            };
            for order in &entry.data.supply_order {
                let then = supplies(cx, part, &order.then);
                for first in supplies(cx, part, &order.first) {
                    out.extend(
                        then.iter()
                            .filter_map(|then| judge(cx, part, order, &first, then)),
                    );
                }
            }
            out.extend(per_pair(cx, part, &entry.data.supply_relation, &apart));
        }
        out
    }
}

/// The rails that the named pins are on
pub(super) fn supplies(cx: &Ctx, part: PartId, names: &[String]) -> Vec<Supply> {
    let b = cx.board();
    let mut by_net: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
    // By one name at a time: the pins of all of them would be those of the best match alone
    for name in names {
        for pin in named_pins(cx.view(), part, std::slice::from_ref(name)) {
            if let Some(net) = b.pin(pin).net.filter(|net| cx.power().is_rail(*net)) {
                by_net.entry(net).or_default().push(pin);
            }
        }
    }
    let mut out: Vec<Supply> = Vec::new();
    for (net, pins) in by_net {
        if let Some(known) = out.iter_mut().find(|s| s.rail.contains(&net)) {
            known.pins.extend(pins);
        } else {
            out.push(Supply {
                net,
                rail: joined(cx, net),
                pins,
            });
        }
    }
    out
}

/// The nets one with a rail through parts that switch nothing
pub(super) fn joined(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let passes = |l: &Link| match l.kind {
        LinkKind::Ferrite | LinkKind::Fuse | LinkKind::Inductor => true,
        _ => l.transparent(),
    };
    cx.feeds().region([net], &passes).into_keys().collect()
}

fn judge(
    cx: &Ctx,
    part: PartId,
    order: &SupplyOrder,
    first: &Supply,
    then: &Supply,
) -> Option<Finding> {
    let states = cx.power_states();
    if first.rail.contains(&then.net)
        || !states.has_origin(first.net)
        || !states.has_origin(then.net)
        || waits(cx, then.net, &first.rail, &mut BTreeSet::new()) == Some(true)
    {
        return None;
    }
    let off = states
        .off_while(first.net, then.net)
        .filter(|why| !why.source.is_estimate());
    let broken = if waits(cx, first.net, &then.rail, &mut BTreeSet::new()) == Some(true) {
        Broken::Reversed
    } else if let Some(why) = off {
        Broken::Off(Box::new(why))
    } else {
        Broken::Free(free(cx, first, then)?)
    };
    Some(finding(cx, part, order, first, then, &broken))
}

/// Whether a net comes up only once one of `rail` has: every feed that brings it up comes from there or is enabled
/// from there. `None` when nothing new brings it up, for a net that was passed before.
pub(super) fn waits(
    cx: &Ctx,
    net: NetId,
    rail: &BTreeSet<NetId>,
    seen: &mut BTreeSet<NetId>,
) -> Option<bool> {
    if rail.contains(&net) {
        return Some(true);
    }
    if !seen.insert(net) {
        return None;
    }
    let states = cx.power_states();
    if states.sources.iter().any(|s| s.nets.contains(&net)) {
        return Some(false);
    }
    let mut answer = None;
    for feed in states.feeds.iter().filter(|f| f.to == net) {
        let enabled = match &feed.control.value {
            Control::Rails {
                rails,
                inverted: false,
            } => rails
                .iter()
                .any(|r| waits(cx, *r, rail, &mut seen.clone()) == Some(true)),
            _ => false,
        };
        if enabled {
            answer = Some(true);
            continue;
        }
        match waits(cx, feed.from, rail, seen) {
            Some(false) => return Some(false),
            Some(true) => answer = Some(true),
            None => {}
        }
    }
    answer
}

/// The converters of two supplies that start by themselves, each as soon as its input is up. `None` when something else
/// may put them in order: a pin that switches one of the supplies, a capacitor that delays an enable, or one part that
/// makes both.
fn free(cx: &Ctx, first: &Supply, then: &Supply) -> Option<[PartId; 2]> {
    let makers = [maker(cx, first)?, maker(cx, then)?];
    let settled = [first, then].iter().all(|s| starts_by_itself(cx, s.net));
    let delayed = makers.iter().any(|c| delayed(cx, c));
    let parts = makers.map(|c| c.part);
    (parts[0] != parts[1] && settled && !delayed).then_some(parts)
}

fn maker<'c>(cx: &'c Ctx, supply: &Supply) -> Option<&'c Converter> {
    let mut nets = supply.rail.iter();
    nets.find_map(|net| cx.power_tree().made_by(*net))
}

/// Whether every feed behind a net is on by itself or by a rail
pub(super) fn starts_by_itself(cx: &Ctx, net: NetId) -> bool {
    let mut seen = BTreeSet::from([net]);
    let mut open = vec![net];
    while let Some(net) = open.pop() {
        let feeds: Vec<&Feed> = cx
            .power_states()
            .feeds
            .iter()
            .filter(|f| f.to == net)
            .collect();
        for feed in feeds {
            let rails: Vec<NetId> = match &feed.control.value {
                _ if feed.control.source.is_estimate() => return false,
                Control::Always => Vec::new(),
                Control::Rails {
                    rails,
                    inverted: false,
                } => rails.iter().copied().collect(),
                _ => return false,
            };
            open.extend(
                rails
                    .into_iter()
                    .chain([feed.from])
                    .filter(|n| seen.insert(*n)),
            );
        }
    }
    true
}

/// Whether a capacitor is on the enable of a converter
pub(super) fn delayed(cx: &Ctx, c: &Converter) -> bool {
    let net = c.enable.and_then(|pin| cx.board().pin(pin).net);
    net.is_some_and(|net| {
        !cx.power().is_rail(net)
            && cx
                .conduction()
                .edges_at(net)
                .any(|e| cx.classes().get(e.part).is_capacitor())
    })
}

/// What `judge` finds on a relation between two supplies of a part
type Judge = dyn Fn(&Ctx, PartId, &SupplyRelation, &Supply, &Supply) -> Option<Finding>;

/// The findings of `judge` on the supplies that `relations` name, one per pair of rails
pub(super) fn per_pair(
    cx: &Ctx,
    part: PartId,
    relations: &[SupplyRelation],
    judge: &Judge,
) -> Vec<Finding> {
    let mut out: BTreeMap<[NetId; 2], Finding> = BTreeMap::new();
    for relation in relations {
        let others = supplies(cx, part, &relation.to);
        for supply in supplies(cx, part, &relation.pins) {
            for other in &others {
                let mut pair = [supply.net, other.net];
                pair.sort_unstable();
                if let Entry::Vacant(free) = out.entry(pair)
                    && let Some(finding) = judge(cx, part, relation, &supply, other)
                {
                    free.insert(finding);
                }
            }
        }
    }
    out.into_values().collect()
}

/// The finding on two supplies that have to be equal while they rise too, and that separate sources bring up. Rails
/// further apart than the relation allows are `SEQ-13`'s.
fn apart(
    cx: &Ctx,
    part: PartId,
    relation: &SupplyRelation,
    one: &Supply,
    other: &Supply,
) -> Option<Finding> {
    let b = cx.board();
    let states = cx.power_states();
    if !relation.ramp
        || relation.level != SupplyLevel::Equal
        || one.rail.contains(&other.net)
        || !states.has_origin(one.net)
        || !states.has_origin(other.net)
        || breaks(cx, relation, one, other)?
    {
        return None;
    }
    let name = |s: &Supply| b.net(s.net).name.as_str();
    let after = |a: &Supply, c: &Supply| {
        waits(cx, a.net, &c.rail, &mut BTreeSet::new()) == Some(true)
    };
    let off = |a: &Supply, c: &Supply| {
        let why = states.off_while(a.net, c.net)?;
        let text = format!(
            "{} is off when {}, while {} is on",
            name(a),
            why.value.reason(b),
            name(c)
        );
        (!why.source.is_estimate()).then_some((text, why))
    };
    let mut switched: Option<Fact<OffWhile>> = None;
    let mut makers: Vec<PartId> = Vec::new();
    let what = if after(one, other) {
        format!("{} comes up only after {}", name(one), name(other))
    } else if after(other, one) {
        format!("{} comes up only after {}", name(other), name(one))
    } else if let Some((text, why)) = off(one, other).or_else(|| off(other, one)) {
        switched = Some(why);
        text
    } else {
        makers.extend(free(cx, one, other)?);
        format!(
            "{} and {} start by themselves, each at its own time",
            b.part(makers[0]).designator,
            b.part(makers[1]).designator
        )
    };
    let limit = relation
        .within
        .map(|v| format!(" within {}", format_si(v, Unit::Volt)))
        .unwrap_or_default();
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets([one.net, other.net])
        .related_pins(one.pins.iter().chain(&other.pins).copied())
        .related_parts(makers);
    if let Some(why) = &switched {
        f = f
            .related_parts(why.value.parts(b))
            .related_pins(why.value.pins())
            .while_off(&why.value);
    }
    Some(
        f.message(format!(
            "{} needs {} and {} equal{limit} also while they rise and fall, but {what}",
            b.part(part).designator,
            describe(cx, one),
            describe(cx, other),
        ))
        .fact(
            "supplies that rise together",
            format!(
                "{} with {}",
                first_of(&relation.pins, NAMED_MAX),
                first_of(&relation.to, NAMED_MAX)
            ),
            Provenance::Datasheet {
                doc: relation.doc.clone(),
            },
        )
        .input("together", what)
        .fix("both supplies from one rail, the analog one behind a ferrite bead if it needs a filter")
        .build(),
    )
}

/// `VDDA (+1V8)`: the names of the part's pins on a supply, and its rail
pub(super) fn describe(cx: &Ctx, supply: &Supply) -> String {
    let b = cx.board();
    let mut names: Vec<&str> = Vec::new();
    for pin in &supply.pins {
        let name = b.pin(*pin).name.as_str();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    format!(
        "{} ({})",
        first_of(&names, NAMED_MAX),
        b.net(supply.net).name
    )
}

fn finding(
    cx: &Ctx,
    part: PartId,
    order: &SupplyOrder,
    first: &Supply,
    then: &Supply,
    broken: &Broken,
) -> Finding {
    let b = cx.board();
    let (early, late) = (&b.net(first.net).name, &b.net(then.net).name);
    let f = cx
        .finding(&META)
        .part(part)
        .nets([first.net, then.net])
        .related_pins(first.pins.iter().chain(&then.pins).copied());
    let (f, what) = match broken {
        Broken::Reversed => (f, format!("{early} comes up only after {late}")),
        Broken::Off(why) => (
            f.related_parts(why.value.parts(b))
                .related_pins(why.value.pins())
                .while_off(&why.value)
                .fact(
                    format!("{early} off while {late} is on"),
                    &why.value.state,
                    why.source.clone(),
                ),
            format!(
                "{early} is off when {}, while {late} is on",
                why.value.reason(b)
            ),
        ),
        Broken::Free(makers) => (
            f.related_parts(*makers),
            format!(
                "{} and {} start by themselves, in any order",
                b.part(makers[0]).designator,
                b.part(makers[1]).designator
            ),
        ),
    };
    f.message(format!(
        "{} needs {} up before {}, but {what}",
        b.part(part).designator,
        describe(cx, first),
        describe(cx, then),
    ))
    .fact(
        "supply order",
        format!(
            "{} before {}",
            first_of(&order.first, NAMED_MAX),
            first_of(&order.then, NAMED_MAX)
        ),
        Provenance::Datasheet {
            doc: order.doc.clone(),
        },
    )
    .input("order", what)
    .fix("the enable of the later supply from the power-good output or the rail of the earlier one, a sequencer, or a load switch for the later supply")
    .build()
}

inventory::submit!(Registered(&Seq7));

#[cfg(test)]
mod tests {
    #[test]
    fn ordered_supplies() {
        // U1 needs its 1.8 V first and gets it from the 3.3 V of its other pin; U2 has two regulators that start by
        // themselves; the first supply of U3 is switched by U20 while the other is always on. Right: U4 (both pins on
        // one rail), U5 (the later supply made from the first), U6 (the later one enabled by the first), U7 (the later
        // one switched by U20), U8 (the later one delayed by a capacitor)
        let found = crate::testing::fingerprints(&super::Seq7, "seq-7_supply_order");
        assert_eq!(
            found,
            [
                "SEQ-7:net +1V2_B|net +3V3_B|part U2",
                "SEQ-7:net +1V8_A|net +3V3|part U1",
                "SEQ-7:net +1V8_C|net +3V3|part U3",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn supplies_that_rise_together() {
        // U1 has two regulators for its digital and analog supply, U2 a load switch for the analog one that a
        // controller drives. Right: U3 (a bead between the two), U4 (an analog supply at another level, which SEQ-13
        // reports)
        let found = crate::testing::fingerprints(&super::Seq7, "seq-7_rise_together");
        assert_eq!(
            found,
            [
                "SEQ-7:net +3V3_A|net +3V3_AA|part U1",
                "SEQ-7:net +3V3_B|net +3V3_BA|part U2",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn supplies_that_differ_within_the_limit() {
        // The analog supply of U1 is 50 mV below the digital one, and the datasheet allows 300 mV
        let text = "[nets.\"+3V3_AA\"]\nvoltage = 3.25\n";
        let file = crate::project_file::ProjectFile::parse("t.berc.toml", text).unwrap();
        let opts = crate::RunOptions {
            config: file.config,
            ..crate::RunOptions::default()
        };
        let found =
            crate::testing::fingerprints_with(&super::Seq7, "seq-7_rise_together", &opts);
        assert!(
            found.contains(&"SEQ-7:net +3V3_A|net +3V3_AA|part U1".to_owned()),
            "{found:?}"
        );
    }
}
