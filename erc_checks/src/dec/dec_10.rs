//! `DEC-10` Bypass capacitor on the IC's power pin but not on the rail

use super::{designators, pin_list};
use crate::meta::*;
use crate::rail::{MAX_FEED, fed};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_model::{EcadPinType, NetId, PartId, PinId};

pub struct Dec10;

static META: CheckMeta = CheckMeta {
    id: "DEC-10",
    category: "DEC",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[MAX_FEED],
};

impl Check for Dec10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A net whose fitted parts are power-input pins and capacitors to ground only: nothing brings power in. A net
    /// that is fed through a part or from inside a chip ([`fed`]) has its source.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let fed = fed(cx, &META);
        let mut out = Vec::new();
        for i in 0..b.nets.len() {
            let net = NetId::from_index(i);
            if power.is_ground(net) || fed.contains_key(&net) {
                continue;
            }
            let pins: Vec<PinId> = net_pins(b, net)
                .filter(|p| cx.fitted(b.pin(*p).part))
                .collect();
            let mut loads: Vec<PinId> = Vec::new();
            let mut caps: Vec<PartId> = Vec::new();
            let only = pins.iter().all(|p| {
                let pin = b.pin(*p);
                if pin.etype.get() == Some(&EcadPinType::PowerIn) {
                    loads.push(*p);
                    true
                } else if cx.classes().get(pin.part).is_capacitor() && to_ground(cx, pin.part, net)
                {
                    caps.push(pin.part);
                    true
                } else {
                    false
                }
            });
            if !only || loads.is_empty() || caps.is_empty() {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .net(net)
                    .related_pins(loads.iter().copied())
                    .related_parts(caps.iter().copied())
                    .message(format!(
                        "{} holds only power pins ({}) and capacitors to ground ({}): nothing brings power in",
                        b.net(net).name,
                        pin_list(cx, &loads),
                        designators(cx, caps)
                    ))
                    .fix("connect the net to its rail (a label, a ferrite or a 0 Ω as intended)")
                    .build(),
            );
        }
        out
    }
}

/// Whether a capacitor's pins other than the one on `net` are all on a ground
fn to_ground(cx: &Ctx, cap: PartId, net: NetId) -> bool {
    let b = cx.board();
    let others: Vec<Option<NetId>> = b
        .part(cap)
        .pins
        .iter()
        .map(|p| b.pin(*p).net)
        .filter(|n| *n != Some(net))
        .collect();
    !others.is_empty()
        && others
            .iter()
            .all(|n| n.is_some_and(|n| cx.power().is_ground(n)))
}

inventory::submit!(Registered(&Dec10));

#[cfg(test)]
mod tests {
    #[test]
    fn island_of_pins_and_caps() {
        let found = crate::testing::fingerprints(&super::Dec10, "dec-10_unsourced_bypass");
        assert_eq!(found, ["DEC-10:net +5V0_FLT"], "{found:?}");
    }

    #[test]
    fn needs_no_passive_role() {
        assert!(!super::META.needs.contains(&crate::meta::Need::PassiveRoles));
    }

    #[test]
    fn own_supply_that_does_not_run() {
        // The core regulators of U2 and U4 are strapped off, U3's runs; display U6 has a flying capacitor not fitted
        let found = crate::testing::fingerprints(&super::Dec10, "rail-5_own_supply_off");
        assert_eq!(
            found,
            [
                "DEC-10:net /+VCORE_A",
                "DEC-10:net /+VCORE_C",
                "DEC-10:net /+VPANEL_HALF",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn fed_through_a_part_or_from_inside_a_chip() {
        // U2 selects +3V3 for +VREF_A, U4 has no fed throw; U10 pumps its panel supply up, U11 has no pump
        let found = crate::testing::fingerprints(&super::Dec10, "rail-5_power_through_parts");
        assert_eq!(
            found,
            [
                "DEC-10:net /+VBUS_B",
                "DEC-10:net /+VPANEL_B",
                "DEC-10:net /+VREF_B",
            ],
            "{found:?}"
        );
    }
}
