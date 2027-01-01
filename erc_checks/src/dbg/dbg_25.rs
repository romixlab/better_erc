//! `DBG-25` Debug or serial line driven by two hosts

use super::debug_pins::{DebugLine, DebugPort};
use super::usb_bridges::{uarts, usb_bridges};
use crate::meta::*;
use crate::mux::mux_pins::reached;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Dbg25;

static META: CheckMeta = CheckMeta {
    id: "DBG-25",
    category: "DBG",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Most series parts between the two hosts' net and the part they debug
const SERIES_MAX: usize = 2;

/// A USB bridge and a connector
type Hosts = (PartId, PartId);

/// The bridge's pins on the clock and the data line
type Lines = [PinId; 2];

impl Check for Dbg25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets with a pin of a USB bridge and a pin of a fitted connector that lead to the clock and the data line of
    /// a debug port, or to a UART input of an MCU, SoC or FPGA. A resistor, jumper, buffer or switch between bridge and
    /// connector puts them on two nets, so that one of them can be cut off.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let bridges = usb_bridges(cx);
        if bridges.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut debug_nets = BTreeSet::new();
        // The parts of a JTAG chain share the hosts and the lines
        let mut targets: BTreeMap<(Hosts, Lines), Vec<PartId>> = BTreeMap::new();
        for target in cx.view().fitted_components() {
            if !cx.classes().get(target).is_ic() || bridges.contains(&target) {
                continue;
            }
            let Some(port) = DebugPort::of(cx, target) else {
                continue;
            };
            let hosts = |line: DebugLine| -> BTreeMap<Hosts, PinId> {
                port.of_line(line)
                    .flat_map(|pin| nets_to(cx, pin))
                    .flat_map(|net| hosts_on(cx, net, &bridges))
                    .collect()
            };
            let data = hosts(DebugLine::Data);
            for (pair, clock_pin) in hosts(DebugLine::Clock) {
                let Some(data_pin) = data.get(&pair) else {
                    continue;
                };
                let pins = [clock_pin, *data_pin];
                debug_nets.extend(pins.iter().filter_map(|p| cx.board().pin(*p).net));
                targets.entry((pair, pins)).or_default().push(target);
            }
        }
        for ((pair, pins), targets) in targets {
            out.push(debug_finding(cx, &targets, pair, &pins));
        }
        for bridge in &bridges {
            out.extend(serial(cx, *bridge, &debug_nets));
        }
        out
    }
}

/// The nets a pin's signal reaches
fn nets_to(cx: &Ctx, pin: PinId) -> Vec<NetId> {
    cx.board()
        .pin(pin)
        .net
        .map(|net| reached(cx, net, Mode::Logic, SERIES_MAX))
        .unwrap_or_default()
}

/// The pairs of a USB bridge and a fitted connector on one net, with the bridge's pin there
fn hosts_on(cx: &Ctx, net: NetId, bridges: &[PartId]) -> Vec<(Hosts, PinId)> {
    let b = cx.board();
    let connectors = connectors_on(cx, net);
    net_pins(b, net)
        .filter(|pin| bridges.contains(&b.pin(*pin).part))
        .flat_map(|pin| {
            let bridge = b.pin(pin).part;
            connectors
                .iter()
                .map(move |connector| ((bridge, *connector), pin))
        })
        .collect()
}

fn connectors_on(cx: &Ctx, net: NetId) -> BTreeSet<PartId> {
    let b = cx.board();
    net_pins(b, net)
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_connector())
        .collect()
}

fn debug_finding(
    cx: &Ctx,
    targets: &[PartId],
    (bridge, connector): Hosts,
    pins: &Lines,
) -> Finding {
    let b = cx.board();
    cx.finding(&META)
        .parts([bridge, connector])
        .pins(pins.iter().copied())
        .related_parts(targets.iter().copied())
        .related_nets(pins.iter().filter_map(|p| b.pin(*p).net))
        .message(format!(
            "{} and the connector {} are on the same debug lines of {}, with nothing to cut one of them off: a probe on the connector and the USB bridge drive against each other",
            pin_list(cx, pins),
            b.part(connector).designator,
            designators(cx, targets.iter().copied()),
        ))
        .fix("a buffer or switch that the probe's presence selects, or a jumper or 0 Ω resistor in each line between the bridge and the connector")
        .build()
}

/// The UARTs of a bridge whose two lines are straight on one connector, where the line that the bridge drives goes on
/// to an MCU, SoC or FPGA
fn serial(cx: &Ctx, bridge: PartId, debug_nets: &BTreeSet<NetId>) -> Vec<Finding> {
    let b = cx.board();
    let mut out = Vec::new();
    for (sends, receives) in uarts(cx, bridge) {
        let (Some(line), Some(answer)) = (b.pin(sends).net, b.pin(receives).net) else {
            continue;
        };
        if cx.power().is_power_net(line) || debug_nets.contains(&line) {
            continue;
        }
        let target = nets_to(cx, sends)
            .into_iter()
            .flat_map(|net| net_pins(b, net))
            .map(|pin| b.pin(pin).part)
            .find(|part| cx.fitted(*part) && cx.classes().get(*part).is_programmable());
        let Some(target) = target else {
            continue;
        };
        let answers: BTreeSet<PartId> = reached(cx, answer, Mode::Dc, 1)
            .into_iter()
            .flat_map(|net| connectors_on(cx, net))
            .collect();
        for connector in connectors_on(cx, line).intersection(&answers) {
            out.push(
                cx.finding(&META)
                    .parts([bridge, *connector])
                    .pin(sends)
                    .related_parts([target])
                    .related_nets([line, answer])
                    .severity(Severity::Suggestion)
                    .message(format!(
                        "{} and the connector {} drive the same serial line {} into {}, with nothing to cut one of them off: a serial adapter on the connector works against the USB bridge",
                        pin_list(cx, &[sends]),
                        b.part(*connector).designator,
                        b.net(line).name,
                        b.part(target).designator,
                    ))
                    .fix("a jumper, a 0 Ω resistor or a resistor of some 1 kΩ between the bridge's output and the connector, so that the adapter wins or the bridge can be cut off")
                    .build(),
            );
        }
    }
    out
}

inventory::submit!(Registered(&Dbg25));

#[cfg(test)]
mod tests {
    #[test]
    fn bridge_and_header_on_one_port() {
        // U2 and J1 share the JTAG lines of U1, U4 and J2 the UART of U3. Right: U6 with a resistor in each line to J3,
        // U8 whose UART has no connector but test points, and U10 whose connector J5 only listens
        let found = crate::testing::fingerprints(&super::Dbg25, "dbg-25_two_hosts");
        assert_eq!(
            found,
            [
                "DBG-25:part J1|part U2|pin U2.5|pin U2.8",
                "DBG-25:part J2|part U4|pin U4.5"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_chain_between_the_hosts() {
        // U1 and U2 are in one chain on the lines that U3 and J1 share
        let found = crate::testing::fingerprints(&super::Dbg25, "dbg-28_shared_debug_lines");
        assert_eq!(
            found,
            ["DBG-25:part J1|part U3|pin U3.5|pin U3.8"],
            "{found:?}"
        );
    }
}
