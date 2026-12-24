//! `DEC-1` No decoupling capacitor on a power net

use super::{caps, designators};
use crate::meta::*;
use crate::rail::{bridges, flying_nets};
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::supply::power_in_by_part;
use erc_model::NetId;

pub struct Dec1;

static META: CheckMeta = CheckMeta {
    id: "DEC-1",
    category: "DEC",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::PassiveRoles,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Dec1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A rail with power-input pins of fitted parts and no fitted capacitor from it to a ground. The net
    /// of a charge pump's flying capacitor is no rail, and a capacitor across the outputs of a diode bridge serves
    /// the loads between them.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let flying = flying_nets(cx);
        let across: Vec<NetId> = bridges(cx)
            .iter()
            .filter(|x| joined_by_capacitor(cx, x.plus, x.minus))
            .flat_map(|x| [x.plus, x.minus])
            .collect();
        let mut out = Vec::new();
        for net in cx.power().rails.keys() {
            let loads = power_in_by_part(cx.view(), *net);
            if loads.is_empty()
                || !caps(cx, *net).is_empty()
                || flying.contains(net)
                || across.contains(net)
            {
                continue;
            }
            let pins: usize = loads.values().map(Vec::len).sum();
            out.push(
                cx.finding(&META)
                    .net(*net)
                    .related_parts(loads.keys().copied())
                    .message(format!(
                        "{} feeds {pins} power pin{} of {} and has no capacitor to a ground",
                        b.net(*net).name,
                        if pins == 1 { "" } else { "s" },
                        designators(cx, loads.keys().copied())
                    ))
                    .fix("a 100 nF ceramic from the rail to ground at each power pin, plus bulk on the rail")
                    .build(),
            );
        }
        out
    }
}

/// Whether a fitted capacitor joins two nets
fn joined_by_capacitor(cx: &Ctx, x: NetId, y: NetId) -> bool {
    let b = cx.board();
    net_pins(b, x).any(|p| {
        let part = b.pin(p).part;
        cx.fitted(part) && cx.classes().get(part).is_capacitor() && part_nets(b, part).contains(&y)
    })
}

inventory::submit!(Registered(&Dec1));

#[cfg(test)]
mod tests {
    #[test]
    fn rail_without_capacitors() {
        let found = crate::testing::fingerprints(&super::Dec1, "dec-1_no_decoupling");
        assert_eq!(found, ["DEC-1:net +3V3_IO"], "{found:?}");
    }

    #[test]
    fn flying_and_bridge_capacitors() {
        // C8 and C9 fly between the pump pins of U10, C14 is across the outputs of bridge D1; bridge D2 has none
        let found = crate::testing::fingerprints(&super::Dec1, "rail-5_power_through_parts");
        assert_eq!(
            found,
            ["DEC-1:net /+VPORT_B", "DEC-1:net /-VPORT_B",],
            "{found:?}"
        );
    }
}
