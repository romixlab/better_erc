//! `LOGIC-7` Open-drain output alone on a net without a pull-up

use crate::io::{pulled_inside, switches_resistor};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pin_name::functions;
use erc_model::part_data::PullSide;
use erc_model::{EcadPinType, NetId, PartClass, PinId};
use std::collections::BTreeSet;

pub struct Logic7;

static META: CheckMeta = CheckMeta {
    id: "LOGIC-7",
    category: "LOGIC",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[Param {
        name: "max_hops",
        default: 2.0,
        unit: "parts",
        doc: "how many resistors, diodes or ferrites in series a pull-up may go through to its rail (an LED and its resistor)",
        choices: &[],
    }],
};

/// Whether `start` reaches a net `target` accepts through fitted two-pin resistors, diodes (LEDs), ferrites and
/// inductors, `hops` deep
fn pulled(cx: &Ctx, start: NetId, hops: usize, target: &dyn Fn(NetId) -> bool) -> bool {
    let b = cx.board();
    let classes = cx.classes();
    let mut seen = BTreeSet::from([start]);
    let mut frontier = vec![start];
    for _ in 0..hops {
        let mut next = Vec::new();
        for n in frontier {
            for pin in net_pins(b, n) {
                let part = b.pin(pin).part;
                let c = classes.get(part);
                if !cx.fitted(part)
                    || b.part(part).pins.len() != 2
                    || !(c.is_resistor()
                        || c.is_diode()
                        || matches!(c, PartClass::FerriteBead | PartClass::Inductor))
                {
                    continue;
                }
                for other in &b.part(part).pins {
                    let Some(m) = b.pin(*other).net else { continue };
                    if m == n || !seen.insert(m) {
                        continue;
                    }
                    if target(m) {
                        return true;
                    }
                    next.push(m);
                }
            }
        }
        frontier = next;
    }
    false
}

/// Whether an output typed open emitter is a flag by its name (power good, fault, interrupt). Such an output pulls
/// low: the type stands for open drain in the symbol.
fn is_open_drain_flag(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    p.etype.get() == Some(&EcadPinType::OpenEmitter)
        && functions(p.function_text())
            .iter()
            .any(|f| f.function.is_flag())
}

/// Whether a part has no use for a logic level on its pins: a test point, or a coil that is the load of the output
fn reads_no_level(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::TestPoint | PartClass::Relay | PartClass::Motor | PartClass::Solenoid
    )
}

impl Check for Logic7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Signal nets whose output-capable pins on fitted parts are all open collector (open drain) or all open emitter
    /// (KiCad pin types), with a pin of another part to receive (no test point and no coil, [`reads_no_level`]), and no resistor (or LED and resistor) up to a rail for
    /// open collectors, down to ground for open emitters. A bidirectional pin is not counted as a driver: its
    /// direction (and internal pull) needs pin roles (`NET-7`). A controller's open-drain pin that reaches no logic
    /// input switches a resistor or leaves the board, and is left out ([`switches_resistor`]). Part internals
    /// (CFG-11) type a connector's pins (a fan's tach is open collector). A pull inside a part on the net counts
    /// ([`pulled_inside`]: a hub's over-current input, a fan's PWM input). A flag typed open emitter is judged as open
    /// drain ([`is_open_drain_flag`]).
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let hops = cx.param(&META, "max_hops") as usize;
        let mut out = Vec::new();
        for n in (0..b.nets.len()).map(NetId::from_index) {
            if power.is_power_net(n) {
                continue;
            }
            let pins: Vec<PinId> = net_pins(b, n)
                .filter(|p| cx.fitted(b.pin(*p).part))
                .collect();
            let ty = |p: &PinId| b.pin(*p).etype.get().copied();
            let (oc, oe): (Vec<PinId>, Vec<PinId>) = pins
                .iter()
                .copied()
                .filter(|p| {
                    matches!(
                        ty(p),
                        Some(EcadPinType::OpenCollector | EcadPinType::OpenEmitter)
                    )
                })
                .partition(|p| {
                    ty(p) == Some(EcadPinType::OpenCollector) || is_open_drain_flag(cx, *p)
                });
            let push_pull = pins.iter().any(|p| {
                matches!(
                    ty(p),
                    Some(EcadPinType::Output | EcadPinType::TriState | EcadPinType::PowerOut)
                )
            });
            if push_pull || (oc.is_empty() == oe.is_empty()) {
                continue;
            }
            let (drivers, up) = if oc.is_empty() {
                (oe, false)
            } else {
                (oc, true)
            };
            let driver_parts: BTreeSet<_> = drivers.iter().map(|p| b.pin(*p).part).collect();
            let receivers = pins.iter().any(|p| {
                let part = b.pin(*p).part;
                !driver_parts.contains(&part) && !reads_no_level(cx.classes().get(part))
            });
            if !receivers || switches_resistor(cx, n, &drivers) {
                continue;
            }
            let target = |m: NetId| {
                if up {
                    power.is_rail(m) && power.volts(m).is_none_or(|v| v > 0.0)
                } else {
                    power.is_ground(m)
                }
            };
            let side = if up { PullSide::Up } else { PullSide::Down };
            if pulled_inside(cx, n, side) || pulled(cx, n, hops, &target) {
                continue;
            }
            let shown: Vec<String> = drivers.iter().map(|p| b.pin_name(*p)).collect();
            let (kind, missing, fix) = if up {
                (
                    "open-collector (open-drain)",
                    "pull-up",
                    "a pull-up to the receiver's rail, sized per IO-17",
                )
            } else {
                ("open-emitter", "pull-down", "a pull-down to ground")
            };
            out.push(
                cx.finding(&META)
                    .net(n)
                    .parts(driver_parts.iter().copied())
                    .related_pins(drivers.iter().copied())
                    .message(format!(
                        "{} is driven only by {kind} output{} {} and has no {missing}: it floats when released",
                        b.net(n).name,
                        if drivers.len() > 1 { "s" } else { "" },
                        shown.join(", ")
                    ))
                    .fix(fix)
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Logic7));

