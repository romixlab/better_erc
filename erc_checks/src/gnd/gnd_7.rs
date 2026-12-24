//! `GND-7` Connector shield or case not bonded to the right ground

use super::{designators, links};
use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::is_zero_ohm;
use erc_analysis::conduction::Element;
use erc_analysis::connector::is_shell_pin;
use erc_analysis::power::{GroundKind, Joint};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Gnd7;

/// What the product's enclosure is, which decides where connector shields and case bonds go
const ENCLOSURE: Param = Param {
    name: "grounds.enclosure",
    default: 0.0,
    unit: "",
    doc: "none: plastic or no case, shields straight to GND; metal_ground: metal case bonded to GND, shields and case bonds straight to GND; metal_chassis: metal case on a chassis net, shields and case bonds straight to chassis, chassis joined to GND",
    choices: &["none", "metal_ground", "metal_chassis"],
};

static META: CheckMeta = CheckMeta {
    id: "GND-7",
    category: "GND",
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
    params: &[ENCLOSURE],
};

/// A signal-side ground: what a chassis is joined to
fn signal_ground(k: GroundKind) -> bool {
    matches!(
        k,
        GroundKind::Signal | GroundKind::Digital | GroundKind::Analog | GroundKind::Power
    )
}

/// How a shield or case bond net reaches the ground it must go to
enum Reach {
    /// On it, or joined to it by a net tie, jumper or 0 Ω
    Direct,
    /// Joined to it only through these resistors, capacitors, inductors or ferrites
    Through(Vec<PartId>),
    /// On a signal ground where the chassis is wanted
    Elsewhere,
    /// No ground at all: CONN-16 and USB-4 report a floating shell
    Nowhere,
}

impl Check for Gnd7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A chassis or earth net that no fitted part joins to a signal ground (floating; see [`meets_ground`]), and
    /// with `metal_chassis` one joined at more than one point ([`bonds`]); then each connector shell
    /// pin, and with a metal case each mounting-hole pad on a net, that does not reach its ground directly:
    /// `GND` for `none` and `metal_ground`, the chassis net for `metal_chassis`. A net tie, jumper or 0 Ω is
    /// direct; a resistor, capacitor, inductor or ferrite in series is a finding, which a project that wants one
    /// waives.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let enclosure = cx.choice(&META, ENCLOSURE.name);
        let chassis = enclosure == "metal_chassis";
        let mut out = Vec::new();
        for (net, g) in &power.grounds {
            if !matches!(g.kind, GroundKind::Chassis | GroundKind::Earth) {
                continue;
            }
            let bonds = bonds(cx, *net);
            if chassis && bonds.len() > 1 {
                let list: Vec<String> = bonds
                    .iter()
                    .map(|parts| {
                        parts
                            .iter()
                            .map(|p| b.part(*p).designator.as_str())
                            .collect::<Vec<_>>()
                            .join(" ‖ ")
                    })
                    .collect();
                out.push(
                    cx.finding(&META)
                        .net(*net)
                        .parts(bonds.iter().flatten().copied())
                        .message(format!(
                            "{} joins signal ground at {} points ({}): shield and ESD currents loop between them through the ground plane",
                            b.net(*net).name,
                            bonds.len(),
                            and_list(&list)
                        ))
                        .fix("keep one bond between the chassis net and GND, near the connectors")
                        .build(),
                );
            }
            if !bonds.is_empty() || meets_ground(cx, *net) {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .net(*net)
                    .message(format!(
                        "{} is joined to no signal ground: a floating shield does not shield and charges up until it arcs",
                        b.net(*net).name
                    ))
                    .fix("join the chassis net to GND at one point, with a net tie or 0 Ω near the connectors")
                    .build(),
            );
        }
        let mut bonds: BTreeMap<(PartId, NetId), Vec<PinId>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            let class = cx.classes().get(part);
            let hole = class == PartClass::MountingHole;
            if !(class.is_connector() || hole && enclosure != "none") {
                continue;
            }
            for p in &b.part(part).pins {
                let pin = b.pin(*p);
                if let Some(net) = pin.net
                    && (hole || is_shell_pin(pin))
                {
                    bonds.entry((part, net)).or_default().push(*p);
                }
            }
        }
        let wanted = if chassis { "the chassis net" } else { "GND" };
        for ((part, net), pins) in bonds {
            let what = if cx.classes().get(part) == PartClass::MountingHole {
                format!("case bond {}", designators(cx, [part]))
            } else {
                format!(
                    "shell of {} ({})",
                    designators(cx, [part]),
                    pin_list(cx, &pins)
                )
            };
            // The message names signal ground as GND: point at that net where the board has it
            let ground = (!chassis).then(|| b.net_by_name(wanted)).flatten();
            let f = cx
                .finding(&META)
                .net(net)
                .pins(pins.iter().copied())
                .related_nets(ground);
            let (f, how) = match reach(cx, net, chassis) {
                Reach::Direct | Reach::Nowhere => continue,
                Reach::Through(parts) => (
                    f.parts(parts.iter().copied()),
                    format!(
                        "reaches {wanted} only through {}",
                        designators(cx, parts.iter().copied())
                    ),
                ),
                Reach::Elsewhere => (f, format!("is on {}, not {wanted}", b.net(net).name)),
            };
            out.push(
                f.message(format!(
                    "the {what} {how}: with grounds.enclosure = {enclosure} it goes straight to {wanted}"
                ))
                .fix(if chassis {
                    "shield and case bond pins on the chassis net at the connector, the chassis joined to GND at one point; a project that wants a series part waives this finding"
                } else {
                    "shield and case bond pins straight on GND at the connector, with several vias; a project that wants a series part waives this finding"
                })
                .build(),
            );
        }
        out
    }
}

