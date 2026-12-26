//! `CONN-1` No protection on a line to a connector

use super::circuit_protect::protectors;
use super::protect::{bus_of, guarded, joined, net_names};
use super::{connectors, contacts};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::class::{ConnectorKind, TransceiverKind};
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Conn1;

static META: CheckMeta = CheckMeta {
    id: "CONN-1",
    category: "CONN",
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
    params: &[Param {
        name: "series_min",
        default: 1000.0,
        unit: "ohm",
        doc: "the series resistance between a contact and an IC that counts as protection without a clamp",
        choices: &[],
    }],
};

/// Whether a cable, card or plug from outside the board's enclosure goes into a connector: what the project states,
/// else its kind. A header, a flat cable or a coaxial connector may be internal and is left out.
pub(crate) fn external(cx: &Ctx, connector: PartId) -> bool {
    let designator = &cx.board().part(connector).designator;
    if let Some(facts) = cx.config().connectors.get(designator) {
        if facts.hot_plug == Some(true) {
            return true;
        }
        if let Some(metres) = facts.cable_length {
            return metres > 0.0;
        }
    }
    let PartClass::Connector { kind: Some(kind) } = cx.classes().get(connector) else {
        return false;
    };
    matches!(
        kind,
        ConnectorKind::UsbA
            | ConnectorKind::UsbB
            | ConnectorKind::UsbMicro
            | ConnectorKind::UsbC
            | ConnectorKind::Hdmi
            | ConnectorKind::MicroHdmi
            | ConnectorKind::Rj45
            | ConnectorKind::DSub
            | ConnectorKind::Barrel
            | ConnectorKind::TerminalBlock
            | ConnectorKind::Card
    )
}

/// Whether a connector has the transformers of its lines inside: a centre tap among its pins
fn has_magnetics(cx: &Ctx, connector: PartId) -> bool {
    let b = cx.board();
    b.part(connector).pins.iter().any(|p| {
        let name = b.pin(*p).name.to_uppercase();
        name.split(|c: char| !c.is_ascii_alphabetic())
            .any(|word| matches!(word, "CT" | "TCT" | "RCT" | "TDCT" | "RDCT"))
    })
}

/// A signal pin of an IC that a strike on the line reaches. The bus pins of CAN, LIN, RS-485 and RS-232 transceivers
/// are left out: they are made for a cable.
fn exposed(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    let is_lin = matches!(
        class,
        PartClass::Transceiver {
            kind: Some(TransceiverKind::Lin)
        }
    );
    cx.fitted(p.part)
        && class.is_ic()
        && !is_lin
        && bus_of(cx, pin).is_none()
        && !p.no_connect
        && match p.etype.get() {
            Some(
                EcadPinType::Input
                | EcadPinType::Output
                | EcadPinType::Bidirectional
                | EcadPinType::TriState
                | EcadPinType::OpenCollector
                | EcadPinType::OpenEmitter,
            ) => true,
            Some(EcadPinType::PowerIn | EcadPinType::PowerOut | EcadPinType::NoConnect) => false,
            // The contacts of a relay or a module's mains input are typed like this too
            _ => class.is_programmable(),
        }
        && !matches!(
            cx.pins().what(pin),
            Some(PinUse::Supply | PinUse::Ground | PinUse::PowerOutput)
        )
}

/// A contact with the IC pins its line reaches unprotected
struct Bare {
    contact: PinId,
    net: NetId,
    ics: Vec<PinId>,
}

