//! `SEQ-13` Supplies of one part at levels that do not go together

use super::seq_11::range;
use super::seq_7::{Supply, describe, per_pair};
use crate::component::SAME_REL;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::{SupplyLevel, SupplyRelation};
use erc_model::{PartId, Provenance, Unit};

pub struct Seq13;

static META: CheckMeta = CheckMeta {
    id: "SEQ-13",
    category: "SEQ",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "equal_within",
        default: 0.1,
        unit: "V",
        doc: "how far two supplies that have to be equal may differ where the datasheet gives no figure",
        choices: &[],
    }],
};

impl Check for Seq13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each pair of rails whose voltages break a relation that the part data states between two supplies of a part,
    /// one finding per part and pair of rails
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let Some(entry) = cx.part_data().get(part) else {
                continue;
            };
            out.extend(per_pair(cx, part, &entry.data.supply_relation, &judge));
        }
        out
    }
}

/// Whether no voltage of the two rails within their limits keeps the relation. `None` when one of them is not known.
pub(super) fn breaks(
    cx: &Ctx,
    relation: &SupplyRelation,
    supply: &Supply,
    other: &Supply,
) -> Option<bool> {
    let tree = cx.power_tree();
    let a = tree.voltage(supply.net)?.value.0;
    let c = tree.voltage(other.net)?.value.0;
    let below = c.min - a.max;
    let off = match relation.level {
        SupplyLevel::Equal => below.max(a.min - c.max),
        SupplyLevel::NotBelow => below,
    };
    let allowed = relation.within.unwrap_or(match relation.level {
        SupplyLevel::Equal => cx.param(&META, "equal_within"),
        SupplyLevel::NotBelow => c.max.abs() * SAME_REL,
    });
    Some(off > allowed + SAME_REL)
}

/// The finding when no voltage of the two rails within their limits keeps the relation
fn judge(
    cx: &Ctx,
    part: PartId,
    relation: &SupplyRelation,
    supply: &Supply,
    other: &Supply,
) -> Option<Finding> {
    if supply.rail.contains(&other.net) {
        return None;
    }
    if !breaks(cx, relation, supply, other)? {
        return None;
    }
    let tree = cx.power_tree();
    let (own, against) = (tree.voltage(supply.net)?, tree.voltage(other.net)?);
    let (a, c) = (own.value.0, against.value.0);
    let asks = match relation.level {
        SupplyLevel::Equal => "has to be equal to",
        SupplyLevel::NotBelow => "must not be below",
    };
    let b = cx.board();
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets([supply.net, other.net])
        .related_pins(supply.pins.iter().chain(&other.pins).copied())
        .message(format!(
            "{} {asks} {} on {}, and they are at {} and {}",
            describe(cx, supply),
            describe(cx, other),
            b.part(part).designator,
            range(a),
            range(c),
        ))
        .fact(
            "relation of the supplies",
            match relation.within {
                Some(volts) => format!("{asks}, within {}", format_si(volts, Unit::Volt)),
                None => asks.to_owned(),
            },
            Provenance::Datasheet {
                doc: relation.doc.clone(),
            },
        );
    for (net, fact) in [(supply.net, own), (other.net, against)] {
        let text = range(fact.value.0);
        let name = &b.net(net).name;
        f = f
            .fact(format!("{name} voltage"), &text, fact.source.clone())
            .input(format!("net {name}"), text);
    }
    Some(
        f.fix("both pins on one rail, or rails whose levels keep what the datasheet asks")
            .build(),
    )
}

inventory::submit!(Registered(&Seq13));

#[cfg(test)]
mod tests {
    #[test]
    fn levels_that_do_not_go_together() {
        // U1 has its regulator input and analog supply on 2.5 V, below the IO supply; U3 has VDDIO on 1.8 V and VDDIN
        // on 3.3 V. Right: U2 (all on one rail, the IO supply behind a bead), U4 (only the core is lower), U5 (an IO
        // supply below the two others)
        let found = crate::testing::fingerprints(&super::Seq13, "seq-13_supply_levels");
        assert_eq!(
            found,
            [
                "SEQ-13:net +1V8|net +3V3|part U3",
                "SEQ-13:net +2V5|net +3V3|part U1",
            ],
            "{found:?}"
        );
    }
}
