//! `IO-8` Pull-up or pull-down missing where one is needed

use super::{button_sides, net_pulls, switches, switches_resistor};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::{PinFunction, functions};
use erc_model::{EcadPinType, NetId, PinId};
use std::collections::BTreeMap;

pub struct Io8;

static META: CheckMeta = CheckMeta {
    id: "IO-8",
    category: "IO",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::Values],
    overlaps: &[],
    params: &[],
};

/// Whether a fitted diode passes the pull of the net behind it on to `net`: up through a diode with its cathode on
/// `net`, down through one with its anode there (a power button that pulls several enables low through diodes)
fn pulled_through_diode(cx: &Ctx, net: NetId, up: bool) -> bool {
    cx.conduction().edges_at(net).any(|e| {
        let (near, far) = if up { (e.b, e.a) } else { (e.a, e.b) };
        let behind = || net_pulls(cx, far);
        e.element == Element::Diode
            && near == net
            && cx.fitted(e.part)
            && if up {
                behind().pulled_up()
            } else {
                !behind().down.is_empty()
            }
    })
}

impl Check for Io8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A switch to a rail or ground with no fitted pull to the other level on its signal side, also none behind a
    /// diode ([`pulled_through_diode`]), and an
    /// open-drain output (pin type) that is no interrupt, fault or power-good flag (IO-15) and no I2C line
    /// (I2C-1) on a net with an MCU pin and no pull-up: the firmware must enable an internal pull. A controller's
    /// own open-drain pin that reaches no logic input needs no pull ([`switches_resistor`]). Errata that
    /// rule internal pulls out (RP2350-E9) need part data (CFG-5) and are not judged here.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for sw in switches(cx) {
            let Some((far, signals)) = button_sides(cx, sw) else {
                continue;
            };
            let to_ground = power.is_ground(far);
            for net in signals {
                let p = net_pulls(cx, net);
                let opposite = if to_ground { &p.up } else { &p.down };
                if !opposite.is_empty() || pulled_through_diode(cx, net, to_ground) {
                    continue;
                }
                let (pull, level) = if to_ground {
                    ("pull-up", "high")
                } else {
                    ("pull-down", "low")
                };
                out.push(
                    cx.finding(&META)
                        .net(net)
                        .part(sw)
                        .related_nets([far])
                        .message(format!(
                            "{} pulls {} to {} with no external {pull}: the reader needs an internal {pull} to see it {level} while released",
                            b.part(sw).designator,
                            b.net(net).name,
                            b.net(far).name
                        ))
                        .fix(format!("an external {pull}, or the internal one enabled in the firmware's pin setup and noted in the programmer report"))
                        .build(),
                );
            }
        }
        // Open-drain outputs read by a controller
        let mut nets: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            for pin in &b.part(part).pins {
                let p = b.pin(*pin);
                let open = matches!(
                    p.etype.get(),
                    Some(EcadPinType::OpenCollector | EcadPinType::OpenEmitter)
                );
                let named = functions(p.function_text()).iter().any(|f| {
                    f.function.is_flag()
                        || matches!(f.function, PinFunction::I2cScl | PinFunction::I2cSda)
                });
                if let Some(net) = p.net
                    && open
                    && !named
                    && !power.is_power_net(net)
                {
                    nets.entry(net).or_default().push(*pin);
                }
            }
        }
        for (net, pins) in nets {
            let reader = net_pins(b, net).any(|p| {
                let part = b.pin(p).part;
                cx.fitted(part) && cx.classes().get(part).is_programmable()
            });
            if !reader || net_pulls(cx, net).pulled_up() || switches_resistor(cx, net, &pins) {
                continue;
            }
            out.push(
                pins.iter()
                    .fold(cx.finding(&META).net(net), |f, p| f.pin(*p))
                    .message(format!(
                        "{} on {} is open-drain with no external pull-up: the controller needs its internal pull-up enabled",
                        pin_list(cx, &pins),
                        b.net(net).name
                    ))
                    .fix("an external pull-up to the reader's IO rail, or the internal one in the firmware's pin setup and the programmer report")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Io8));

#[cfg(test)]
mod tests {
    #[test]
    fn internal_pulls_needed() {
        let found = crate::testing::fingerprints(&super::Io8, "io-8_internal_pulls");
        assert_eq!(
            found,
            [
                "IO-8:net /BTN_DN|part SW2",
                "IO-8:net /BTN_UP|part SW1",
                "IO-8:net /LIGHT_DRDY|pin U2.3"
            ],
            "{found:?}"
        );
    }

    /// Quiet: SW1, pulled up through D1. D2 of SW2 is the other way round and holds nothing up
    #[test]
    fn pull_up_behind_a_diode() {
        let found = crate::testing::fingerprints(&super::Io8, "io-8_pull_behind_diode");
        assert_eq!(found, ["IO-8:net /KEY_B|part SW2"], "{found:?}");
    }

    #[test]
    fn pull_up_behind_a_series_resistor() {
        let found = crate::testing::fingerprints(&super::Io8, "io-8_series_pull");
        assert_eq!(found, ["IO-8:net /DRDY_B|pin U3.3"], "{found:?}");
    }

    #[test]
    fn controller_switching_a_resistor() {
        let found = crate::testing::fingerprints(&super::Io8, "logic-7_mcu_switched_resistor");
        assert!(found.is_empty(), "{found:?}");
        let found = crate::testing::fingerprints(&super::Io8, "logic-7_mcu_open_drain_receiver");
        assert_eq!(
            found,
            ["IO-8:net /RST_R|pin U1.4", "IO-8:net /RST|pin U1.3"],
            "{found:?}"
        );
    }
}