/// The contacts of a connector whose line reaches an IC with neither a clamp nor enough resistance on the way
fn bare(cx: &Ctx, connector: PartId) -> Vec<Bare> {
    let b = cx.board();
    let series_min = cx.param(&META, "series_min");
    // The ends of a part inside the connector, such as an LED of a jack
    let inside: BTreeSet<NetId> = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| e.part == connector)
        .flat_map(|e| [e.a, e.b])
        .collect();
    contacts(cx, connector)
        .into_iter()
        .filter(|(_, net)| !cx.power().is_power_net(*net) && !inside.contains(net))
        .filter_map(|(contact, net)| {
            let mut line: BTreeSet<NetId> = BTreeSet::new();
            for (at, ohms) in unguarded(cx, net, series_min)? {
                line.insert(at);
                line.extend(behind_diodes(cx, at, series_min - ohms));
            }
            let ics: Vec<PinId> = line
                .iter()
                .flat_map(|n| net_pins(b, *n))
                .filter(|p| exposed(cx, *p))
                .collect();
            (!ics.is_empty()).then_some(Bare { contact, net, ics })
        })
        .collect()
}

/// The nets joined to `net` over less than `ohms_max`; `None` when one of them has a clamp
fn unguarded(cx: &Ctx, net: NetId, ohms_max: f64) -> Option<BTreeMap<NetId, f64>> {
    let line = joined(cx, net, ohms_max);
    (!line.keys().any(|n| guarded(cx, *n))).then_some(line)
}

/// The signal nets with no clamp behind a diode in series at `net`. Its direction does not matter: discharges come in
/// both polarities, and one of them goes through forwards.
fn behind_diodes(cx: &Ctx, net: NetId, ohms_max: f64) -> BTreeSet<NetId> {
    let power = cx.power();
    cx.conduction()
        .edges_at(net)
        .filter(|e| e.element == Element::Diode)
        .filter(|e| matches!(cx.classes().get(e.part), PartClass::Diode { .. }))
        .map(|e| e.far(net))
        .filter(|far| !power.is_power_net(*far) && !power.switching_nodes.contains(far))
        .filter_map(|far| unguarded(cx, far, ohms_max))
        .flat_map(BTreeMap::into_keys)
        .collect()
}

fn finding(cx: &Ctx, connector: PartId, lines: &[Bare]) -> Finding {
    let b = cx.board();
    let reference = &b.part(connector).designator;
    let nets: BTreeSet<NetId> = lines.iter().map(|l| l.net).collect();
    let parts: BTreeSet<PartId> = lines
        .iter()
        .flat_map(|l| &l.ics)
        .map(|p| b.pin(*p).part)
        .collect();
    let verb = if nets.len() == 1 { "goes" } else { "go" };
    let mut f = cx
        .finding(&META)
        .part(connector)
        .related_nets(nets.iter().copied())
        .related_parts(parts.iter().copied())
        .related_pins(lines.iter().map(|l| l.contact))
        .related_pins(lines.iter().flat_map(|l| l.ics.iter().copied()))
        .message(format!(
            "{} {verb} from {reference} to {} with no TVS, ESD array or clamp diode: a discharge into the connector \
             goes into the IC",
            net_names(cx, &nets),
            designators(cx, parts.iter().copied()),
        ));
    for line in lines {
        f = f.input(b.pin_name(line.contact), &b.net(line.net).name);
        // One the wrong way round is on the line and does nothing for it
        let turned = protectors(cx, line.net).into_iter();
        for protector in turned.filter(|p| p.faces_away()) {
            f = f.related_parts([protector.part]).fact(
                format!("side that {} protects", b.part(protector.part).designator),
                format!(
                    "{}, not {}",
                    b.net(protector.far).name,
                    b.net(line.net).name
                ),
                protector.inner.source(),
            );
        }
    }
    f.fix(format!(
        "a TVS or ESD array on each line at the connector, with a low enough capacitance for the signal. If \
         {reference} is only reached inside the enclosure, set `cable_length = 0` under `[connectors.{reference}]` \
         in the project file"
    ))
    .build()
}

