//! `SEQ-1` Power sequence that causes faults at power on or off

use super::seq_7::{delayed, joined, starts_by_itself, waits};
use crate::meta::*;
use crate::text::{and_list, designators, first_of};
use crate::{Ctx, Finding};
use erc_analysis::power_tree::Converter;
use erc_model::{NetId, PartClass, PartId, PinId, Subject, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Seq1;

static META: CheckMeta = CheckMeta {
    id: "SEQ-1",
    category: "SEQ",
    severity: Severity::Warning,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[],
};

/// Most parts a message names for one pair of supplies
const PARTS_MAX: usize = 4;

/// Two rails, the one first by name first
type Pair = (NetId, NetId);

impl Check for Seq1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One candidate per board: the pairs of supplies that start by themselves in any order, with the parts that take
    /// both. Left out are parts whose data states an order, which `SEQ-7` checks, or that any order will do, and level
    /// translators and isolators, which stand either side first.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut free: BTreeMap<Pair, BTreeSet<PartId>> = BTreeMap::new();
        for (part, rails) in taken(cx) {
            for (i, one) in rails.iter().enumerate() {
                for other in &rails[i + 1..] {
                    if is_free(cx, *one, *other) {
                        free.entry((*one, *other)).or_default().insert(part);
                    }
                }
            }
        }
        if free.is_empty() {
            return Vec::new();
        }
        vec![finding(cx, &free)]
    }
}

/// The parts with two supplies or more whose data states no order, each with its rails by name
fn taken(cx: &Ctx) -> BTreeMap<PartId, Vec<NetId>> {
    let b = cx.board();
    let mut out: BTreeMap<PartId, BTreeSet<NetId>> = BTreeMap::new();
    for (net, pins) in &cx.power_tree().loads {
        let parts: BTreeSet<PartId> = pins.iter().map(|pin: &PinId| b.pin(*pin).part).collect();
        for part in parts.into_iter().filter(|part| is_sensitive(cx, *part)) {
            out.entry(part).or_default().insert(*net);
        }
    }
    let by_name = |nets: BTreeSet<NetId>| {
        let mut nets: Vec<NetId> = nets.into_iter().collect();
        nets.sort_by(|a, c| natural_cmp(&b.net(*a).name, &b.net(*c).name));
        nets
    };
    out.into_iter()
        .filter(|(_, nets)| nets.len() > 1)
        .map(|(part, nets)| (part, by_name(nets)))
        .collect()
}

/// Whether the order of its supplies may matter to a part and nothing says how
fn is_sensitive(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    let data = cx.part_data().get(part);
    cx.fitted(part)
        && class.is_ic()
        && !class.is_translator()
        && class != PartClass::Isolator
        && !class.is_regulator()
        && cx.power_tree().of_part(part).next().is_none()
        && data.is_none_or(|entry| {
            let any = entry.data.any_supply_order.as_ref();
            entry.data.supply_order.is_empty() && !any.is_some_and(|any| any.is)
        })
}

/// Whether two rails come from two converters that start by themselves, neither after the other
fn is_free(cx: &Ctx, one: NetId, other: NetId) -> bool {
    let states = cx.power_states();
    let rails = [joined(cx, one), joined(cx, other)];
    // Two supplies of one source are on in the same states, so the states do not tell which one comes first
    let is_after = |net: NetId, rail: &BTreeSet<NetId>| {
        waits(cx, net, rail, &mut BTreeSet::new()) == Some(true)
    };
    if rails[0].contains(&other)
        || !states.has_origin(one)
        || !states.has_origin(other)
        || is_after(one, &rails[1])
        || is_after(other, &rails[0])
    {
        return false;
    }
    let makers = (maker(cx, &rails[0]), maker(cx, &rails[1]));
    let (Some(a), Some(c)) = makers else {
        return false;
    };
    let is_settled = |net: NetId, by: &Converter| starts_by_itself(cx, net) && !delayed(cx, by);
    a.part != c.part && is_settled(one, a) && is_settled(other, c)
}

/// The converter that makes a rail
fn maker<'c>(cx: &'c Ctx, rail: &BTreeSet<NetId>) -> Option<&'c Converter> {
    rail.iter().find_map(|net| cx.power_tree().made_by(*net))
}

fn finding(cx: &Ctx, free: &BTreeMap<Pair, BTreeSet<PartId>>) -> Finding {
    let b = cx.board();
    let name = |net: NetId| b.net(net).name.as_str();
    let pairs: Vec<String> = free
        .iter()
        .map(|((one, other), parts)| {
            let parts: Vec<&str> = parts
                .iter()
                .map(|part| b.part(*part).designator.as_str())
                .collect();
            format!(
                "{} and {} at {}",
                name(*one),
                name(*other),
                first_of(&parts, PARTS_MAX)
            )
        })
        .collect();
    let rails: BTreeSet<NetId> = free.keys().flat_map(|(a, c)| [*a, *c]).collect();
    let makers: BTreeSet<PartId> = rails
        .iter()
        .flat_map(|net| joined(cx, *net))
        .filter_map(|net| Some(cx.power_tree().made_by(net)?.part))
        .collect();
    let parts: BTreeSet<PartId> = free.values().flatten().copied().collect();
    cx.finding(&META)
        .subject(Subject::Board(cx.board_id))
        .related_nets(rails)
        .related_parts(parts)
        .related_parts(makers.iter().copied())
        .message(format!(
            "{} start by themselves, so nothing sets the order of these supplies: {}",
            designators(cx, makers),
            and_list(&pairs)
        ))
        .fix("where a datasheet asks for an order, the enable of the later supply from the power-good output or the rail of the earlier one, or a sequencer")
        .candidate()
        .build()
}

inventory::submit!(Registered(&Seq1));

#[cfg(test)]
mod tests {
    #[test]
    fn supplies_without_an_order() {
        // U1 takes 3.3 V and 1.2 V from two regulators that start by themselves. Right: U2 (its second supply made from
        // the first), U3 (the second one enabled by the first)
        let found = crate::testing::fingerprints(&super::Seq1, "seq-1_free_supplies");
        assert_eq!(found, ["SEQ-1:board seq-1_free_supplies"], "{found:?}");
    }

    #[test]
    fn parts_whose_data_tells() {
        // The hubs stand any order, and the order of the FPGAs is left to SEQ-7
        for sheet in ["boot-8_waiting_hubs", "seq-8_reset_by_rc"] {
            let found = crate::testing::fingerprints(&super::Seq1, sheet);
            assert!(found.is_empty(), "{sheet}: {found:?}");
        }
    }

    #[test]
    fn the_two_sides_of_an_isolator() {
        // U1 takes 3.3 V and 5 V from two regulators that start by themselves, one for each side
        let found = crate::testing::fingerprints(&super::Seq1, "seq-1_isolator_supplies");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn supplies_in_order() {
        assert!(crate::testing::fingerprints(&super::Seq1, "seq-1_ordered_supplies").is_empty());
    }
}
