//! `WIRE-14` Ground-named pin on a net that is not a ground

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_parts, part_nets};
use erc_analysis::power::{GroundKind, NameRole, PowerSignal, read_name};
use erc_model::{NetId, NetKind, PartClass, PartId};

pub struct Wire14;

static META: CheckMeta = CheckMeta {
    id: "WIRE-14",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Wire14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Pins named as a ground (`GND`, `VSS`, `AGND`, `PGND`; chassis and earth pins left out, a shield goes to
    /// ground through an RC on purpose) on a net that is no ground of the power structure, or a ground only
    /// because of such pins (no name, power symbol or project file says so). The ground pins of an inverting buck are
    /// right on its negative output ([`inverted_output`]).
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for p in cx.components() {
            for q in &b.part(p).pins {
                let pin = b.pin(*q);
                let Some(net) = pin.net else { continue };
                if b.net(net).kind == NetKind::Unconnected {
                    continue;
                }
                let NameRole::Ground(kind) = read_name(&pin.name, false).role else {
                    continue;
                };
                if matches!(kind, GroundKind::Chassis | GroundKind::Earth) {
                    continue;
                }
                let ground = power
                    .grounds
                    .get(&net)
                    .is_some_and(|g| g.signals.iter().any(|s| s.value != PowerSignal::GroundPin));
                if ground || inverted_output(cx, p) == Some(net) {
                    continue;
                }
                let what = if power.is_rail(net) {
                    "a rail"
                } else if power.is_ground(net) {
                    "a ground only by its ground pins, joined to no named ground"
                } else {
                    "not a ground"
                };
                out.push(
                    cx.finding(&META)
                        .pin(*q)
                        .part(p)
                        .net(net)
                        .message(format!(
                            "{} ({}) is on {}, which is {what}",
                            b.pin_name(*q),
                            pin.name,
                            b.net(net).name
                        ))
                        .fix("correct the symbol or the wiring; declare an isolated ground as a ground; waive a real negative supply")
                        .build(),
                );
            }
        }
        out
    }
}

/// The output of a buck converter wired as an inverting one, which its own ground pins are on: its inductor goes
/// from the switching node to ground, and the output is not above ground
pub(crate) fn inverted_output(cx: &Ctx, part: PartId) -> Option<NetId> {
    let power = cx.power();
    cx.power_tree().of_part(part).find_map(|c| {
        let net = c.output?;
        let node = c.switch_node?;
        // The supply graph has no links to ground
        let to_ground = net_parts(cx.board(), &[node])
            .into_iter()
            .filter(|p| cx.fitted(*p) && cx.classes().get(*p) == PartClass::Inductor)
            .flat_map(|p| part_nets(cx.board(), p))
            .any(|far| far != net && power.is_ground(far));
        let inverts =
            to_ground && c.power_input != Some(net) && power.volts(net).is_none_or(|v| v <= 0.0);
        inverts.then_some(net)
    })
}

inventory::submit!(Registered(&Wire14));

#[cfg(test)]
mod tests {
    #[test]
    fn ground_pins_off_ground() {
        // Wrong: the ground pin of the boost converter U1 on its switching node. Right: U2 on ground, the shield of
        // J1, and U3, a buck that makes -12 V with its inductor to ground.
        assert_eq!(
            crate::testing::fingerprints(&super::Wire14, "wire-14_ground_pin_not_ground"),
            ["WIRE-14:net /SW|part U1|pin U1.2"]
        );
    }
}
