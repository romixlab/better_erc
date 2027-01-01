//! `CLK-20` Crystal line led to a connector

use super::clk_parts::{Crystal, crystals};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Clk20;

static META: CheckMeta = CheckMeta {
    id: "CLK-20",
    category: "CLK",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "link_max",
        default: 1e3,
        unit: "ohm",
        doc: "the largest resistor in series with a crystal line that the line is followed through: a larger one keeps the wire behind it away from the oscillator",
        choices: &[],
    }],
};

/// Most links in a row from the crystal to the connector
const LINKS_MAX: usize = 2;

impl Check for Clk20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The crystals on the oscillator of an IC whose lines also lead to a connector, directly or over fitted links.
    /// A link that is not fitted keeps the branch off the crystal.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        crystals(cx)
            .iter()
            .filter_map(|crystal| judge(cx, crystal))
            .collect()
    }
}

/// The nets a crystal line leads to over small resistors and links, with these parts
fn line(cx: &Ctx, crystal: &Crystal) -> (BTreeSet<NetId>, BTreeSet<PartId>) {
    let link_max = cx.param(&META, "link_max");
    let mut nets = BTreeSet::from(crystal.nets);
    let mut links = BTreeSet::new();
    let mut ends: Vec<NetId> = crystal.nets.to_vec();
    for _ in 0..LINKS_MAX {
        let mut next = Vec::new();
        for net in ends {
            for edge in cx.conduction().edges_at(net) {
                let joins = match edge.element {
                    Element::Resistor(ohms) => ohms.is_some_and(|ohms| ohms <= link_max),
                    Element::Short | Element::Ferrite => true,
                    _ => false,
                };
                let far = edge.far(net);
                if joins && !cx.power().is_power_net(far) && nets.insert(far) {
                    links.insert(edge.part);
                    next.push(far);
                }
            }
        }
        ends = next;
    }
    (nets, links)
}

fn judge(cx: &Ctx, crystal: &Crystal) -> Option<Finding> {
    let b = cx.board();
    let (nets, links) = line(cx, crystal);
    let pins: Vec<PinId> = nets.iter().flat_map(|net| net_pins(b, *net)).collect();
    let class = |pin: &PinId| cx.classes().get(b.pin(*pin).part);
    let fitted = |pin: &PinId| cx.fitted(b.pin(*pin).part);
    let plugs: Vec<PinId> = pins
        .iter()
        .copied()
        .filter(|p| fitted(p) && (class(p).is_connector() || class(p) == PartClass::Mated))
        .collect();
    // A crystal without an oscillator on the board belongs to a module behind the connector
    if plugs.is_empty() || !pins.iter().any(|p| fitted(p) && class(p).is_ic()) {
        return None;
    }
    let led: BTreeSet<NetId> = plugs.iter().filter_map(|p| b.pin(*p).net).collect();
    // Only the links between the crystal and a connector's net, not the drive resistor on the way to the IC
    let links: Vec<PartId> = links
        .into_iter()
        .filter(|link| {
            b.part(*link)
                .pins
                .iter()
                .any(|p| b.pin(*p).net.is_some_and(|n| led.contains(&n)))
        })
        .collect();
    let over = if links.is_empty() {
        String::new()
    } else {
        format!(" over {}", designators(cx, links.iter().copied()))
    };
    Some(
        cx.finding(&META)
            .part(crystal.part)
            .pins(plugs.iter().copied())
            .related_parts(links)
            .related_nets(led)
            .message(format!(
                "a line of crystal {} also leads to {}{over}: the wire and what is plugged in load the oscillator, which may start badly or run off frequency",
                b.part(crystal.part).designator,
                pin_list(cx, &plugs)
            ))
            .fix("keep the crystal's lines off connectors; to have the pins there as an option, lead them over 0 Ω links beside the crystal that stay unfitted")
            .build(),
    )
}

inventory::submit!(Registered(&Clk20));

#[cfg(test)]
mod tests {
    #[test]
    fn crystals_on_connectors() {
        // Y1 on J1 directly, Y2 on J2 over the fitted links R1 and R2, Y3 on J3 at the IC's side of its drive
        // resistor R3. Right: Y4, whose links R4 and R5 are not fitted, Y5 alone with a test point, Y6 with a pin of J1
        // behind 100 kΩ
        let found = crate::testing::fingerprints(&super::Clk20, "clk-20_crystal_on_connector");
        assert_eq!(
            found,
            [
                "CLK-20:part Y1|pin J1.1|pin J1.2",
                "CLK-20:part Y2|pin J2.1|pin J2.2",
                "CLK-20:part Y3|pin J3.1",
            ],
            "{found:?}"
        );
    }
}
