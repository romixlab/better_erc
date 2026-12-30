//! `LOGIC-5` Dependency loop in bring-up, update or recovery

use crate::boot::boot_6_exit::{Exit, HeldOff, causes, exit, held_off};
use crate::conn::circuit_protect::graph;
use crate::dbg::debug_pins::{DebugLine, DebugPort};
use crate::io::io_levels::ports;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::default_state::DefaultPower;
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::Cause as StateCause;
use erc_model::{PartId, PinId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Logic5;

static META: CheckMeta = CheckMeta {
    id: "LOGIC-5",
    category: "LOGIC",
    severity: Severity::Error,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &["SEQ-2"],
    params: &[],
};

impl Check for Logic5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two loops. Controllers that cannot start before their own firmware, or that of each other, has turned on their
    /// supply or released their reset: one finding for the controllers of a loop. And a controller whose debug port
    /// leaves the board only through a part that its own firmware has to wake.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let waits = waits(cx);
        let mut out: Vec<Finding> = loops(&waits)
            .iter()
            .map(|parts| start_finding(cx, parts, &waits))
            .collect();
        out.extend(controllers(cx).filter_map(|mcu| debug_finding(cx, mcu)));
        out
    }
}

/// The fitted MCUs, SoCs and FPGAs
fn controllers<'c>(cx: &'c Ctx) -> impl Iterator<Item = PartId> + 'c {
    cx.view()
        .fitted_components()
        .filter(|part| cx.classes().get(*part).is_programmable())
}

/// What a controller cannot start without: a pin that another part's firmware, or its own, has to drive
struct Wait {
    end: End,
    /// The pin turns on the controller's supply; else it is the controller's reset
    supply: bool,
}

/// What ends a wait
#[derive(Clone)]
enum End {
    /// A pin that pulls hold at the off level until a port drives it
    Pin(HeldOff),
    /// A transistor or a load switch that the pulls on its control line keep off until these ports drive the line
    Switch { part: PartId, ports: Vec<PinId> },
}

impl End {
    fn text(&self, cx: &Ctx) -> String {
        match self {
            End::Pin(held) => held.text(cx),
            End::Switch { part, ports } => format!(
                "{} stays off until {} switches it on",
                designators(cx, [*part]),
                pin_list(cx, ports)
            ),
        }
    }

    /// The part all of the ports are pins of
    fn driver_part(&self, cx: &Ctx) -> Option<PartId> {
        match self {
            End::Pin(held) => held.driver_part(cx),
            End::Switch { ports, .. } => {
                let parts: BTreeSet<PartId> =
                    ports.iter().map(|p| cx.board().pin(*p).part).collect();
                parts.first().copied().filter(|_| parts.len() == 1)
            }
        }
    }

    fn pins(&self) -> Vec<PinId> {
        match self {
            End::Pin(held) => {
                let mut pins = held.drivers.clone();
                pins.push(held.pin);
                pins
            }
            End::Switch { ports, .. } => ports.clone(),
        }
    }

    fn parts(&self, cx: &Ctx) -> BTreeSet<PartId> {
        match self {
            End::Pin(held) => {
                let mut parts = held.pulls.clone();
                parts.insert(cx.board().pin(held.pin).part);
                parts
            }
            End::Switch { part, .. } => BTreeSet::from([*part]),
        }
    }
}

/// What each controller waits for, by the part whose firmware ends the wait
type Waits = BTreeMap<PartId, BTreeMap<PartId, Vec<Wait>>>;

fn waits(cx: &Ctx) -> Waits {
    let mut out = Waits::new();
    let mut add = |waiting: PartId, end: End, supply: bool| {
        let by = end
            .driver_part(cx)
            .filter(|p| cx.classes().get(*p).is_programmable());
        if let Some(by) = by {
            out.entry(waiting)
                .or_default()
                .entry(by)
                .or_default()
                .push(Wait { end, supply });
        }
    };
    for part in controllers(cx) {
        let resets = cx
            .pins()
            .of_part(cx.view(), part, |what| matches!(what, PinUse::Reset { .. }));
        for held in resets.filter_map(|pin| held_off(cx, pin)) {
            add(part, End::Pin(held), false);
        }
    }
    let enables: BTreeSet<PinId> = cx
        .power_tree()
        .converters
        .iter()
        .filter_map(|c| c.enable)
        .collect();
    for enable in enables {
        let Some(held) = held_off(cx, enable) else {
            continue;
        };
        for part in without_supply(cx, &held.drivers) {
            add(part, End::Pin(held.clone()), true);
        }
    }
    for (switch, ports) in switches_off(cx) {
        for part in without_supply(cx, &ports) {
            let end = End::Switch {
                part: switch,
                ports: ports.clone(),
            };
            add(part, end, true);
        }
    }
    out
}

/// The transistors and load switches that are off before firmware runs, each with the ports that switch it on. Those
/// of a converter with an enable are left out.
fn switches_off(cx: &Ctx) -> Vec<(PartId, Vec<PinId>)> {
    let states = cx.power_states();
    let nothing = BTreeSet::new();
    let tree = cx.power_tree();
    let Some(power) = DefaultPower::of(ports(cx), states, tree, graph(cx), &nothing) else {
        return Vec::new();
    };
    let has_enable = |part: PartId| tree.of_part(part).any(|c| c.enable.is_some());
    let settled = states.feeds.iter().zip(&power.feeds);
    let off = settled.filter_map(|(feed, settled)| {
        let settled = settled.as_ref()?;
        let ports: Vec<PinId> = settled.ports.iter().map(|(pin, _)| *pin).collect();
        (!settled.is_on && !ports.is_empty() && !has_enable(feed.part))
            .then_some((feed.part, ports))
    });
    off.collect()
}

