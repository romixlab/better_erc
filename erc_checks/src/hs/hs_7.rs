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
    crossed: BTreeSet<Crossed>,
    /// The contacts that reach the pin of their own line, and over how many parts
    straight: BTreeMap<PinId, usize>,
}

/// A contact that reaches the pin of the other line
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Crossed {
    contact: PinId,
    pin: PinId,
    /// Whether a switch is on the way
    switched: bool,
    /// How many parts are on the way
    parts: usize,
}

impl AtIc {
    /// Whether the contact is on its own line all the same: a switch is there to exchange the lines, or its own pin is
    /// nearer, and a resistor between D+ and D- leads on to the other one
    fn is_right(&self, crossed: &Crossed) -> bool {
        self.straight
            .get(&crossed.contact)
            .is_some_and(|own| crossed.switched || *own < crossed.parts)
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
    /// pin of the IC is there to exchange the lines. A contact with its own pin nearer is right too.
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
                            let own = at.straight.entry(cp).or_insert(path.edges.len());
                            *own = path.edges.len().min(*own);
                        } else {
                            at.crossed.insert(Crossed {
                                contact: cp,
                                pin,
                                switched,
                                parts: path.edges.len(),
                            });
                        }
                    }
                }
            }
            for (ic, at) in ics {
                let wrong: Vec<(PinId, PinId)> = at
                    .crossed
                    .iter()
                    .filter(|crossed| !at.is_right(crossed))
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
}
