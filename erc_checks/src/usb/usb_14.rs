//! `USB-14` USB hub straps or VBUS detect not per the datasheet

use super::hub_modes::{
    charging_ports, disabled_ports, half_disabled_ports, inverted_switches, power_mode,
};
use super::usb_vbus::joined;
use super::usb_vbus_ports::usb_kind;
use crate::boot::boot_pins::{Level, level};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::part_data::{PartEntry, UsbHub};
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Usb14;

static META: CheckMeta = CheckMeta {
    id: "USB-14",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &["HS-4", "LOGIC-8"],
    params: &[],
};

/// Most series parts between a hub's data line and the connector or device at its end
const LINE: Limits = Limits {
    parts_max: 3,
    stop_at_power: true,
};

/// Most converters followed from the hub's supply back to VBUS
const CONVERTERS_MAX: usize = 4;

/// A hub on the board
pub(super) struct Hub<'a> {
    pub part: PartId,
    pub data: &'a UsbHub,
    entry: &'a PartEntry,
}

/// What the data lines of a port reach
#[derive(Default)]
pub(super) struct Reached {
    /// USB connectors
    pub connectors: BTreeSet<PartId>,
    /// MCUs, SoCs, FPGAs and other hubs
    pub devices: BTreeSet<PartId>,
}

impl Check for Usb14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each hub with part data: the VBUS detect input, the mode and strap pins that nothing holds, and what the
    /// straps say of the soldered ports, the supply, the ports that are off and those that charge, and the switches that turn on with the
    /// wrong level
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        hubs(cx)
            .flat_map(|hub| {
                [
                    vbus_detect(cx, &hub),
                    open_straps(cx, &hub),
                    soldered_ports(cx, &hub),
                    power_mode(cx, &hub),
                    disabled_ports(cx, &hub),
                    charging_ports(cx, &hub),
                    half_disabled_ports(cx, &hub),
                    inverted_switches(cx, &hub),
                ]
            })
            .flatten()
            .collect()
    }
}

/// The hubs of the board that have part data
pub(super) fn hubs<'c>(cx: &'c Ctx) -> impl Iterator<Item = Hub<'c>> {
    cx.part_data().entries.iter().filter_map(|(part, entry)| {
        Some(Hub {
            part: *part,
            data: entry.data.usb_hub.as_ref()?,
            entry,
        })
    })
}

impl Hub<'_> {
    pub fn pin(&self, cx: &Ctx, name: &str) -> Option<PinId> {
        match named_pins(cx.view(), self.part, &[name.to_owned()])[..] {
            [pin] => Some(pin),
            _ => None,
        }
    }

    /// What holds a pin without firmware; nothing for one without a net
    fn level(&self, cx: &Ctx, pin: PinId) -> Level {
        cx.board()
            .pin(pin)
            .net
            .map(|net| level(cx, net))
            .unwrap_or_default()
    }

    /// Whether resistors hold a strap high; `None` for one pulled both ways, held by nothing or by another part
    pub fn reads(&self, cx: &Ctx, name: &str) -> Option<bool> {
        let held = self.level(cx, self.pin(cx, name)?);
        match (held.up.is_empty(), held.down.is_empty()) {
            (false, true) => Some(true),
            (true, false) => Some(false),
            _ => None,
        }
    }

    /// The hub configures itself from its straps
    pub fn reads_straps(&self, cx: &Ctx) -> bool {
        let selects = self.data.straps_when_low.as_ref();
        selects.is_some_and(|pin| self.reads(cx, pin) == Some(false))
    }

    /// The one rail on the hub's supply pins
    pub fn supply(&self, cx: &Ctx) -> Option<NetId> {
        let b = cx.board();
        let rails: BTreeSet<NetId> = b
            .part(self.part)
            .pins
            .iter()
            .filter(|p| cx.pins().what(**p) == Some(PinUse::Supply))
            .filter_map(|p| b.pin(*p).net)
            .filter(|net| cx.power().is_rail(*net))
            .collect();
        rails.first().copied().filter(|_| rails.len() == 1)
    }

    pub fn reached(&self, cx: &Ctx, lines: &[String]) -> Reached {
        let b = cx.board();
        let mut out = Reached::default();
        for net in named_pins(cx.view(), self.part, lines)
            .into_iter()
            .filter_map(|pin| b.pin(pin).net)
        {
            let far = cx.conduction().reach(cx.power(), net, Mode::Logic, LINE);
            for pin in far
                .iter()
                .map(|path| path.end)
                .filter(|end| !cx.power().is_power_net(*end))
                .chain([net])
                .flat_map(|n| net_pins(b, n))
            {
                let part = b.pin(pin).part;
                if part == self.part || !cx.fitted(part) {
                    continue;
                }
                if usb_kind(cx, part).is_some() {
                    out.connectors.insert(part);
                }
                let hub = cx
                    .part_data()
                    .get(part)
                    .is_some_and(|e| e.data.usb_hub.is_some());
                if hub || cx.classes().get(part).is_programmable() {
                    out.devices.insert(part);
                }
            }
        }
        out
    }

    pub fn finding<'c, 'a>(&self, cx: &'c Ctx<'a>, key: &str) -> FindingBuilder<'c, 'a> {
        let name = &cx.board().part(self.part).designator;
        cx.finding(&META).part(self.part).key(key).fact(
            format!("{name} configuration"),
            &self.data.doc,
            Provenance::PartDb {
                file: self.entry.file.clone(),
                entry: self.entry.entry.clone(),
            },
        )
    }
}

