//! `USB-6` USB host port with less than 120 µF bulk on VBUS

use super::usb_vbus::{cc_pulls, joined, load_switches, power_inputs};
use super::usb_vbus_ports::pd_controllers;
use super::{port_role, vbus_nets};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::connector::{TypeCPin, is_plug, type_c_pin};
use erc_analysis::feed::{LinkKind, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::supply::{caps_to_ground, part_rails};
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, Unit};
use std::collections::BTreeSet;

pub struct Usb6;

static META: CheckMeta = CheckMeta {
    id: "USB-6",
    category: "USB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "bulk_min",
            default: 120e-6,
            unit: "F",
            doc: "the least capacitance on VBUS of the host ports that share one supply",
            choices: &[],
        },
        Param {
            name: "pd_bulk_min",
            default: 10e-6,
            unit: "F",
            doc: "the least capacitance on VBUS of a USB Power Delivery source port that shares its supply with no other port",
            choices: &[],
        },
    ],
};

/// How far below its limit a sum still passes, as a fraction: the rounding of adding up capacitors
const ROUNDING: f64 = 1e-9;

/// A host port: a connector that hands out VBUS and carries USB data
struct Port {
    part: PartId,
    /// The nets joined to its VBUS contacts
    own: BTreeSet<NetId>,
    /// The nets in front of the switch that feeds them
    supply: BTreeSet<NetId>,
    /// Whether bulk in front of the switch counts: a Type-C port keeps it there
    type_c: bool,
}

/// Host ports that share a supply
struct Group {
    nets: BTreeSet<NetId>,
    ports: Vec<Port>,
}

impl Group {
    /// The parts that make the group a USB Power Delivery source on a supply of its own; empty for any other group
    fn lone_pd_source(&self, cx: &Ctx) -> BTreeSet<PartId> {
        match self.ports.as_slice() {
            [port] => pd_controllers(cx, port.part),
            _ => BTreeSet::new(),
        }
    }
}

/// Whether a USB 2.0 data contact of a connector goes to another part
fn has_data(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    b.part(part).pins.iter().map(|p| b.pin(*p)).any(|p| {
        let data = matches!(
            type_c_pin(p),
            Some(TypeCPin::Dp { .. } | TypeCPin::Dn { .. })
        ) || matches!(
            p.name.to_uppercase().as_str(),
            "D+" | "D-" | "DP" | "DM" | "DN"
        );
        data && p
            .net
            .is_some_and(|n| net_pins(b, n).any(|q| b.pin(q).part != part))
    })
}

/// The nets in front of the load switch, transistor, switch or diode that feeds one of `own`
fn supply_nets(cx: &Ctx, own: &BTreeSet<NetId>) -> BTreeSet<NetId> {
    let feeds = cx.feeds();
    let mut from = BTreeSet::new();
    for net in own {
        for s in feeds.sources_on(*net) {
            if s.kind == SourceKind::LoadSwitch {
                from.extend(part_rails(cx.view(), cx.power(), s.part));
            }
        }
        for l in feeds.links_at(*net) {
            if !matches!(
                l.kind,
                LinkKind::Transistor | LinkKind::Switch | LinkKind::Diode
            ) {
                continue;
            }
            let far = if l.a == *net { l.b } else { l.a };
            if l.other(far) == Some(*net) {
                from.insert(far);
            }
        }
    }
    let mut supply = joined(cx, from, true);
    supply.retain(|n| !own.contains(n));
    supply
}

/// The fitted host ports: a Type-A receptacle that on-board power, a barrel jack or a battery supplies, and a Type-C
/// connector with no pull-down on CC that sources VBUS, shown by an Rp or by a load switch that only drives VBUS
fn host_ports(cx: &Ctx) -> Vec<Port> {
    let b = cx.board();
    let mut out = Vec::new();
    for part in cx.view().fitted_components() {
        let PartClass::Connector { kind: Some(kind) } = cx.classes().get(part) else {
            continue;
        };
        let type_c = match kind {
            ConnectorKind::UsbA if !is_plug(b, part) => false,
            ConnectorKind::UsbC => true,
            _ => continue,
        };
        let vbus = vbus_nets(cx, part);
        if vbus.is_empty() || !has_data(cx, part) {
            continue;
        }
        let own = joined(cx, vbus, true);
        let supply = supply_nets(cx, &own);
        let role = port_role(cx, part, &BTreeSet::new());
        let host = if type_c {
            let cc = cc_pulls(cx, part);
            cc.down.is_empty()
                && role.sources
                && (!cc.up.is_empty() || (!role.sinks && !load_switches(cx, &own).is_empty()))
        } else {
            role.sources
                || !power_inputs(cx, &own).is_empty()
                || !power_inputs(cx, &supply).is_empty()
        };
        if host {
            out.push(Port {
                part,
                own,
                supply,
                type_c,
            });
        }
    }
    out
}

