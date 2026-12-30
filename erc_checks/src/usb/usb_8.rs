//! `USB-8` CC resistor against the port role

use super::usb_14::hubs;
use super::usb_vbus::{cc_pulls, joined, load_switches, regulators};
use super::usb_vbus_ports::{cc_controllers, cc_lines};
use super::{PortRole, cc_path, port_role, two_way, type_c, vbus_nets};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind, is_output_name};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::class::RegulatorKind;
use erc_model::{PartClass, PartId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Usb8;

static META: CheckMeta = CheckMeta {
    id: "USB-8",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[
        Param {
            name: "rd",
            default: 5100.0,
            unit: "ohm",
            doc: "the sink termination Rd",
            choices: &[],
        },
        Param {
            name: "tolerance",
            default: 0.2,
            unit: "",
            doc: "how far a pull-down may be from `rd` and still be an Rd, as a fraction",
            choices: &[],
        },
        Param {
            name: "rp_max",
            default: 100e3,
            unit: "ohm",
            doc: "the largest pull-up taken for an Rp (56 kΩ is the largest the standard has)",
            choices: &[],
        },
    ],
};

/// A battery charger that may drive VBUS itself: its symbol says OTG or boost, or that it works both ways
fn may_boost(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    if cx.classes().get(part)
        != (PartClass::Regulator {
            kind: Some(RegulatorKind::Charger),
        })
    {
        return false;
    }
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    two_way(b, part)
        || [
            symbol.map_or("", |s| s.description.as_str()),
            symbol.map_or("", |s| s.keywords.as_str()),
            p.field("Description").unwrap_or(""),
        ]
        .iter()
        .any(|t| {
            let t = t.to_lowercase();
            t.contains("otg") || t.contains("boost")
        })
}

/// Whether something other than the port may supply its VBUS: another connector or a battery on the nets around it,
/// a converter's switching node, an output of an IC of unknown kind, or a charger that can boost
fn other_supply(cx: &Ctx, connector: PartId, role: &PortRole) -> bool {
    let b = cx.board();
    let feeds = cx.feeds();
    let pass =
        |l: &Link| l.kind != LinkKind::Resistor || l.ohms.is_some_and(|o| o <= MAX_FEED_OHMS);
    role.parts.iter().any(|p| may_boost(cx, *p))
        || feeds
            .region(vbus_nets(cx, connector), &pass)
            .into_keys()
            .any(|net| {
                cx.power().switching_nodes.contains(&net)
                    || feeds.sources_on(net).iter().any(|s| {
                        s.part != connector
                            && matches!(s.kind, SourceKind::Connector | SourceKind::Battery)
                    })
                    || net_pins(b, net).map(|p| b.pin(p)).any(|p| {
                        cx.fitted(p.part)
                            && cx.classes().get(p.part).is_ic()
                            && is_output_name(&p.name)
                    })
            })
}

/// The resistors among `pulls` whose value `accept`s; one whose value does not read is left out
fn matching(
    pulls: &BTreeMap<PartId, Option<f64>>,
    accept: impl Fn(f64) -> bool,
) -> Vec<(PartId, f64)> {
    pulls
        .iter()
        .filter_map(|(part, ohms)| ohms.filter(|v| accept(*v)).map(|v| (*part, v)))
        .collect()
}

/// A termination that contradicts the port's role
enum Wrong {
    /// Rp on a port that only sinks
    Rp(Vec<(PartId, f64)>),
    /// Rd on a port that only sources
    Rd(Vec<(PartId, f64)>),
}

/// What a port is, by its power circuit or by the hub behind it, and the termination that contradicts it
struct Judged {
    /// `only sinks VBUS (VBUS feeds U4)`
    claim: String,
    parts: Vec<PartId>,
    wrong: Wrong,
}

/// The wrong termination of Type-C connector `connector`
fn judged(cx: &Ctx, connector: PartId) -> Option<Judged> {
    let Some(role) = shown_role(cx, connector) else {
        return behind_hub(cx, connector);
    };
    let pulls = cc_pulls(cx, connector);
    let (does, found, wrong) = if role.sinks {
        let rp_max = cx.param(&META, "rp_max");
        let rp = matching(&pulls.up, |v| v <= rp_max);
        ("only sinks VBUS", !rp.is_empty(), Wrong::Rp(rp))
    } else {
        let rd = matching(&pulls.down, |v| is_rd(cx, v));
        ("only sources VBUS", !rd.is_empty(), Wrong::Rd(rd))
    };
    if !found {
        return None;
    }
    Some(Judged {
        claim: format!("{does} ({})", role.why.join("; ")),
        parts: role.parts,
        wrong,
    })
}

/// The wrong termination of a connector on a hub's data lines. The host is at the upstream port, which takes Rd, and a
/// device at a downstream port, which takes Rp. Left out: a line with a CC controller, which can swap the roles, and
/// one with both kinds of resistor (`USB-7`).
fn behind_hub(cx: &Ctx, connector: PartId) -> Option<Judged> {
    let pulls = cc_pulls(cx, connector);
    if pulls.up.is_empty() == pulls.down.is_empty()
        || cc_lines(cx, connector)
            .into_iter()
            .any(|(_, net)| !cc_controllers(cx, &cc_path(cx, net)).is_empty())
    {
        return None;
    }
    let (mut upstream, mut downstream) = (BTreeSet::new(), BTreeSet::new());
    for hub in hubs(cx) {
        if !cx.fitted(hub.part) {
            continue;
        }
        if hub
            .reached(cx, &hub.data.upstream)
            .connectors
            .contains(&connector)
        {
            upstream.insert(hub.part);
        }
        for lines in &hub.data.ports {
            let port = hub.reached(cx, lines);
            // Lines that also go to an MCU or another hub may be switched over to it, with the MCU as the device
            if port.connectors.contains(&connector) {
                if !port.devices.is_empty() {
                    return None;
                }
                downstream.insert(hub.part);
            }
        }
    }
    let name = |hubs: &BTreeSet<PartId>| designators(cx, hubs.iter().copied());
    match (upstream.is_empty(), downstream.is_empty()) {
        (false, true) => {
            let rp_max = cx.param(&META, "rp_max");
            let rp = matching(&pulls.up, |v| v <= rp_max);
            (!rp.is_empty()).then(|| Judged {
                claim: format!("faces a host (upstream port of {})", name(&upstream)),
                parts: upstream.iter().copied().collect(),
                wrong: Wrong::Rp(rp),
            })
        }
        (true, false) => {
            let rd = matching(&pulls.down, |v| is_rd(cx, v));
            (!rd.is_empty()).then(|| Judged {
                claim: format!("faces a device (downstream port of {})", name(&downstream)),
                parts: downstream.iter().copied().collect(),
                wrong: Wrong::Rd(rd),
            })
        }
        _ => None,
    }
}

/// Whether a pull-down is an Rd
fn is_rd(cx: &Ctx, ohms: f64) -> bool {
    let (rd, tol) = (cx.param(&META, "rd"), cx.param(&META, "tolerance"));
    (ohms - rd).abs() <= rd * tol
}

/// The one role that a connector's power circuit shows. The role never comes from the CC resistors. A port that could
/// do both, or whose VBUS is joined to a regulator's rail (`BKF-11`), shows none.
fn shown_role(cx: &Ctx, connector: PartId) -> Option<PortRole> {
    let role = port_role(cx, connector, &BTreeSet::new());
    let is_shown = match (role.sinks, role.sources) {
        (true, false) => !other_supply(cx, connector, &role),
        (false, true) => {
            let own = joined(cx, vbus_nets(cx, connector), true);
            !load_switches(cx, &own).is_empty() && regulators(cx, &own).is_empty()
        }
        _ => false,
    };
    is_shown.then_some(role)
}

impl Check for Usb8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each Type-C connector whose power circuit shows one role: no pull-up on CC when VBUS only feeds the board, no
    /// Rd when a load switch only drives VBUS. Where it shows none, the hub on the data lines says which way it faces.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            let Some(Judged {
                claim,
                parts,
                wrong,
            }) = judged(cx, connector)
            else {
                continue;
            };
            let j = &b.part(connector).designator;
            let (resistors, message, fix, params) = match wrong {
                Wrong::Rp(r) => {
                    let names = designators(cx, r.iter().map(|(p, _)| *p));
                    let message = format!(
                        "Type-C {j} {claim}, but CC has the pull-up {names} (Rp): the port looks \
                         like a source, and a real source facing it never turns VBUS on"
                    );
                    (
                        r,
                        message,
                        "5.1 kΩ from each CC pin to GND (Rd) in place of the pull-up",
                        ["rp_max"].as_slice(),
                    )
                }
                Wrong::Rd(r) => {
                    let names = designators(cx, r.iter().map(|(p, _)| *p));
                    let message = format!(
                        "Type-C {j} {claim}, but CC has the pull-down {names} (Rd): the port \
                         looks like a sink and never sees a device attach"
                    );
                    (
                        r,
                        message,
                        "a pull-up on each CC pin (Rp: 56 kΩ to 5 V for the default current) in place of Rd",
                        ["rd", "tolerance"].as_slice(),
                    )
                }
            };
            let mut f = cx
                .finding(&META)
                .part(connector)
                .parts(resistors.iter().map(|(p, _)| *p))
                .related_parts(parts)
                .related_nets(vbus_nets(cx, connector))
                .message(message)
                .fix(fix);
            for (part, ohms) in &resistors {
                if let Some(source) = &cx.values().get(*part).source {
                    f = f.fact(
                        &b.part(*part).designator,
                        format_si(*ohms, Unit::Ohm),
                        source.clone(),
                    );
                }
            }
            for name in params {
                let value = cx.param(&META, name);
                let shown = if *name == "tolerance" {
                    value.to_string()
                } else {
                    format_si(value, Unit::Ohm)
                };
                f = f.fact(*name, shown, cx.param_source(&META, name));
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Usb8));