/// The VBUS detect input left open, or on the hub's own supply although the host is behind a connector. A supply made
/// from that connector's VBUS alone comes and goes with the host, so it may stand for VBUS.
fn vbus_detect(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    let b = cx.board();
    let name = &b.part(hub.part).designator;
    let pin = hub.pin(cx, &hub.data.vbus_detect)?;
    let shown = pin_list(cx, &[pin]);
    let held = hub.level(cx, pin);
    if held.up.is_empty() {
        if !held.down.is_empty() || held.may_be_held(cx, pin) {
            return None;
        }
        return Some(
            hub.finding(cx, "vbus open")
                .related_pins([pin])
                .message(format!(
                    "{shown} is not connected: {name} watches the host's VBUS there and may never connect to the host"
                ))
                .fix("the upstream connector's VBUS through the divider of the datasheet")
                .build(),
        );
    }
    let connectors = hub.reached(cx, &hub.data.upstream).connectors;
    let supplies: BTreeSet<NetId> = b
        .part(hub.part)
        .pins
        .iter()
        .filter_map(|p| b.pin(*p).net)
        .filter(|net| cx.power().is_rail(*net))
        .collect();
    let tie = Level::strongest(&held.up).filter(|tie| supplies.contains(&tie.to))?;
    let from_host = |net: NetId| connectors.iter().any(|c| made_from_vbus(cx, *c, net));
    if connectors.is_empty() || held.up.len() > 1 || from_host(tie.to) {
        return None;
    }
    Some(
        hub.finding(cx, "vbus tied")
            .related_pins([pin])
            .related_parts(connectors.iter().copied())
            .related_nets([tie.to])
            .severity(Severity::Warning)
            .message(format!(
                "{shown} is held high from {name}'s own supply {}, but the host is behind {}: the hub signals a \
                 connection with no host there, and does not see the host switch VBUS off",
                b.net(tie.to).name,
                designators(cx, connectors.iter().copied())
            ))
            .fix("the upstream connector's VBUS through the divider of the datasheet")
            .build(),
    )
}

/// The nets of a connector's VBUS contacts
pub(super) fn vbus_contacts(cx: &Ctx, connector: PartId) -> Vec<NetId> {
    let b = cx.board();
    b.part(connector)
        .pins
        .iter()
        .map(|pin| b.pin(*pin))
        .filter(|pin| pin.name.to_uppercase().starts_with("VBUS"))
        .filter_map(|pin| pin.net)
        .collect()
}

/// Whether a rail comes from a connector's VBUS and nothing else: through converters with one power input each
fn made_from_vbus(cx: &Ctx, connector: PartId, rail: NetId) -> bool {
    let vbus = joined(cx, vbus_contacts(cx, connector), true);
    let mut net = rail;
    for _ in 0..=CONVERTERS_MAX {
        if vbus.contains(&net) {
            return true;
        }
        let Some(input) = cx.power_tree().made_by(net).and_then(|c| c.power_input) else {
            return false;
        };
        net = input;
    }
    false
}

