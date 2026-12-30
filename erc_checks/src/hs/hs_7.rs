//! `HS-7` USB D+ and D- swapped

use super::hs_10::can_swap;
use super::pair_links::{MAX_HOPS, is_endpoint, is_usb_connector, line_paths, passes_on, usb_half};
use crate::meta::*;
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode, Path};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::usb_data;
use erc_analysis::names::Half;
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs7;

static META: CheckMeta = CheckMeta {
    id: "HS-7",
    category: "HS",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[MAX_HOPS],
};

/// The data lines of a connector at one IC
#[derive(Default)]
struct AtIc {
    /// The contacts that reach a pin of the other line
    crossed: Vec<Crossed>,
    /// The contacts that reach the pin of their own line, with the fewest parts on the way
    straight: BTreeMap<PinId, usize>,
}

/// A contact and the pin of the other line it reaches
struct Crossed {
    contact: PinId,
    pin: PinId,
    /// How many parts are on the way
    parts: usize,
    /// Whether a switch is among them
    switched: bool,
}

impl AtIc {
    /// Whether a contact is crossed. One that a switch can also lead to its own line is not, and neither is one that
    /// reaches its own line over no more parts: there the two lines are tied (`SHORT-12`) or bridged.
    fn is_wrong(&self, crossed: &Crossed) -> bool {
        self.straight
            .get(&crossed.contact)
            .is_none_or(|parts| !crossed.switched && *parts > crossed.parts)
    }
}

/// The line an IC's pin is by its name, where `HS-7` judges it: a part that takes both lines on (a switch) is no
/// end of them, and a part with a setting that exchanges the two pins is left to `HS-2`
pub(super) fn judged_half(cx: &Ctx, pin: PinId) -> Option<Half> {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    if !(class.is_ic() || class.is_programmable()) || can_swap(cx, pin) {
        return None;
    }
    let taken_on = !is_endpoint(class) && p.net.is_some_and(|net| passes_on(cx, pin, net));
    usb_data(&p.name).filter(|_| !taken_on)
}

/// Whether the path goes through a switch, which may lead to the other line in its other position
fn is_switched(cx: &Ctx, path: &Path) -> bool {
    let graph = cx.conduction();
    path.edges
        .iter()
        .any(|i| matches!(graph.edges[*i].element, Element::Switch | Element::PassGate))
}

