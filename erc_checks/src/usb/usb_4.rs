//! `USB-4` USB shield not connected, or reaching no ground

use super::connected;
use crate::gnd::links;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::graph::net_pins;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PinId};
use std::collections::BTreeSet;

pub struct Usb4;

static META: CheckMeta = CheckMeta {
    id: "USB-4",
    category: "USB",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// The grounds the circuit returns to: those with a pin of an IC on them, or every ground when no IC is on any
pub(crate) fn signal_grounds(cx: &Ctx) -> BTreeSet<NetId> {
    let b = cx.board();
    let grounds: Vec<NetId> = cx.power().grounds.keys().copied().collect();
    let with_ic: BTreeSet<NetId> = grounds
        .iter()
        .copied()
        .filter(|g| {
            net_pins(b, *g).any(|p| {
                let c = cx.classes().get(b.pin(p).part);
                cx.fitted(b.pin(p).part) && (c.is_ic() || c.is_programmable())
            })
        })
        .collect();
    if with_ic.is_empty() {
        grounds.into_iter().collect()
    } else {
        with_ic
    }
}

fn is_usb(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Connector {
            kind: Some(
                ConnectorKind::UsbA
                    | ConnectorKind::UsbB
                    | ConnectorKind::UsbMicro
                    | ConnectorKind::UsbC
            )
        }
    )
}

impl Check for Usb4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The shell pins of each USB connector: connected to nothing, or on a net that reaches no ground. A shell on
    /// a ground, or joined to one by any two-pin part, is GND-7's to judge against the product's enclosure.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let signal = signal_grounds(cx);
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !is_usb(cx.classes().get(part)) {
                continue;
            }
            let shells: Vec<PinId> = b
                .part(part)
                .pins
                .iter()
                .copied()
                .filter(|p| is_shell_pin(b.pin(*p)))
                .collect();
            if shells.is_empty() {
                continue;
            }
            let nets: BTreeSet<NetId> = shells.iter().filter_map(|p| connected(cx, *p)).collect();
            if nets.is_empty() {
                out.push(
                    cx.finding(&META)
                        .part(part)
                        .pins(shells.iter().copied())
                        .message(format!(
                            "USB connector {}: shell {} connected to nothing: the cable shield ends in an antenna and ESD on the shell has no path",
                            b.part(part).designator,
                            pin_list(cx, &shells)
                        ))
                        .fix("shell straight to the ground plane with several vias, or to the chassis net in a metal case (GND-7)")
                        .build(),
                );
                continue;
            }
            for net in nets {
                // On a ground, or a part to one: GND-7 judges it against the enclosure
                if signal.contains(&net)
                    || power.is_ground(net)
                    || !links(cx, net, &|n| power.is_ground(n)).is_empty()
                {
                    continue;
                }
                let pins: Vec<PinId> = shells
                    .iter()
                    .copied()
                    .filter(|p| b.pin(*p).net == Some(net))
                    .collect();
                out.push(
                    cx.finding(&META)
                        .net(net)
                        .pins(pins.iter().copied())
                        .message(format!(
                            "USB connector {}: shell {} on {} reaches no ground: the cable shield ends in an antenna and ESD on the shell has no path",
                            b.part(part).designator,
                            pin_list(cx, &pins),
                            b.net(net).name,
                        ))
                        .fix("shell straight to the ground plane with several vias, or to the chassis net in a metal case (GND-7)")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Usb4));

#[cfg(test)]
mod tests {
    #[test]
    fn shield_terminations() {
        let found = crate::testing::fingerprints(&super::Usb4, "usb-4_shield");
        assert_eq!(found, ["USB-4:part J3|pin J3.6"], "{found:?}");
    }
}