/// The bonds between the chassis or earth net `net` and the signal grounds: the parts across the same pair of
/// nets form one bond (R ‖ C), a part with more than two pins (an IC, a connector) is none
fn bonds(cx: &Ctx, net: NetId) -> Vec<Vec<PartId>> {
    let power = cx.power();
    let mut by_pair: BTreeMap<BTreeSet<NetId>, Vec<PartId>> = BTreeMap::new();
    for l in &power.ground_links {
        let signal = l
            .grounds
            .iter()
            .any(|o| power.grounds.get(o).is_some_and(|g| signal_ground(g.kind)));
        if l.joint != Joint::Part && l.grounds.contains(&net) && signal {
            by_pair.entry(l.grounds.clone()).or_default().push(l.part);
        }
    }
    by_pair.into_values().collect()
}

/// Whether a chassis or earth net meets a ground of the circuit: over net ties, closed jumpers and 0 Ω, then through
/// at most one resistor, capacitor, inductor or ferrite. The shield of an isolated port goes to the isolated ground,
/// so that one counts.
fn meets_ground(cx: &Ctx, net: NetId) -> bool {
    let power = cx.power();
    let circuit_ground = |n: NetId| {
        power
            .grounds
            .get(&n)
            .is_some_and(|g| !matches!(g.kind, GroundKind::Chassis | GroundKind::Earth))
    };
    let mut joined = BTreeSet::from([net]);
    let mut open = vec![net];
    while let Some(n) = open.pop() {
        for edge in cx.conduction().edges_at(n) {
            let far = edge.far(n);
            let short = match edge.element {
                Element::Short => true,
                Element::Resistor(ohms) => ohms == Some(0.0),
                Element::Capacitor(_) | Element::Inductor | Element::Ferrite => false,
                _ => continue,
            };
            if circuit_ground(far) {
                return true;
            }
            if short && joined.insert(far) {
                open.push(far);
            }
        }
    }
    false
}

