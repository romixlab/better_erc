//! `DRV-14` Inductive load switched without a freewheel path

use super::drv_15::half_bridges;
use super::{designators, unclamped};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::{NetId, PartClass};
use std::collections::BTreeSet;

pub struct Drv14;

static META: CheckMeta = CheckMeta {
    id: "DRV-14",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Drv14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A fitted motor, solenoid or transformer, or a part whose internals have inductive load pins (CFG-11: a fan
    /// behind a connector), with a load pin switched by a transistor and no freewheel diode, TVS or RC across the
    /// load or the switch. Between the two MOSFETs of a half-bridge their body diodes take the current. Relays are
    /// `DRV-9`.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let bridged: BTreeSet<NetId> = half_bridges(cx)
            .into_iter()
            .filter(|(_, low)| cx.classes().get(low.part).is_mosfet())
            .map(|(_, low)| low.drain)
            .collect();
        let mut out = Vec::new();
        for load in cx.view().fitted_components() {
            let class = cx.classes().get(load);
            let behind = b
                .part(load)
                .pins
                .iter()
                .any(|p| b.internals.role(*p).is_some_and(|r| r.inductive));
            let what = if matches!(
                class,
                PartClass::Motor | PartClass::Solenoid | PartClass::Transformer
            ) {
                class.name().to_owned()
            } else if behind {
                format!("the inductive load on {}", class.name())
            } else {
                continue;
            };
            for (net, switches) in unclamped(cx, load, false) {
                if bridged.contains(&net) {
                    continue;
                }
                out.push(
                    cx.finding(&META)
                        .part(load)
                        .net(net)
                        .related_parts(switches.iter().copied())
                        .message(format!(
                            "{what} {} is switched on {} by {} with no freewheel diode, TVS or snubber: interrupting its current drives the switch into avalanche",
                            b.part(load).designator,
                            b.net(net).name,
                            designators(cx, switches.iter().copied())
                        ))
                        .fix("a freewheel diode (fast or Schottky) across the load, or a TVS across the switch where a fast decay is needed")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Drv14));

#[cfg(test)]
mod tests {
    #[test]
    fn loads_without_freewheel() {
        let found = crate::testing::fingerprints(&super::Drv14, "drv-14_inductive_loads");
        assert_eq!(found, ["DRV-14:net /VALVE_SW|part SOL1"], "{found:?}");
    }

    #[test]
    fn fan_pwm_pin_is_no_load_path() {
        let found = crate::testing::fingerprints(&super::Drv14, "drv-14_fan_header");
        assert_eq!(found, ["DRV-14:net /PUMP_SW|part M1"], "{found:?}");
    }

    #[test]
    fn half_bridges_freewheel_through_their_mosfets() {
        // M4 and M5 are on half-bridges
        let found = crate::testing::fingerprints(&super::Drv14, "drv-24_braking_energy");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn fans_behind_connectors() {
        // 3-wire fans J1 and J3 (pc-fan-3pin) switched low side by Q1 and Q3, J3 with freewheel diode D3; fan M2
        // (pc-fan-4pin) on plain pins, its PWM input switched by Q2
        let found = crate::testing::fingerprints(&super::Drv14, "drv-14_fan_connector");
        assert_eq!(found, ["DRV-14:net /FAN1_LOW|part J1"], "{found:?}");
    }
}
