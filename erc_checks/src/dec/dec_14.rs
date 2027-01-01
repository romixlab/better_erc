//! `DEC-14` Capacitor bank whose common node has no ground

use super::designators;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets};
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Dec14;

static META: CheckMeta = CheckMeta {
    id: "DEC-14",
    category: "DEC",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// The least capacitors that are a bank when they come from several rails: two may be a string between the rails
const SEVERAL_RAILS_MIN: usize = 3;

impl Check for Dec14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each net that is neither a rail nor a ground and has nothing on it but capacitors and test points, when the
    /// other ends of the capacitors are all on one rail, or on several rails of known positive voltage
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        (0..cx.board().nets.len())
            .map(NetId::from_index)
            .filter(|net| !cx.power().is_power_net(*net))
            .filter_map(|net| {
                let bank = bank(cx, net)?;
                is_left_open(cx, &bank).then(|| finding(cx, net, &bank))
            })
            .collect()
    }
}

/// The capacitors on a net with the net of the other end of each; `None` when something else is on the net, fitted
/// or not: an unfitted link to ground is an option somebody drew on purpose
fn bank(cx: &Ctx, net: NetId) -> Option<BTreeMap<PartId, NetId>> {
    let b = cx.board();
    let mut out = BTreeMap::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        if class == PartClass::TestPoint {
            continue;
        }
        if !class.is_capacitor() {
            return None;
        }
        if !cx.fitted(part) {
            continue;
        }
        let far: Vec<NetId> = part_nets(b, part)
            .into_iter()
            .filter(|n| *n != net)
            .collect();
        let [far] = far[..] else {
            return None;
        };
        out.insert(part, far);
    }
    Some(out)
}

/// Whether the capacitors can only have been meant to go from their rails to a ground. Capacitors from one rail to
/// one node do nothing at all. From several rails they may be a string between two of them, or the star of a
/// three-phase filter, unless every rail is at a known voltage above ground.
fn is_left_open(cx: &Ctx, bank: &BTreeMap<PartId, NetId>) -> bool {
    let rails: BTreeSet<NetId> = bank.values().copied().collect();
    if !rails.iter().all(|n| cx.power().is_rail(*n)) {
        return false;
    }
    match rails.len() {
        0 => false,
        1 => bank.len() >= 2,
        _ => {
            bank.len() >= SEVERAL_RAILS_MIN
                && rails
                    .iter()
                    .all(|n| cx.power().volts(*n).is_some_and(|v| v > 0.0))
        }
    }
}

fn finding(cx: &Ctx, net: NetId, bank: &BTreeMap<PartId, NetId>) -> Finding {
    let b = cx.board();
    let rails: BTreeSet<NetId> = bank.values().copied().collect();
    let names: Vec<&str> = rails.iter().map(|n| b.net(*n).name.as_str()).collect();
    let mut f = cx
        .finding(&META)
        .net(net)
        .nets(rails.iter().copied())
        .parts(bank.keys().copied())
        .message(format!(
            "{} go from {} to {}, which has no ground: nothing else is on that net, so they decouple nothing",
            designators(cx, bank.keys().copied()),
            and_list(&names),
            b.net(net).name,
        ));
    for part in bank.keys() {
        let class = cx.classes().fact(*part);
        if class.source.is_estimate() {
            f = f.fact(
                format!("{} class", b.part(*part).designator),
                class.value.name(),
                class.source.clone(),
            );
        }
    }
    f.fix("put the ground symbol that is missing on the common net of the capacitors")
        .build()
}

inventory::submit!(Registered(&Dec14));

#[cfg(test)]
mod tests {
    #[test]
    fn banks_without_a_ground() {
        // C1 to C4 on +3V3, C5 and C6 on +5V, and C7 to C9 on three rails, each to a net of their own. Right: C10 to
        // C12 to GND, C13 to C15 as the star of a three-phase filter, C16 and C17 in series from +24V to GND, C18 to
        // C21 in the middle of +15V and -15V, C22 and C23 with an unfitted link to GND
        let found = crate::testing::fingerprints(&super::Dec14, "dec-14_bank_without_ground");
        assert_eq!(
            found,
            [
                "DEC-14:net +1V8|net +3V3|net +5V|net Net-(C7-Pad2)|part C7|part C8|part C9",
                "DEC-14:net +3V3|net Net-(C1-Pad2)|part C1|part C2|part C3|part C4",
                "DEC-14:net +5V|net Net-(C5-Pad2)|part C5|part C6",
            ],
            "{found:?}"
        );
    }
}
