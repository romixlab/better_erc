//! `ANA-22` Mid-rail bias divider without a capacitor

use super::units;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::net_pins;
use erc_analysis::pull::{Pulls, pulls};
use erc_analysis::supply::{caps_to, caps_to_ground};
use erc_model::{NetId, PartClass, PinId};
use std::collections::BTreeMap;

pub struct Ana22;

static META: CheckMeta = CheckMeta {
    id: "ANA-22",
    category: "ANA",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// An op-amp input that a divider may bias
struct Input {
    pin: PinId,
    /// The net of the other input of the same amplifier
    other: Option<NetId>,
}

fn pulls_on(cx: &Ctx, net: NetId) -> Pulls {
    pulls(
        cx.view(),
        cx.classes(),
        cx.values(),
        cx.power(),
        cx.feeds(),
        net,
    )
}

/// Whether the bias follows the divider's supply on purpose: a capacitor from one of the divider's `nets` to the rail of
/// its upper resistor, and on every amplifier it feeds the other input hangs on that rail by a resistor and on no ground,
/// such as the load resistor of a transistor in front of the amplifier. The supply's noise is then common to both inputs.
fn follows_supply(cx: &Ctx, nets: &[NetId], divider: &Pulls, inputs: &[&Input]) -> bool {
    let Some(rail) = divider.up.first().map(|up| up.to) else {
        return false;
    };
    let held = nets
        .iter()
        .any(|net| !caps_to(cx.view(), cx.classes(), *net, |far| far == rail).is_empty());
    held && divider.up.iter().all(|up| up.to == rail)
        && inputs.iter().all(|input| {
            input.other.is_some_and(|other| {
                let load = pulls_on(cx, other);
                load.down.is_empty() && load.up.iter().any(|up| up.to == rail)
            })
        })
}

impl Check for Ana22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A net with a fitted resistor to a rail and another to a ground that feeds an op-amp input directly or
    /// through one series resistor, with no fitted capacitor to a ground on it (or on the net on the other side of
    /// that series resistor), unless the bias [follows its supply](follows_supply) on purpose
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut inputs: BTreeMap<NetId, Vec<Input>> = BTreeMap::new();
        for unit in units(cx, PartClass::Opamp) {
            for (pin, other) in [(unit.inp, unit.inn), (unit.inn, unit.inp)] {
                if let Some(pin) = pin
                    && let Some(net) = b.pin(pin).net
                {
                    let other = other.and_then(|p| b.pin(p).net);
                    inputs.entry(net).or_default().push(Input { pin, other });
                }
            }
        }
        let mut out = Vec::new();
        for net in (0..b.nets.len()).map(NetId::from_index) {
            if power.is_power_net(net) || net_pins(b, net).count() < 3 {
                continue;
            }
            let p = pulls_on(cx, net);
            if p.up.is_empty() || p.down.is_empty() {
                continue;
            }
            let neighbours = series_neighbours(cx.view(), cx.classes(), power, net);
            let fed: Vec<NetId> = std::iter::once(net)
                .chain(neighbours.iter().map(|(_, n)| *n))
                .filter(|n| inputs.contains_key(n))
                .collect();
            if fed.is_empty() {
                continue;
            }
            // Where the pulls are behind a series resistor, the midpoint is on its far side
            let midpoints = neighbours
                .iter()
                .filter(|(series, _)| p.up.iter().chain(&p.down).any(|r| r.via == Some(*series)))
                .map(|(_, n)| *n);
            let nets: Vec<NetId> = std::iter::once(net)
                .chain(fed.iter().copied())
                .chain(midpoints)
                .collect();
            let biased: Vec<&Input> = fed.iter().flat_map(|n| &inputs[n]).collect();
            let filtered = nets
                .iter()
                .any(|n| !caps_to_ground(cx.view(), cx.classes(), power, *n).is_empty());
            if filtered || follows_supply(cx, &nets, &p, &biased) {
                continue;
            }
            let amps: Vec<_> = biased.iter().map(|input| b.pin(input.pin).part).collect();
            out.push(
                cx.finding(&META)
                    .net(net)
                    .parts(p.parts())
                    .related_parts(amps.iter().copied())
                    .message(format!(
                        "bias divider {} on {} feeds {} with no capacitor to ground: the supply's noise rides on the bias",
                        designators(cx, p.parts()),
                        b.net(net).name,
                        designators(cx, amps)
                    ))
                    .fix("a capacitor from the midpoint to ground (corner well below the signal band), or a buffered reference")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Ana22));

#[cfg(test)]
mod tests {
    #[test]
    fn unfiltered_bias() {
        let found = crate::testing::fingerprints(&super::Ana22, "ana-22_bias_divider_caps");
        assert_eq!(found, ["ANA-22:net /BIAS|part R1|part R2"], "{found:?}");
    }

    #[test]
    fn bias_that_follows_its_supply() {
        // C1 ties the bias of U1 to +5V, where the load resistor of Q1 on U1's other input hangs too. C2 does the same
        // for U2, whose other input is referenced to ground, and C4 for U4, whose other input is a divider's midpoint.
        // C3 is a capacitor to ground on a midpoint that reaches U3 through a resistor
        let found = crate::testing::fingerprints(&super::Ana22, "ana-22_bias_to_supply");
        assert_eq!(
            found,
            [
                "ANA-22:net /BIAS_2|part R5|part R6",
                "ANA-22:net /BIAS_4|part R13|part R14",
                "ANA-22:net /SENSE_4|part R15|part R16"
            ],
            "{found:?}"
        );
    }
}