/// The mode pins that nothing holds, and the strap pins when the hub reads them
fn open_straps(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    let straps: &[String] = if hub.reads_straps(cx) {
        &hub.data.non_removable
    } else {
        &[]
    };
    let open: Vec<PinId> = hub
        .data
        .mode
        .iter()
        .chain(straps)
        .filter_map(|name| hub.pin(cx, name))
        .filter(|pin| {
            let held = hub.level(cx, *pin);
            held.up.is_empty() && held.down.is_empty() && !held.may_be_held(cx, *pin)
        })
        .collect();
    if open.is_empty() {
        return None;
    }
    let name = &cx.board().part(hub.part).designator;
    Some(
        hub.finding(cx, "open")
            .related_pins(open.iter().copied())
            .message(format!(
                "nothing holds {} of {name}, which reads its configuration there at reset and has no pull inside: it \
                 may start in any mode",
                pin_list(cx, &open)
            ))
            .fix("a resistor to the supply or to ground at each pin, for the configuration the board needs")
            .build(),
    )
}

/// The straps that count the soldered ports against what the ports go to: a port with a USB connector that is counted,
/// or the first port with a soldered device that is not
fn soldered_ports(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    if !hub.reads_straps(cx) {
        return None;
    }
    let names = &hub.data.non_removable;
    let mut counted = 0;
    for (bit, name) in names.iter().enumerate() {
        counted |= usize::from(hub.reads(cx, name)?) << bit;
    }
    let pins: Vec<PinId> = names.iter().filter_map(|n| hub.pin(cx, n)).collect();
    let ports: Vec<Reached> = hub.data.ports.iter().map(|p| hub.reached(cx, p)).collect();
    let name = &cx.board().part(hub.part).designator;
    let straps = pin_list(cx, &pins);
    let wrong = ports
        .iter()
        .take(counted)
        .position(|port| !port.connectors.is_empty() && port.devices.is_empty());
    let builder = if let Some(i) = wrong {
        let connectors = ports[i].connectors.iter().copied();
        hub.finding(cx, "removable port")
            .severity(Severity::Warning)
            .related_parts(connectors.clone())
            .message(format!(
                "{straps} mark the first {counted} ports of {name} as soldered devices, but port {} goes to {}: the \
                 host is told that nothing can be unplugged there",
                i + 1,
                designators(cx, connectors)
            ))
    } else {
        let next = ports
            .get(counted)
            .filter(|port| port.connectors.is_empty() && !port.devices.is_empty())?;
        let devices = next.devices.iter().copied();
        hub.finding(cx, "soldered port")
            .severity(Severity::Suggestion)
            .related_parts(devices.clone())
            .message(format!(
                "port {} of {name} goes to {} on this board, but {straps} mark it as removable: the host shows a \
                 soldered device as one that can be unplugged",
                counted + 1,
                designators(cx, devices)
            ))
    };
    Some(
        builder
            .related_pins(pins)
            .input("ports marked as soldered", counted)
            .fix("straps that count the ports with soldered devices, which have to be the first ones")
            .build(),
    )
}

inventory::submit!(Registered(&Usb14));