#[cfg(test)]
mod tests {
    #[test]
    fn terminations_against_role() {
        // J1 (sink) has Rp, J2 (source behind a load switch) has Rd; J3 (sink, Rd), J4 (source, Rp), J5 (behind a
        // bidirectional switch) and J6 (its rail also comes from a barrel jack) quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Usb8, "usb-8_cc_role"),
            [
                "USB-8:part J1|part R11|part R12",
                "USB-8:part J2|part R21|part R22"
            ]
        );
    }

    #[test]
    fn a_port_on_a_linked_board() {
        // The regulators that make J2 and J3 of the linked board sinks are on the host. J2 has Rp; J3 has Rd
        let found = crate::testing::fingerprints(&super::Usb8, "usb-8_linked_board");
        assert_eq!(
            found,
            ["USB-8:part usb/J2|part usb/R1|part usb/R2"],
            "{found:?}"
        );
    }

    #[test]
    fn a_series_resistor_is_no_pull_up() {
        // The sink J2 has 22 Ω in each CC line to a UCPD, and a strap resistor behind the one of CC1
        let found = crate::testing::fingerprints(&super::Usb8, "usb-20_dead_battery");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn ports_of_a_hub() {
        // J1 faces the host and has Rp, J2 faces a device and has Rd. Right: J3 (Rd) upstream and J4 (Rp) downstream of
        // the hub U2
        let found = crate::testing::fingerprints(&super::Usb8, "usb-8_hub_ports");
        assert_eq!(
            found,
            [
                "USB-8:part J1|part R1|part R2",
                "USB-8:part J2|part R3|part R4"
            ],
            "{found:?}"
        );
    }

    /// The findings on a port with Rd at the downstream port of a hub, with a regulator on this net
    fn downstream_with_rd(regulator_on: &str) -> Vec<String> {
        const P: &str = "passive";
        const IO: &str = "bidirectional";
        const IN: &str = "power_in";
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector:USB_C_Receptacle_USB2.0_16P",
                "USB_C_Receptacle",
                &[
                    ("GND", P, "GND"),
                    ("VBUS", P, "/VIN"),
                    ("CC1", IO, "/CC1"),
                    ("D1+", IO, "/D_P"),
                    ("D1-", IO, "/D_N"),
                ],
            ),
            (
                "U1",
                "Interface_USB:USB2514B_Bi",
                "USB2514B",
                &[
                    ("USBDP_DN1", IO, "/D_P"),
                    ("USBDM_DN1", IO, "/D_N"),
                    ("VDD33", IN, "+3V3"),
                    ("VSS", IN, "GND"),
                ],
            ),
            (
                "U2",
                "Regulator_Linear:LDO",
                "LDO",
                &[
                    ("VIN", IN, regulator_on),
                    ("GND", IN, "GND"),
                    ("VOUT", "power_out", "+3V3"),
                ],
            ),
            (
                "R1",
                "Device:R",
                "5.1k",
                &[("1", P, "/CC1"), ("2", P, "GND")],
            ),
            ("C1", "Device:C", "1u", &[("1", P, "/VIN"), ("2", P, "GND")]),
        ]);
        crate::run_with(&[&super::Usb8], &design, &crate::RunOptions::default())
            .unwrap()
            .findings
            .into_iter()
            .map(|f| f.message)
            .collect()
    }

    #[test]
    fn the_power_circuit_goes_before_the_hub() {
        let found = downstream_with_rd("/OTHER");
        let [found] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert!(
            found.contains("faces a device (downstream port of U1)"),
            "{found}"
        );
        // VBUS feeds the board: a port that takes power has Rd, whatever its data lines go to
        let found = downstream_with_rd("/VIN");
        assert!(found.is_empty(), "{found:?}");
    }
}
