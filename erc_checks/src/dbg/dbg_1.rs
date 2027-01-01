//! `DBG-1` SWD/JTAG not connected

use super::{pins_with, programmable, reached, with_resistor_ends};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::access_pins;
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::PinFunction::{self, *};
use erc_model::{PartId, PinId};

pub struct Dbg1;

static META: CheckMeta = CheckMeta {
    id: "DBG-1",
    category: "DBG",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

const SWD: &[PinFunction] = &[Swdio, Swclk];
const JTAG: &[PinFunction] = &[Tck, Tms, Tdi, Tdo];

impl Check for Dbg1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// An MCU, SoC or FPGA whose debug pins (by name) do not reach a connector or test points, directly or
    /// through a series part: SWDIO and SWCLK, or the four JTAG signals, and a ground. In a JTAG chain the TDI or TDO
    /// of the next part counts too, whose own lines are judged with it (DBG-26). A part whose pin names
    /// state no debug port is not judged (its port pins need alternate functions, NET-12).
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let power = cx.power();
        let ground_reached = power
            .grounds
            .keys()
            .any(|g| !access_pins(cx.view(), cx.classes(), *g).is_empty());
        let mut out = Vec::new();
        for part in programmable(cx) {
            let port = |set: &[PinFunction]| -> Option<Vec<(PinFunction, Vec<PinId>)>> {
                let pins: Vec<_> = set.iter().map(|f| (*f, pins_with(cx, part, *f))).collect();
                pins.iter().all(|(_, p)| !p.is_empty()).then_some(pins)
            };
            let ports: Vec<_> = [port(SWD), port(JTAG)].into_iter().flatten().collect();
            if ports.is_empty() {
                continue;
            }
            let out_of = |function: PinFunction, pins: &[PinId]| {
                reached(cx, pins) || in_chain(cx, part, function, pins)
            };
            let ok =
                |pins: &[(PinFunction, Vec<PinId>)]| pins.iter().all(|(f, p)| out_of(*f, p));
            if ground_reached && ports.iter().any(|p| ok(p)) {
                continue;
            }
            // The first port the part has (SWD before JTAG) names the pins that do not reach
            let missing: Vec<PinId> = ports[0]
                .iter()
                .filter(|(f, p)| !out_of(*f, p))
                .flat_map(|(_, p)| p.clone())
                .collect();
            let what = if missing.is_empty() {
                "no ground reaches a connector or test point".to_string()
            } else {
                format!(
                    "{} reach no connector or test point",
                    pin_list(cx, &missing)
                )
            };
            let f = missing
                .iter()
                .fold(cx.finding(&META).part(part), |f, p| f.pin(*p));
            out.push(
                f.message(format!(
                        "debug port of {} not brought out: {what}",
                        designators(cx, [part])
                    ))
                    .fix("a debug header (ARM 10-pin 1.27 mm, Tag-Connect) or test points for SWDIO, SWCLK, NRST, VTref and GND")
                    .build(),
            );
        }
        out
    }
}

/// Whether a TDO goes to the TDI of another fitted IC, or a TDI comes from a TDO, directly or over one resistor
fn in_chain(cx: &Ctx, part: PartId, function: PinFunction, pins: &[PinId]) -> bool {
    let opposite = match function {
        Tdi => Tdo,
        Tdo => Tdi,
        _ => return false,
    };
    let b = cx.board();
    pins.iter()
        .filter_map(|pin| b.pin(*pin).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .flat_map(|net| with_resistor_ends(cx, net))
        .filter(|net| !cx.power().is_power_net(*net))
        .flat_map(|net| net_pins(b, net))
        .any(|pin| {
            let other = b.pin(pin).part;
            other != part
                && cx.fitted(other)
                && cx.classes().get(other).is_ic()
                && pins_with(cx, other, opposite).contains(&pin)
        })
}

inventory::submit!(Registered(&Dbg1));

#[cfg(test)]
mod tests {
    #[test]
    fn debug_port_not_brought_out() {
        let found = crate::testing::fingerprints(&super::Dbg1, "dbg-1_swd_not_connected");
        assert_eq!(found, ["DBG-1:part U1|pin U1.3|pin U1.4"], "{found:?}");
    }

    #[test]
    fn parts_of_a_jtag_chain() {
        // TDO of U1 goes to TDI of U2, and TDO of U5 to TDI of U6; the ends of both chains are on a connector
        let found = crate::testing::fingerprints(&super::Dbg1, "dbg-28_shared_debug_lines");
        assert!(found.is_empty(), "{found:?}");
    }
}