#[cfg(test)]
mod tests {
    #[test]
    fn hub_straps() {
        // U1: VBUS_DET on the 3.3 V rail that no USB host feeds. U2: CFG_SEL1 and NON_REM1 open. U3: port 1 goes to a
        // connector but is marked as soldered. U4: VBUS_DET open. Right: U5 with the divider, a soldered MCU at port 1
        // and the straps for it
        let found = crate::testing::fingerprints(&super::Usb14, "usb-14_hub_straps");
        assert_eq!(
            found,
            [
                "USB-14:part U1",
                "USB-14:part U2",
                "USB-14:part U3",
                "USB-14:part U4"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn hub_power_and_ports() {
        // U1: self-powered by its straps, but the hub and the port J2 have the host's VBUS alone. U4: bus-powered, on
        // the supply jack J4. U6: port 1 turned off by pull-ups, with J6 on it. U8: charging at J9 behind the switch
        // U9 with a limit below 1.5 A. Right: U10 bus-powered from VBUS, U12 on a jack with charging behind U13
        let found = crate::testing::fingerprints(&super::Usb14, "usb-14_hub_power_modes");
        assert_eq!(
            found,
            [
                "USB-14:part U1",
                "USB-14:part U4",
                "USB-14:part U6",
                "USB-14:part U8"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn hub_port_disable_and_switch_polarity() {
        // U1: unused port 1 with a pull-up on D- alone. U2: port 1 behind U5, whose EN is active low. Right: U3 with
        // both lines of port 1 pulled up, U4 with the active-high version U6
        let found = crate::testing::fingerprints(&super::Usb14, "usb-14_hub_port_power");
        assert_eq!(found, ["USB-14:part U1", "USB-14:part U2"], "{found:?}");
    }

    #[test]
    fn a_port_fault_is_reported_once() {
        // The lone pull-up is also an unequal pair, and the active-low switch also a clash of levels
        let mut checks = crate::meta::registered();
        checks.retain(|check| ["USB-14", "HS-4", "LOGIC-8"].contains(&check.meta().id));
        let design = crate::testing::design("usb-14_hub_port_power");
        let report = crate::run_with(&checks, &design, &crate::RunOptions::default()).unwrap();
        let mut found: Vec<(&str, Vec<&str>)> = report
            .findings
            .iter()
            .map(|f| {
                (
                    f.fingerprint_names(),
                    f.also.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                ("USB-14:part U1", vec!["HS-4"]),
                ("USB-14:part U2", vec!["LOGIC-8"]),
            ]
        );
    }

    #[test]
    fn every_weak_charging_port_is_named() {
        const P: &str = "passive";
        const I: &str = "input";
        const IO: &str = "bidirectional";
        const IN: &str = "power_in";
        const OUT: &str = "power_out";
        // R1 and R2 let the hub offer charging at J1 and J2; R3 and R4 set the limits of U2 and U3 below 1.5 A
        let design = crate::testing::netlist(&[
            (
                "U1",
                "Interface_USB:USB2514B",
                "USB2514B",
                &[
                    ("VDD33", IN, "+3V3"),
                    ("VSS", IN, "GND"),
                    ("SCL/SMBCLK/CFG_SEL0", IO, "/SEL0"),
                    ("USBDM_DN1/PRT_DIS_M1", IO, "/DM_1"),
                    ("USBDP_DN1/PRT_DIS_P1", IO, "/DP_1"),
                    ("PRTPWR1/BC_EN1", IO, "/PWR_1"),
                    ("USBDM_DN2/PRT_DIS_M2", IO, "/DM_2"),
                    ("USBDP_DN2/PRT_DIS_P2", IO, "/DP_2"),
                    ("PRTPWR2/BC_EN2", IO, "/PWR_2"),
                ],
            ),
            (
                "U2",
                "Power_Management:AP22652",
                "AP22652",
                &[
                    ("IN", IN, "+5V"),
                    ("EN", I, "/PWR_1"),
                    ("ILIM", P, "/LIM_1"),
                    ("OUT", OUT, "/VPORT_1"),
                    ("GND", IN, "GND"),
                ],
            ),
            (
                "J1",
                "Connector:USB_A",
                "USB_A",
                &[
                    ("VBUS", P, "/VPORT_1"),
                    ("D-", IO, "/DM_1"),
                    ("D+", IO, "/DP_1"),
                    ("GND", P, "GND"),
                ],
            ),
            (
                "R1",
                "Device:R",
                "10k",
                &[("~", P, "+3V3"), ("~", P, "/PWR_1")],
            ),
            (
                "R3",
                "Device:R",
                "30k",
                &[("~", P, "/LIM_1"), ("~", P, "GND")],
            ),
            (
                "U3",
                "Power_Management:AP22652",
                "AP22652",
                &[
                    ("IN", IN, "+5V"),
                    ("EN", I, "/PWR_2"),
                    ("ILIM", P, "/LIM_2"),
                    ("OUT", OUT, "/VPORT_2"),
                    ("GND", IN, "GND"),
                ],
            ),
            (
                "J2",
                "Connector:USB_A",
                "USB_A",
                &[
                    ("VBUS", P, "/VPORT_2"),
                    ("D-", IO, "/DM_2"),
                    ("D+", IO, "/DP_2"),
                    ("GND", P, "GND"),
                ],
            ),
            (
                "R2",
                "Device:R",
                "10k",
                &[("~", P, "+3V3"), ("~", P, "/PWR_2")],
            ),
            (
                "R4",
                "Device:R",
                "30k",
                &[("~", P, "/LIM_2"), ("~", P, "GND")],
            ),
            (
                "R5",
                "Device:R",
                "10k",
                &[("~", P, "/SEL0"), ("~", P, "GND")],
            ),
        ]);
        let report = crate::run_with(&[&super::Usb14], &design, &crate::RunOptions::default());
        let found = report.unwrap().findings;
        let charging: Vec<_> = found
            .iter()
            .filter(|f| f.message.contains("offer charging"))
            .collect();
        let [charging] = &charging[..] else {
            panic!("one finding: {found:?}");
        };
        for part in ["at J1", "U2 gives", "at J2", "U3 gives"] {
            assert!(charging.message.contains(part), "{}", charging.message);
        }
    }
}
