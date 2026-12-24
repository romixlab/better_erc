//! `DRV-7` No snubber on a half-bridge output

use super::{DRAIN, SOURCE, designators, pin_named};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets, series_paths};
use erc_model::class::DiodeKind;
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv7;

static META: CheckMeta = CheckMeta {
    id: "DRV-7",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Drv7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Switching nodes: a converter's (an IC and an inductor, NET-6) and a discrete half bridge's midpoint (an
    /// N-channel low side with its source on a ground, a second MOSFET from the node to a rail); each must have a
    /// resistor and a capacitor in series from it to a ground or a rail, fitted or as a DNP footprint. A converter
    /// with its switches inside keeps its loop short by itself: a suggestion, and nothing on an MCU's own
    /// core converter. A MOSFET or a rectifier outside ([`rectifies`]) makes the loop a long one.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut nodes: BTreeMap<NetId, BTreeSet<PartId>> = BTreeMap::new();
        let mut discrete: BTreeSet<NetId> = BTreeSet::new();
        for n in &power.switching_nodes {
            let parts = net_pins(b, *n)
                .map(|p| b.pin(p).part)
                .filter(|p| cx.classes().get(*p).is_ic());
            nodes.entry(*n).or_default().extend(parts);
        }
        let fets: Vec<(PartId, NetId, NetId)> = cx
            .view()
            .fitted_components()
            .filter(|q| cx.classes().get(*q).is_mosfet())
            .filter_map(|q| Some((q, pin_named(cx, q, DRAIN)?.1, pin_named(cx, q, SOURCE)?.1)))
            .collect();
        for &(low, d, s) in &fets {
            let n_channel = matches!(
                cx.classes().get(low),
                PartClass::Mosfet {
                    channel: Some(erc_model::class::Channel::N)
                }
            );
            if !n_channel || !power.is_ground(s) || power.is_power_net(d) {
                continue;
            }
            for &(high, hd, hs) in &fets {
                let other = if hs == d {
                    hd
                } else if hd == d {
                    hs
                } else {
                    continue;
                };
                if high != low && power.is_rail(other) {
                    nodes.entry(d).or_default().extend([low, high]);
                    discrete.insert(d);
                }
            }
        }
        let rc = |p: PartId| {
            let c = cx.classes().get(p);
            c.is_resistor() || c.is_capacitor()
        };
        let mut out = Vec::new();
        for (node, parts) in nodes {
            let core_converter =
                !parts.is_empty() && parts.iter().all(|p| cx.classes().get(*p).is_programmable());
            let external = discrete.contains(&node)
                || net_pins(b, node).any(|p| {
                    let part = b.pin(p).part;
                    cx.fitted(part)
                        && (cx.classes().get(part).is_mosfet() || rectifies(cx, part, node))
                });
            if core_converter && !external {
                continue;
            }
            let severity = if external {
                META.severity
            } else {
                Severity::Suggestion
            };
            let snubbed = series_paths(b, node, &rc, &|n| !power.is_power_net(n), 2)
                .into_iter()
                .any(|path| {
                    power.is_power_net(path.end)
                        && path.parts.len() == 2
                        && path
                            .parts
                            .iter()
                            .any(|p| cx.classes().get(*p).is_resistor())
                        && path
                            .parts
                            .iter()
                            .any(|p| cx.classes().get(*p).is_capacitor())
                });
            if snubbed {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .severity(severity)
                    .net(node)
                    .parts(parts.iter().copied())
                    .message(format!(
                        "switching node {} of {} has no RC snubber to ground or a rail, not even a footprint",
                        b.net(node).name,
                        designators(cx, parts.iter().copied())
                    ))
                    .fix("place a series RC footprint from the node to ground (across the low side); size it from the measured ring frequency (AN11160)")
                    .build(),
            );
        }
        out
    }
}

/// Whether `part` is the catch or output diode of a converter: a diode, no TVS, Zener or LED, from the switching node
/// to a ground or a rail
fn rectifies(cx: &Ctx, part: PartId, node: NetId) -> bool {
    matches!(
        cx.classes().get(part),
        PartClass::Diode {
            kind: None | Some(DiodeKind::Rectifier | DiodeKind::Schottky)
        }
    ) && part_nets(cx.board(), part)
        .into_iter()
        .any(|n| n != node && cx.power().is_power_net(n))
}

inventory::submit!(Registered(&Drv7));

#[cfg(test)]
mod tests {
    #[test]
    fn switching_nodes_without_snubber() {
        let found = crate::testing::fingerprints(&super::Drv7, "drv-7_half_bridge_snubber");
        assert_eq!(
            found,
            [
                "DRV-7:net /PHASE_A|part Q1|part Q2",
                "DRV-7:net /SW1|part U1"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn switches_inside_the_converter() {
        // U1 switches inside, U2 drives Q1 and Q2, U4 has the catch diode D1 outside.
        // Right: U3 is an MCU with its own core converter
        let report = crate::testing::report_with(
            &super::Drv7,
            "drv-7_integrated_switches",
            &crate::RunOptions::default(),
        );
        let mut found: Vec<_> = report
            .findings
            .iter()
            .map(|f| (f.subject_names()[0].clone(), f.severity()))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                ("net /SW_BIG".to_owned(), crate::Severity::Warning),
                ("net /SW_DIODE".to_owned(), crate::Severity::Warning),
                ("net /SW_SMALL".to_owned(), crate::Severity::Suggestion),
            ]
        );
    }

    #[test]
    fn filter_inductors_make_no_switching_node() {
        // U1's VPHY, U2's CANH and CANL and U3's VIN each sit behind an inductor; only U3's SW switches
        let found = crate::testing::fingerprints(&super::Drv7, "drv-7_filter_inductors");
        assert_eq!(found, ["DRV-7:net /SW|part U3"], "{found:?}");
    }
}
