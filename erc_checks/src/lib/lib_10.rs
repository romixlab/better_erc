//! `LIB-10` Exposed pad not connected, or connected when it must float

use crate::gnd::isolation::{Isolation, circuit_grounds, has_barrier};
use crate::meta::*;
use crate::package_pins::{ExposedPad, Wanted, connected, exposed_pads};
use crate::required::joined;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_analysis::power::{GroundKind, NameRole, read_name};
use erc_model::part_data::RequiredTo;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Lib10;

static META: CheckMeta = CheckMeta {
    id: "LIB-10",
    category: "LIB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &["WIRE-8"],
    params: &[],
};

/// The place the datasheet ties the pad to
struct Goal {
    /// `ground`, `a supply`, or the pins
    text: String,
    pins: Vec<PinId>,
    /// The grounds of the part's other pins, when the pad belongs on ground; none for a part with an isolation
    /// barrier inside, whose pad may be on either side
    own: BTreeSet<NetId>,
}

impl Goal {
    /// `None` when the symbol lacks the pin the pad belongs on
    fn of(cx: &Ctx, part: PartId, pad: &[PinId], to: &RequiredTo) -> Option<Goal> {
        Some(match to {
            RequiredTo::Ground => {
                let mut others = cx.board().part(part).pins.clone();
                others.retain(|p| !pad.contains(p));
                Goal {
                    text: "ground".to_owned(),
                    pins: Vec::new(),
                    own: if has_barrier(cx, part) {
                        BTreeSet::new()
                    } else {
                        circuit_grounds(cx, &others)
                    },
                }
            }
            RequiredTo::Supply => Goal {
                text: "a supply".to_owned(),
                pins: Vec::new(),
                own: BTreeSet::new(),
            },
            RequiredTo::Pin(name) => {
                let pins = named_pins(cx.view(), part, std::slice::from_ref(name));
                if pins.is_empty() {
                    return None;
                }
                Goal {
                    text: format!("the net of {}", pin_list(cx, &pins)),
                    pins,
                    own: BTreeSet::new(),
                }
            }
        })
    }

    /// Whether `net` is a ground, and an isolation barrier keeps it apart from the part's other grounds
    fn across(&self, cx: &Ctx, isolation: &Isolation, net: NetId) -> bool {
        let mut grounds = joined(cx, [net], false);
        grounds.retain(|n| cx.power().is_ground(*n));
        !grounds.is_empty() && grounds.iter().all(|g| isolation.across(&self.own, *g))
    }

    /// Whether `net` is there, directly or through a part without resistance
    fn reached(&self, cx: &Ctx, to: &RequiredTo, net: NetId) -> bool {
        joined(cx, [net], false).iter().any(|n| match to {
            RequiredTo::Ground => cx.power().is_ground(*n),
            RequiredTo::Supply => cx.power().is_rail(*n),
            RequiredTo::Pin(_) => self.pins.iter().any(|p| cx.board().pin(*p).net == Some(*n)),
        })
    }
}

/// A pad pin named as a ground: WIRE-14 reports it off the ground nets
fn ground_named(cx: &Ctx, pin: PinId) -> bool {
    match read_name(&cx.board().pin(pin).name, false).role {
        NameRole::Ground(kind) => !matches!(kind, GroundKind::Chassis | GroundKind::Earth),
        _ => false,
    }
}