impl Check for Hs7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// From each D+ or D- pin of a USB connector, through up to `max_hops` series resistors, ferrites, chokes, ties
    /// and analog switches: an IC pin named for the other line. A switch that can also lead the contact to the right
    /// pin of the IC is there to exchange the lines, and lines tied to each other are `SHORT-12`.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let max_hops = cx.param(&META, "max_hops") as usize;
        let mut out = Vec::new();
        for conn in cx.view().fitted_components() {
            if !is_usb_connector(cx.classes().get(conn)) {
                continue;
            }
            let mut ics: BTreeMap<PartId, AtIc> = BTreeMap::new();
            for &cp in &b.part(conn).pins {
                let (Some(half), Some(start)) = (usb_half(cx, cp), connected(cx, cp)) else {
                    continue;
                };
                for path in line_paths(cx, start, &[Mode::Logic], max_hops) {
                    let switched = is_switched(cx, &path);
                    for pin in net_pins(b, path.end) {
                        let part = b.pin(pin).part;
                        if part == conn || !cx.fitted(part) {
                            continue;
                        }
                        let Some(reached) = judged_half(cx, pin) else {
                            continue;
                        };
                        let at = ics.entry(part).or_default();
                        if reached == half {
                            let parts = at.straight.entry(cp).or_insert(path.edges.len());
                            *parts = path.edges.len().min(*parts);
                        } else {
                            at.crossed.push(Crossed {
                                contact: cp,
                                pin,
                                parts: path.edges.len(),
                                switched,
                            });
                        }
                    }
                }
            }
            for (ic, at) in ics {
                let wrong: Vec<(PinId, PinId)> = at
                    .crossed
                    .iter()
                    .filter(|crossed| at.is_wrong(crossed))
                    .map(|crossed| (crossed.contact, crossed.pin))
                    .collect();
                if wrong.is_empty() {
                    continue;
                }
                let cpins: BTreeSet<PinId> = wrong.iter().map(|(cp, _)| *cp).collect();
                let ipins: BTreeSet<PinId> = wrong.iter().map(|(_, pin)| *pin).collect();
                let cpins: Vec<PinId> = cpins.into_iter().collect();
                let ipins: Vec<PinId> = ipins.into_iter().collect();
                let nets: BTreeSet<NetId> = cpins.iter().filter_map(|p| b.pin(*p).net).collect();
                out.push(
                    cx.finding(&META)
                        .parts([conn, ic])
                        .pins(cpins.iter().chain(&ipins).copied())
                        .nets(nets)
                        .message(format!(
                            "USB data crossed between connector {} and {}: {} reach {}",
                            b.part(conn).designator,
                            b.part(ic).designator,
                            pin_list(cx, &cpins),
                            pin_list(cx, &ipins)
                        ))
                        .fix("cross the lines back (a pin swap on the connector or the ESD array), or set the part's swap register and document it")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Hs7));

#[cfg(test)]
mod tests {
    #[test]
    fn crossed_data_lines() {
        let found = crate::testing::fingerprints(&super::Hs7, "hs-7_usb_dp_dm_swapped");
        assert_eq!(
            found,
            [
                "HS-7:net /J1_DM|net /J1_DP|part J1|part U1|pin J1.A6|pin J1.A7|pin J1.B6|pin J1.B7|pin U1.3|pin U1.4",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn crossed_behind_chokes_and_switches() {
        // J1 crossed behind the choke L1 at U1, J2 behind the switch U2 at U3. Right: J3 crossed at both sides of
        // the switch U4, which makes it straight at U5; J4 at the hub U6, whose part data has a polarity setting
        // (HS-2); J6 with 200 Ω between its lines, which are straight at U9
        let found = crate::testing::fingerprints(&super::Hs7, "hs-7_swapped_behind_parts");
        assert_eq!(
            found,
            [
                "HS-7:net /J1_DM|net /J1_DP|part J1|part U1|pin J1.2|pin J1.3|pin U1.3|pin U1.4",
                "HS-7:net /J2_DM|net /J2_DP|part J2|part U3|pin J2.2|pin J2.3|pin U3.3|pin U3.4",
            ],
            "{found:?}"
        );
    }

    /// The findings on a connector whose D+ and D- go to these nets of an IC with D+ on `/P` and D- on `/N`, and with a
    /// resistor between the two nets
    fn joined_by(ohms: &str, [dp, dm]: [&str; 2]) -> Vec<String> {
        const P: &str = "passive";
        const IO: &str = "bidirectional";
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector:USB_B_Micro",
                "USB_B_Micro",
                &[("D-", P, dm), ("D+", P, dp), ("GND", P, "GND")],
            ),
            (
                "U1",
                "MCU_Fixture:MCU_USB",
                "MCU_USB",
                &[
                    ("PA12/USB_DP", IO, "/P"),
                    ("PA11/USB_DM", IO, "/N"),
                    ("VSS", "power_in", "GND"),
                ],
            ),
            ("R1", "Device:R", ohms, &[("1", P, "/P"), ("2", P, "/N")]),
        ]);
        let report = crate::run_with(&[&super::Hs7], &design, &crate::RunOptions::default());
        let found = report.unwrap().findings;
        found.into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn a_bridge_between_the_lines_is_no_crossing() {
        let found = joined_by("100", ["/P", "/N"]);
        assert!(found.is_empty(), "{found:?}");
        let found = joined_by("100", ["/N", "/P"]);
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn tied_lines_are_no_crossing() {
        // D+ and D- of U1 are on one net, which is SHORT-12
        let found = crate::testing::fingerprints(&super::Hs7, "short-12_pair_halves_tied");
        assert!(found.is_empty(), "{found:?}");
    }
}