/// How `net` reaches the ground it must go to: a chassis or earth net when `chassis`, else a signal ground
fn reach(cx: &Ctx, net: NetId, chassis: bool) -> Reach {
    let power = cx.power();
    let kind = |n: NetId| power.grounds.get(&n).map(|g| g.kind);
    let target = |n: NetId| {
        kind(n).is_some_and(|k| {
            if chassis {
                matches!(k, GroundKind::Chassis | GroundKind::Earth)
            } else {
                signal_ground(k)
            }
        })
    };
    if target(net) {
        return Reach::Direct;
    }
    if chassis && kind(net).is_some_and(signal_ground) {
        return Reach::Elsewhere;
    }
    let to_target = links(cx, net, &target);
    if to_target
        .iter()
        .any(|(p, _)| is_zero_ohm(cx.view(), cx.classes(), cx.values(), *p))
    {
        return Reach::Direct;
    }
    let mut through: Vec<PartId> = to_target
        .iter()
        .map(|(p, _)| *p)
        .filter(|p| {
            let c = cx.classes().get(*p);
            c.is_resistor()
                || c.is_capacitor()
                || matches!(c, PartClass::Inductor | PartClass::FerriteBead)
        })
        .collect();
    through.dedup();
    if through.is_empty() {
        Reach::Nowhere
    } else {
        Reach::Through(through)
    }
}

inventory::submit!(Registered(&Gnd7));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::fingerprints_with;

    fn found(enclosure: &str) -> Vec<String> {
        let mut opts = RunOptions::default();
        opts.config
            .set_text("grounds.enclosure", enclosure)
            .expect("a word of grounds.enclosure");
        fingerprints_with(&super::Gnd7, "gnd-7_chassis_ground", &opts)
    }

    // J1's shell on GND, J2's on Chassis, which R1 (1M) and C2 (4.7n) join to GND; J3's on SHIELD_ETH, joined to
    // nothing; H1 on GND, H2 on Chassis
    #[test]
    fn plastic_case() {
        assert_eq!(
            found("none"),
            [
                "GND-7:net /SHIELD_ETH",
                "GND-7:net Chassis|part C2|part R1|pin J2.S1"
            ]
        );
        assert_eq!(
            crate::testing::fingerprints(&super::Gnd7, "gnd-7_chassis_ground"),
            found("none"),
            "none is the default"
        );
    }

    #[test]
    fn metal_case_on_ground() {
        assert_eq!(
            found("metal_ground"),
            [
                "GND-7:net /SHIELD_ETH",
                "GND-7:net Chassis|part C2|part R1|pin H2.1",
                "GND-7:net Chassis|part C2|part R1|pin J2.S1"
            ]
        );
    }

    #[test]
    fn chassis_bonded_once() {
        let mut opts = RunOptions::default();
        opts.config
            .set_text("grounds.enclosure", "metal_chassis")
            .expect("a word of grounds.enclosure");
        assert_eq!(
            fingerprints_with(&super::Gnd7, "gnd-7_two_bonds", &opts),
            ["GND-7:net Chassis|part C1|part R1|part R2"]
        );
        assert_eq!(
            crate::testing::fingerprints(&super::Gnd7, "gnd-7_two_bonds"),
            Vec::<String>::new(),
            "only metal_chassis counts bonds"
        );
    }

    #[test]
    fn shields_of_isolated_ports() {
        // CAN_SHLD_B stops at the open jumper JP2. Right: CAN_SHLD_A goes over the closed JP1 and C1 to GND_ISO
        assert_eq!(
            crate::testing::fingerprints(&super::Gnd7, "gnd-7_isolated_shields"),
            ["GND-7:net /CAN_SHLD_B"]
        );
    }

    #[test]
    fn metal_case_on_chassis() {
        assert_eq!(
            found("metal_chassis"),
            [
                "GND-7:net /SHIELD_ETH",
                "GND-7:net GND|pin H1.1",
                "GND-7:net GND|pin J1.S1"
            ]
        );
    }
}