/// The finding on `pins` of a pad, on `nets` when they are connected
fn finding(
    cx: &Ctx,
    part: PartId,
    pad: &ExposedPad,
    pins: Vec<PinId>,
    nets: BTreeSet<NetId>,
    goal: Option<&Goal>,
    across: bool,
) -> Finding {
    let b = cx.board();
    let is = if pins.len() == 1 { "is" } else { "are" };
    let state = if nets.is_empty() {
        "not connected".to_owned()
    } else {
        let names: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
        format!("on {}", and_list(&names))
    };
    let (wants, stated, fix) = match goal {
        Some(goal) if across => {
            let own: Vec<&str> = goal.own.iter().map(|n| b.net(*n).name.as_str()).collect();
            (
                format!(
                    "the datasheet requires the exposed pad on ground, and the part's other ground pins are on {}, across the isolation barrier",
                    and_list(&own)
                ),
                format!("tied to {}", goal.text),
                "connect the pad to the ground of the part's other ground pins",
            )
        }
        Some(goal) => (
            format!("the datasheet requires the exposed pad on {}", goal.text),
            format!("tied to {}", goal.text),
            "connect the pad where the datasheet asks, and solder it",
        ),
        None => (
            "the datasheet asks to leave the exposed pad open".to_owned(),
            "left open".to_owned(),
            "take the pad off the net and put a no-connect flag on it",
        ),
    };
    cx.finding(&META)
        .part(part)
        .message(format!("{} {is} {state}; {wants}", pin_list(cx, &pins)))
        .pins(pins)
        .nets(nets)
        .related_pins(goal.into_iter().flat_map(|g| g.pins.iter().copied()))
        .related_nets(
            goal.filter(|_| across)
                .into_iter()
                .flat_map(|g| g.own.iter().copied()),
        )
        .fact(
            "exposed pad",
            format!("{stated} ({})", pad.doc),
            pad.source.clone(),
        )
        .fix(fix)
        .build()
}

/// What is wrong with one pad
fn judge(cx: &Ctx, isolation: &Isolation, part: PartId, pad: &ExposedPad) -> Vec<Finding> {
    let mut open = Vec::new();
    let mut wrong = Vec::new();
    let mut nets = BTreeSet::new();
    let mut across = Vec::new();
    let mut across_nets = BTreeSet::new();
    let goal = match pad.wanted {
        Wanted::Free => return Vec::new(),
        Wanted::Open => {
            for pin in &pad.pins {
                if let Some(net) = connected(cx, *pin, &pad.pins) {
                    wrong.push(*pin);
                    nets.insert(net);
                }
            }
            None
        }
        Wanted::Tied(to) => {
            let Some(goal) = Goal::of(cx, part, &pad.pins, to) else {
                return Vec::new();
            };
            for pin in &pad.pins {
                match connected(cx, *pin, &pad.pins) {
                    Some(net) if goal.across(cx, isolation, net) => {
                        across.push(*pin);
                        across_nets.insert(net);
                    }
                    Some(net) if goal.reached(cx, to, net) => {}
                    Some(_) if *to == RequiredTo::Ground && ground_named(cx, *pin) => {}
                    Some(net) => {
                        wrong.push(*pin);
                        nets.insert(net);
                    }
                    // A pad with a no-connect flag is WIRE-9's
                    None if cx.board().pin(*pin).no_connect => {}
                    None => open.push(*pin),
                }
            }
            Some(goal)
        }
    };
    let mut out = Vec::new();
    if !open.is_empty() {
        let nets = BTreeSet::new();
        out.push(finding(cx, part, pad, open, nets, goal.as_ref(), false));
    }
    if !wrong.is_empty() {
        out.push(finding(cx, part, pad, wrong, nets, goal.as_ref(), false));
    }
    if !across.is_empty() {
        let goal = goal.as_ref();
        out.push(finding(cx, part, pad, across, across_nets, goal, true));
    }
    out
}

impl Check for Lib10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The exposed pads of fitted parts whose data says where the pad goes: open or on another net where it must be
    /// tied, on the ground of the other isolated side, on any net where it must stay open
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let isolation = Isolation::of(cx);
        cx.view()
            .fitted_components()
            .flat_map(|part| {
                exposed_pads(cx, part)
                    .iter()
                    .flat_map(|pad| judge(cx, &isolation, part, pad))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib10));

#[cfg(test)]
mod tests {
    #[test]
    fn pads_on_the_wrong_net() {
        // U1: open; U2: on a signal; U5: tied although it must stay open; U8: on GND, the other side of the isolator
        // U10 from its ground pin. Right: U9 on GND_ISO like its ground pin, U3 on ground, U4 on ground through a net
        // tie's 0 Ω, U6 open. U7: open with a no-connect flag, which is WIRE-9's
        let found = crate::testing::fingerprints(&super::Lib10, "lib-10_exposed_pads");
        assert_eq!(
            found,
            [
                "LIB-10:net /PAD_NET|part U2|pin U2.17",
                "LIB-10:net GND|part U5|pin U5.29",
                "LIB-10:net GND|part U8|pin U8.17",
                "LIB-10:part U1|pin U1.17",
            ],
            "{found:?}"
        );
    }
}