/// The controllers without any supply while one of `drivers` switches off what it switches
fn without_supply(cx: &Ctx, drivers: &[PinId]) -> BTreeSet<PartId> {
    let states = cx.power_states();
    let switched = states.switched.iter().map(|s| s.driver);
    switched
        .filter(|driver| drivers.contains(driver))
        .map(|driver| {
            let causes = BTreeSet::from([StateCause::SwitchedOff(driver)]);
            states.state(
                String::new(),
                causes,
                &BTreeMap::new(),
                cx.power_tree(),
                graph(cx),
            )
        })
        .flat_map(|state| states.unpowered(&state, cx.power_tree(), cx.board()))
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_programmable())
        .collect()
}

/// The shortest loops of controllers that wait for each other, each once, in the order of the wait
fn loops(waits: &Waits) -> Vec<Vec<PartId>> {
    let mut seen = BTreeSet::new();
    waits
        .keys()
        .filter_map(|start| loop_from(waits, *start))
        .filter(|parts| seen.insert(parts.iter().copied().collect::<BTreeSet<PartId>>()))
        .collect()
}

/// The shortest way over the waits from a controller back to it
fn loop_from(waits: &Waits, start: PartId) -> Option<Vec<PartId>> {
    let mut reached = BTreeSet::new();
    let mut queue = VecDeque::from([vec![start]]);
    while let Some(way) = queue.pop_front() {
        let at = way.last()?;
        for next in waits.get(at).into_iter().flat_map(BTreeMap::keys) {
            if *next == start {
                return Some(way);
            }
            if reached.insert(*next) {
                let mut longer = way.clone();
                longer.push(*next);
                queue.push_back(longer);
            }
        }
    }
    None
}

fn start_finding(cx: &Ctx, parts: &[PartId], waits: &Waits) -> Finding {
    let mut f = cx.finding(&META).parts(parts.iter().copied());
    let mut reasons = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let next = parts[(i + 1) % parts.len()];
        let own = waits.get(part).and_then(|by| by.get(&next));
        for wait in own.into_iter().flatten() {
            let end = &wait.end;
            f = f.related_pins(end.pins()).related_parts(end.parts(cx));
            let what = if wait.supply {
                format!("which leaves {} without a supply", designators(cx, [*part]))
            } else {
                format!("which leaves {} in reset", designators(cx, [*part]))
            };
            reasons.push(format!("{}, {what}", end.text(cx)));
        }
    }
    let who = if let [part] = parts {
        format!(
            "{} waits for its own firmware and never starts",
            designators(cx, [*part])
        )
    } else {
        format!(
            "{} wait for each other's firmware and never start",
            designators(cx, parts.iter().copied())
        )
    };
    f.message(format!("{who}: {}", and_list(&reasons)))
        .fix("a pull to the level that lets the controller start, or a start by something else such as a button or a supervisor")
        .candidate()
        .build()
}

/// The finding on a controller whose data and clock lines of the debug port reach no probe before its firmware runs
fn debug_finding(cx: &Ctx, mcu: PartId) -> Option<Finding> {
    let port = DebugPort::of(cx, mcu)?;
    let one = |line| {
        let mut pins = port.of_line(line);
        let pin = pins.next()?;
        pins.next().is_none().then_some(pin)
    };
    let lines = [one(DebugLine::Data)?, one(DebugLine::Clock)?];
    let Exit::Blocked(parts) = exit(cx, mcu, &lines) else {
        return None;
    };
    let who = designators(cx, [mcu]);
    let mut f = cx
        .finding(&META)
        .part(mcu)
        .parts(parts.iter().copied())
        .related_pins(lines);
    let mut reasons = Vec::new();
    for part in &parts {
        for cause in causes(cx, *part, mcu) {
            f = f.related_pins(cause.pins()).related_parts(cause.parts());
            reasons.push(cause.text(cx, *part, mcu));
        }
    }
    Some(
        f.message(format!(
            "the debug port of {who}, {}, leaves the board only through {}, which the firmware of {who} has to turn on: {}. Without working firmware no probe reaches {who}",
            pin_list(cx, &lines),
            designators(cx, parts.iter().copied()),
            and_list(&reasons)
        ))
        .fix("a pull that keeps the part on the debug lines on, or a debug connector in front of it")
        .candidate()
        .build(),
    )
}

inventory::submit!(Registered(&Logic5));

#[cfg(test)]
mod tests {
    #[test]
    fn controllers_that_wait_for_themselves() {
        // U1 turns on the regulator of its own supply, U3 and U4 hold each other in reset, U5 has its debug port
        // behind a switch that it enables itself. Right: U6 with a button that starts its regulator too, U8 held in
        // reset by U9 alone, U10 with its debug port behind a switch that is on by default
        let found = crate::testing::fingerprints(&super::Logic5, "logic-5_waiting_controllers");
        assert_eq!(
            found,
            [
                "LOGIC-5:part U1",
                "LOGIC-5:part U3|part U4",
                "LOGIC-5:part U5|part U7"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_controller_that_switches_its_own_transistor() {
        // U1 holds the gate of Q1, which switches its own supply, and the pull-up keeps Q1 off without it. Right: U2,
        // whose transistor Q2 is on by its pull-down
        let found = crate::testing::fingerprints(&super::Logic5, "logic-5_switched_supply");
        assert_eq!(found, ["LOGIC-5:part U1"], "{found:?}");
    }
}