/// The host ports by the supply they share
fn groups(cx: &Ctx) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for port in host_ports(cx) {
        let mut nets: BTreeSet<NetId> = port.own.union(&port.supply).copied().collect();
        let mut ports = vec![port];
        let (touching, rest): (Vec<Group>, Vec<Group>) =
            groups.into_iter().partition(|g| !g.nets.is_disjoint(&nets));
        groups = rest;
        for g in touching {
            nets.extend(g.nets);
            ports.extend(g.ports);
        }
        groups.push(Group { nets, ports });
    }
    groups
}

impl Check for Usb6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The capacitors to ground on VBUS of the host ports that share a supply, added up: less than `bulk_min` is a
    /// finding, for a Power Delivery source alone on its supply less than `pd_bulk_min`. A group with a
    /// capacitor whose value does not read is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for group in groups(cx) {
            let pd = group.lone_pd_source(cx);
            let (limit, fix) = if pd.is_empty() {
                (
                    "bulk_min",
                    "120 µF or more of low-ESR bulk on VBUS close to the connectors; for a Type-C port, in front of its VBUS switch",
                )
            } else {
                (
                    "pd_bulk_min",
                    "10 µF or more on the supply of the port, in front of its VBUS switch",
                )
            };
            let min = cx.param(&META, limit);
            let mut counted: BTreeSet<NetId> = BTreeSet::new();
            for p in &group.ports {
                counted.extend(&p.own);
                if p.type_c {
                    counted.extend(&p.supply);
                }
            }
            let caps: BTreeSet<PartId> = counted
                .iter()
                .flat_map(|n| caps_to_ground(cx.view(), cx.classes(), cx.power(), *n))
                .collect();
            let Some(values) = caps
                .iter()
                .map(|c| cx.values().get(*c).value)
                .collect::<Option<Vec<f64>>>()
            else {
                continue;
            };
            let total: f64 = values.iter().sum();
            if total >= min * (1.0 - ROUNDING) {
                continue;
            }
            let has = if caps.is_empty() {
                "no capacitor".to_owned()
            } else {
                format!(
                    "only {} ({})",
                    format_si(total, Unit::Farad),
                    designators(cx, caps.iter().copied())
                )
            };
            let names = designators(cx, group.ports.iter().map(|p| p.part));
            let who = if group.ports.len() == 1 {
                format!("USB host port {names} has {has} on its supply")
            } else {
                format!("USB host ports {names} share a supply and have {has} on it together")
            };
            let mut f = cx
                .finding(&META)
                .parts(group.ports.iter().map(|p| p.part))
                .nets(group.ports.iter().flat_map(|p| vbus_nets(cx, p.part)))
                .related_parts(caps.iter().copied())
                .related_parts(pd)
                .message(format!(
                    "{who}, less than {}: a device's own 10 µF charges from it at attach and the voltage droops",
                    format_si(min, Unit::Farad)
                ));
            for (cap, value) in caps.iter().zip(&values) {
                if let Some(source) = &cx.values().get(*cap).source {
                    f = f.fact(
                        &b.part(*cap).designator,
                        format_si(*value, Unit::Farad),
                        source.clone(),
                    );
                }
            }
            out.push(
                f.fact(
                    limit,
                    format_si(min, Unit::Farad),
                    cx.param_source(&META, limit),
                )
                .fix(fix)
                .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Usb6));

#[cfg(test)]
mod tests {
    #[test]
    fn little_bulk() {
        // J1 has 10 µF after its switch, J2 and J3 share a supply with 57 µF together, J7 (Type-C, Rp) 20 µF on both
        // sides of its switch; J4 (150 µF), J5 (Type-C, 150 µF in front of its switch), J6 (a sink) quiet.
        // Power Delivery sources alone on their supplies: J9 with 5.7 µF, J8 with 14.7 µF quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Usb6, "usb-6_host_bulk"),
            [
                "USB-6:net /VBUS_1|part J1",
                "USB-6:net /VBUS_2|net /VBUS_3|part J2|part J3",
                "USB-6:net /VBUS_7|part J7",
                "USB-6:net /VBUS_9|part J9"
            ]
        );
    }
}