impl Check for Conn1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every connector that takes a cable, card or plug from outside, by its kind or the project file: the signal
    /// contacts that reach an IC pin with no clamp on the way and less series resistance than `series_min`, in one
    /// finding per connector
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        connectors(cx)
            .into_iter()
            .filter(|c| external(cx, *c) && !has_magnetics(cx, *c))
            .filter_map(|c| {
                let lines = bare(cx, c);
                (!lines.is_empty()).then(|| finding(cx, c, &lines))
            })
            .collect()
    }
}

inventory::submit!(Registered(&Conn1));

#[cfg(test)]
mod tests {
    #[test]
    fn bare_lines() {
        // J1 (USB) straight to U1, J2 (a header with a cable in the project file) over 100 Ω. Quiet: J3 (USB with a
        // TVS per line), J4 (a header), J5 (10 kΩ in series), J6 (a CAN bus), J7 (a terminal block the project file
        // calls internal). J8's diode only leads to another signal; J9 has diodes to a rail and ground, J10 a diode to
        // a net with a TVS. J11 (a D-sub) goes straight to U7 and J13 through a diode in series; J12 is a D-sub with a
        // TVS, J14 has one behind its series diode
        let found = crate::testing::fingerprints(&super::Conn1, "conn-1_bare_lines");
        assert_eq!(
            found,
            [
                "CONN-1:part J1",
                "CONN-1:part J11",
                "CONN-1:part J13",
                "CONN-1:part J2",
                "CONN-1:part J8"
            ],
            "{found:?}"
        );
    }

    /// A line of J1 through a TPD6S300A to a microcontroller, and one straight to it, with these nets on the protector
    fn behind_a_protector(pins: [(&str, &str); 3]) -> Vec<String> {
        const P: &str = "passive";
        const IO: &str = "bidirectional";
        let [a, b, c] = pins.map(|(name, net)| (name, IO, net));
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector:USB_C_Receptacle_USB2.0_16P",
                "USB_C_Receptacle",
                &[
                    ("GND", P, "GND"),
                    ("VBUS", P, "+5V"),
                    ("CC1", IO, "/C_CC1"),
                    ("D+", IO, "/USB_P"),
                ],
            ),
            (
                "U2",
                "Power_Protection:TPD6S300A",
                "TPD6S300A",
                &[
                    a,
                    b,
                    c,
                    ("VPWR", "power_in", "+3V3"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            (
                "U3",
                "MCU:MCU",
                "STM32G0B1",
                &[
                    ("VDD", "power_in", "+3V3"),
                    ("VSS", "power_in", "GND"),
                    ("PA8", IO, "/CC1"),
                    ("PA12", IO, "/USB_P"),
                ],
            ),
        ]);
        let report = crate::run_with(&[&super::Conn1], &design, &crate::RunOptions::default());
        let found = report.unwrap().findings;
        let lines = found.iter().filter_map(|f| f.message.split_once(" go"));
        lines.map(|(nets, _)| nets.to_owned()).collect()
    }

    #[test]
    fn a_chip_protects_the_side_and_the_lines_of_its_circuit() {
        // The switch watches C_CC1, and D1 has a clamp
        let right = [("C_CC1", "/C_CC1"), ("CC1", "/CC1"), ("D1", "/USB_P")];
        assert_eq!(behind_a_protector(right), Vec::<String>::new());
        let turned = [("C_CC1", "/CC1"), ("CC1", "/C_CC1"), ("D1", "/USB_P")];
        assert_eq!(behind_a_protector(turned), ["/C_CC1"]);
        let no_clamp = [("C_CC1", "/C_CC1"), ("CC1", "/CC1"), ("D1", "/OTHER")];
        assert_eq!(behind_a_protector(no_clamp), ["/USB_P"]);
    }

    #[test]
    fn an_ic_on_a_linked_board() {
        // J1 leads to U1 on the panel, an IC by its designator only. J3 leads to it too and has a TVS
        let found = crate::testing::fingerprints(&super::Conn1, "conn-1_linked_board");
        assert_eq!(found, ["CONN-1:part J1"], "{found:?}");
    }
}
