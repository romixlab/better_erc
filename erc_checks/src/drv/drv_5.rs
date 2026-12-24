//! `DRV-5` MOSFET inverter without a gate resistor

use super::{DRAIN, GATE, SOURCE, logic_drivers, pin_named};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets};
use erc_model::class::Channel;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};

/// A capacitor from the drain to a ground from here on holds the node: the charge that the Cgd of a small MOSFET
/// (tens of pF) couples in moves it by millivolts
const HOLDING_FARADS_MIN: f64 = 10e-9;

pub struct Drv5;

static META: CheckMeta = CheckMeta {
    id: "DRV-5",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Drv5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A fitted N-channel MOSFET with its source on a ground and a resistor from its drain to a rail (an
    /// inverter with a pull-up) whose gate is on the same net as an IC's output, bidirectional or tri-state pin:
    /// no series resistor slows the gate edge. Only when the drain reaches an input ([`inputs`]): a drain with
    /// only a load to a rail (a bleed resistor) has nothing to disturb, and one with a capacitor to a ground
    /// ([`held`]) does not move.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for q in cx.view().fitted_components() {
            if cx.classes().get(q)
                != (PartClass::Mosfet {
                    channel: Some(Channel::N),
                })
            {
                continue;
            }
            let (Some((_, g)), Some((_, d)), Some((_, s))) = (
                pin_named(cx, q, GATE),
                pin_named(cx, q, DRAIN),
                pin_named(cx, q, SOURCE),
            ) else {
                continue;
            };
            if !power.is_ground(s) || power.is_power_net(d) || power.is_power_net(g) {
                continue;
            }
            let pulled_up = net_pins(b, d).any(|p| {
                let r = b.pin(p).part;
                cx.fitted(r)
                    && cx.classes().get(r).is_resistor()
                    && b.part(r)
                        .pins
                        .iter()
                        .filter_map(|x| b.pin(*x).net)
                        .any(|n| power.is_rail(n))
            });
            let drivers = logic_drivers(cx, g);
            if !pulled_up || drivers.is_empty() || held(cx, d) {
                continue;
            }
            let inputs = inputs(cx, d, q);
            if inputs.is_empty() {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .part(q)
                    .net(g)
                    .related_nets([d])
                    .related_pins(drivers.iter().chain(&inputs).copied())
                    .message(format!(
                        "{} inverts with a pull-up on {}, and its gate {} is driven straight by {}: the gate edge couples through Cgd and drives the drain below ground",
                        b.part(q).designator,
                        b.net(d).name,
                        b.net(g).name,
                        pin_list(cx, &drivers)
                    ))
                    .fix("a gate series resistor (100 Ω to 1 kΩ), a stronger pull-up, or a logic inverter")
                    .build(),
            );
        }
        out
    }
}

/// Whether a capacitor of at least [`HOLDING_FARADS_MIN`] from `drain` to a ground holds the node
fn held(cx: &Ctx, drain: NetId) -> bool {
    let b = cx.board();
    net_pins(b, drain).any(|p| {
        let c = b.pin(p).part;
        cx.fitted(c)
            && cx.classes().get(c).is_capacitor()
            && cx
                .values()
                .get(c)
                .value
                .is_some_and(|farads| farads >= HOLDING_FARADS_MIN)
            && part_nets(b, c).into_iter().any(|n| cx.power().is_ground(n))
    })
}

/// The pins on `drain`, or on a net one resistor away that is not a rail, that take a logic level: an IC pin
/// other than a power pin or an output, and a connector pin (an input off the board)
fn inputs(cx: &Ctx, drain: NetId, fet: PartId) -> Vec<PinId> {
    let b = cx.board();
    let power = cx.power();
    let mut nets = vec![drain];
    for p in net_pins(b, drain) {
        let r = b.pin(p).part;
        if !cx.fitted(r) || !cx.classes().get(r).is_resistor() {
            continue;
        }
        let pn = part_nets(b, r);
        if pn.len() == 2 {
            nets.extend(
                pn.into_iter()
                    .filter(|n| *n != drain && !power.is_power_net(*n)),
            );
        }
    }
    let mut out = Vec::new();
    for n in nets {
        for p in net_pins(b, n) {
            let pin = b.pin(p);
            if pin.part == fet || !cx.fitted(pin.part) {
                continue;
            }
            let class = cx.classes().get(pin.part);
            let logic = !matches!(
                pin.etype.get(),
                Some(
                    EcadPinType::PowerIn
                        | EcadPinType::PowerOut
                        | EcadPinType::Output
                        | EcadPinType::OpenCollector
                        | EcadPinType::OpenEmitter
                        | EcadPinType::NoConnect
                )
            );
            if (class.is_ic() && logic) || class.is_connector() {
                out.push(p);
            }
        }
    }
    out
}

inventory::submit!(Registered(&Drv5));

#[cfg(test)]
mod tests {
    #[test]
    fn inverter_without_gate_resistor() {
        let found = crate::testing::fingerprints(&super::Drv5, "drv-5_inverter_gate_resistor");
        assert_eq!(found, ["DRV-5:net /RST_MCU|part Q1"], "{found:?}");
    }

    #[test]
    fn capacitor_holds_the_drain() {
        // C2 on Q2's drain is only 100 pF. Right: C1, 100 nF, on Q1's
        assert_eq!(
            crate::testing::fingerprints(&super::Drv5, "drv-5_held_drain"),
            ["DRV-5:net /OFF_B|part Q2"]
        );
    }

    #[test]
    fn drain_into_no_input() {
        let found = crate::testing::fingerprints(&super::Drv5, "drv-5_bleed_load");
        assert_eq!(
            found,
            ["DRV-5:net /INV_A|part Q2", "DRV-5:net /INV_B|part Q3"],
            "{found:?}"
        );
    }

    #[test]
    fn a_design_without_values() {
        assert_eq!(
            crate::testing::fingerprints(&super::Drv5, "drv-5_no_values"),
            ["DRV-5:net /OFF|part Q1"]
        );
    }
}
