//! `SEQ-12` Supervisor or watchdog output that resets nothing

use super::supervision::{Guard, Watchdog, word};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartClass, PartId};
use std::collections::BTreeSet;

pub struct Seq12;

static META: CheckMeta = CheckMeta {
    id: "SEQ-12",
    category: "SEQ",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Seq12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The supervisors and watchdogs none of whose outputs acts on anything, and as candidates those that act while
    /// nothing kicks their watchdog input
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let guards = cx.view().fitted_components();
        guards
            .filter_map(|part| Guard::of(cx, part))
            .filter_map(|guard| judge(cx, &guard))
            .collect()
    }
}

fn judge(cx: &Ctx, guard: &Guard) -> Option<Finding> {
    let nets = guard.outputs.iter().filter_map(|pin| connected(cx, *pin));
    let idle: Option<Vec<BTreeSet<PartId>>> = nets.map(|net| idle(cx, guard.part, net)).collect();
    match idle {
        Some(parts) => Some(unused(cx, guard, &parts.into_iter().flatten().collect())),
        None => unkicked(cx, guard.part, guard.watchdog.as_ref()?),
    }
}

/// The parts that pull, filter or show a net that no part takes a signal from. `None` when one may: an input, a
/// transistor, a connector, or a net that is a supply.
fn idle(cx: &Ctx, own: PartId, start: NetId) -> Option<BTreeSet<PartId>> {
    let b = cx.board();
    if cx.power().is_power_net(start) {
        return None;
    }
    let mut parts: BTreeSet<PartId> = BTreeSet::new();
    let mut seen = BTreeSet::from([start]);
    let mut open = vec![start];
    while let Some(net) = open.pop() {
        for part in net_pins(b, net).map(|pin| b.pin(pin).part) {
            if part == own || !cx.fitted(part) {
                continue;
            }
            let is_idle = matches!(
                cx.classes().get(part),
                PartClass::Resistor
                    | PartClass::Capacitor { .. }
                    | PartClass::Diode { .. }
                    | PartClass::FerriteBead
                    | PartClass::Inductor
                    | PartClass::Switch { .. }
                    | PartClass::Jumper
                    | PartClass::TestPoint
            );
            if !is_idle {
                return None;
            }
            parts.insert(part);
        }
        for edge in cx.conduction().edges_at(net).filter(|e| e.part != own) {
            let far = edge.far(net);
            let is_followed = !matches!(edge.element, Element::Capacitor(_));
            if is_followed && !cx.power().is_power_net(far) && seen.insert(far) {
                open.push(far);
            }
        }
    }
    Some(parts)
}

fn unused(cx: &Ctx, guard: &Guard, idle: &BTreeSet<PartId>) -> Finding {
    let who = &cx.board().part(guard.part).designator;
    let outputs = pin_list(cx, &guard.outputs);
    let what = if idle.is_empty() {
        format!("{outputs} is open")
    } else {
        let parts = designators(cx, idle.iter().copied());
        format!("{outputs} leads to nothing but {parts}")
    };
    cx.finding(&META)
        .part(guard.part)
        .related_pins(guard.outputs.iter().copied())
        .related_parts(idle.iter().copied())
        .message(format!(
            "the supervisor {who} resets nothing: {what}"
        ))
        .fix("its output to the reset input of the controller, or to the enable of the supply it guards")
        .build()
}

/// The candidate on a watchdog that resets something while nothing toggles its input. An open input is none where the
/// datasheet says that this turns the watchdog off, nor is any with a pin that may do so.
fn unkicked(cx: &Ctx, part: PartId, watchdog: &Watchdog) -> Option<Finding> {
    let b = cx.board();
    let mut pins = b.part(part).pins.iter();
    if pins.any(|pin| *pin != watchdog.pin && may_disable(&word(cx, *pin))) {
        return None;
    }
    let mut tied = None;
    let mut others = BTreeSet::new();
    let how = match connected(cx, watchdog.pin) {
        None if watchdog.is_off_open => return None,
        None => "is open".to_owned(),
        Some(net) if cx.power().is_power_net(net) => {
            tied = Some(net);
            format!("is tied to {}", b.net(net).name)
        }
        Some(net) => {
            others = idle(cx, part, net)?;
            format!(
                "leads to nothing but {}",
                designators(cx, others.iter().copied())
            )
        }
    };
    let pin = pin_list(cx, &[watchdog.pin]);
    Some(
        cx.finding(&META)
            .part(part)
            .pin(watchdog.pin)
            .related_nets(tied)
            .related_parts(others)
            .candidate()
            .message(format!(
                "{pin} {how}: nothing kicks the watchdog, which resets the board again and again unless the datasheet says that this turns it off"
            ))
            .fix("a pin of the controller on the watchdog input, or the state that the datasheet gives for no watchdog")
            .build(),
    )
}

/// Whether a pin of this name may turn a watchdog off or set its time: `WDS`, `CWD`, `SET0`, `EN`
fn may_disable(name: &str) -> bool {
    ["WD", "CWD", "SET", "EN"]
        .iter()
        .any(|stem| name.starts_with(stem) && name != "WDO")
}

inventory::submit!(Registered(&Seq12));

#[cfg(test)]
mod tests {
    use super::may_disable;

    #[test]
    fn supervisors_that_reset_nothing() {
        // U2's output is open, U3's has a pull-up, a capacitor and a test point only; the watchdog input of U6 is tied
        // to ground, a candidate. Right: U4 on the controller, U5 on a transistor, U7 whose open watchdog input is off
        let found = crate::testing::fingerprints(&super::Seq12, "seq-12_reset_of_nothing");
        assert_eq!(
            found,
            [
                "SEQ-12:part U2",
                "SEQ-12:part U3",
                "SEQ-12:part U6|pin U6.4",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn pins_that_turn_a_watchdog_off() {
        for name in ["WDS", "CWD", "SET0", "EN"] {
            assert!(may_disable(name), "{name}");
        }
        for name in ["WDO", "MR", "RESET"] {
            assert!(!may_disable(name), "{name}");
        }
    }

    #[test]
    fn supervisor_known_by_its_symbol_alone() {
        // No part of the board has part data
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector_Generic:Conn_01x02",
                "PWR",
                &[("Pin_1", "passive", "+3V3"), ("Pin_2", "passive", "GND")],
            ),
            (
                "U1",
                "Power_Supervisor:OpenDrain_Fixture",
                "SUPERVISOR",
                &[
                    (
                        "~{RESET}",
                        "open_collector",
                        "unconnected-(U1-~{RESET}-Pad1)",
                    ),
                    ("GND", "power_in", "GND"),
                    ("VDD", "power_in", "+3V3"),
                ],
            ),
        ]);
        let report =
            crate::run_with(&[&super::Seq12], &design, &crate::RunOptions::default()).unwrap();
        let [found] = &report.findings[..] else {
            panic!("one finding: {:?}", report.findings);
        };
        assert_eq!(found.fingerprint_names(), "SEQ-12:part U1");
    }
}