#[cfg(test)]
mod tests {
    #[test]
    fn open_drain_without_pull_up() {
        // U1's open-collector OUT into U3 with no pull-up; U2's with R1 to +3V3; U4's through LED D1 and R2 to +3V3;
        // U5's output alone on its net
        assert_eq!(
            crate::testing::fingerprints(&super::Logic7, "logic-7_open_drain"),
            ["LOGIC-7:net /CMP1|part U1"]
        );
    }

    #[test]
    fn controller_switching_a_resistor() {
        // U1's open-drain PA1 through R1 to header J1 and PA2 through R2 onto CC2: no logic input to float
        assert_eq!(
            crate::testing::fingerprints(&super::Logic7, "logic-7_mcu_switched_resistor"),
            [] as [&str; 0]
        );
        // U1's open-drain PA1 into U2 and PA2 through R1 into U3, no pull-up on either
        assert_eq!(
            crate::testing::fingerprints(&super::Logic7, "logic-7_mcu_open_drain_receiver"),
            ["LOGIC-7:net /RST_R|part U1", "LOGIC-7:net /RST|part U1"]
        );
    }

    #[test]
    fn fan_tach_behind_a_connector() {
        // Four 4-wire fans (pc-fan-4pin): J1, J2 by their Internals field, J4 by the project file; the tach of J1, J2
        // and J4 only pulled down (R11, R21, R41), J3's pulled up by R30. Open-drain U2 and U3 drive the fans' PWM
        // inputs, which the fans pull up themselves.
        let found = crate::testing::fingerprints(&super::Logic7, "logic-7_fan_tach");
        assert_eq!(
            found,
            [
                "LOGIC-7:net /TACH1|part J1",
                "LOGIC-7:net /TACH2|part J2",
                "LOGIC-7:net /TACH4|part J4"
            ],
            "{found:?}"
        );
    }

    /// PG typed open emitter: U1's with a pull-up, U2's without. U3 switches the coil of K1 and drives an input of U5
    /// that nothing pulls up. U4's open-emitter output has a pull-up where it needs a pull-down.
    #[test]
    fn flags_typed_open_emitter_and_coils() {
        let found = crate::testing::fingerprints(&super::Logic7, "logic-7_flags_and_coils");
        assert_eq!(
            found,
            [
                "LOGIC-7:net /LEVEL|part U4",
                "LOGIC-7:net /PG_B|part U2",
                "LOGIC-7:net /SENSE|part U3"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn pulled_up_inside_the_receiver() {
        // The hub U1 pulls its over-current input up (DS00001692 p. 4); nothing is known of the hub U3
        let found = crate::testing::fingerprints(&super::Logic7, "io-15_internal_pull_ups");
        assert!(
            found.contains(&"LOGIC-7:net /USB_FLT_B|part U4".to_owned()),
            "{found:?}"
        );
        assert!(!found.iter().any(|f| f.contains("/USB_FLT_A")), "{found:?}");
    }
}
