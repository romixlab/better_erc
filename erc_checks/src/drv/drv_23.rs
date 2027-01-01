//! `DRV-23` Parallel MOSFETs without a gate resistor each

use super::drv_driver::gate_drivers;
use super::drv_gate::{Fet, NETS_MAX, fet};
use super::{designators, switches_on};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::class::Channel;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv23;

static META: CheckMeta = CheckMeta {
    id: "DRV-23",
    category: "DRV",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &["DRV-19"],
    params: &[Param {
        name: "slow_gate",
        default: 1000.0,
        unit: "Ω",
        doc: "the shared gate resistance from which the MOSFETs switch too slowly to ring against each other",
        choices: &[],
    }],
};

/// What makes the edges at a gate
enum Driver {
    Pin(PinId),
    /// A transistor to a rail and one to ground
    Stage(BTreeSet<PartId>),
}

/// The driver of a gate with the parts and the resistance on the way to it
struct Way {
    driver: Driver,
    parts: BTreeSet<PartId>,
    ohms: f64,
}

impl Check for Drv23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// MOSFETs of several packages with the same drain, source and gate net, whose gate a gate driver, a logic output
    /// or a discrete push-pull stage switches through less than `slow_gate`, with no capacitor at the gate. A gate
    /// driver output straight on the gates is `DRV-19`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut groups: BTreeMap<(NetId, NetId, NetId, bool), BTreeSet<PartId>> = BTreeMap::new();
        for f in cx.conduction().edges.iter().filter_map(|e| fet(cx, e)) {
            groups
                .entry((f.gate, f.drain, f.base, f.channel == Channel::N))
                .or_default()
                .insert(f.part);
        }
        // Two pairs back to back share one gate net and are one finding
        let mut by_gate: BTreeMap<NetId, BTreeSet<PartId>> = BTreeMap::new();
        for ((gate, ..), parts) in groups {
            if parts.len() > 1 {
                by_gate.entry(gate).or_default().extend(parts);
            }
        }
        let outputs: BTreeSet<PinId> = gate_drivers(cx)
            .into_iter()
            .flat_map(|d| d.outputs)
            .collect();
        by_gate
            .iter()
            .filter_map(|(gate, parts)| judge(cx, *gate, parts, &outputs))
            .collect()
    }
}

fn judge(
    cx: &Ctx,
    gate: NetId,
    fets: &BTreeSet<PartId>,
    outputs: &BTreeSet<PinId>,
) -> Option<Finding> {
    let b = cx.board();
    let slowed = cx
        .conduction()
        .edges_at(gate)
        .any(|e| matches!(e.element, Element::Capacitor(_)));
    if cx.power().is_power_net(gate) || slowed {
        return None;
    }
    let drive = driver(cx, gate, fets, outputs)?;
    if let Driver::Pin(pin) = drive.driver
        && outputs.contains(&pin)
        && drive.parts.is_empty()
    {
        return None;
    }
    let shared = if drive.parts.is_empty() {
        "with no gate resistor".to_owned()
    } else {
        format!(
            "behind {}",
            designators(cx, drive.parts.iter().copied())
        )
    };
    let (by, pins, stage) = match drive.driver {
        Driver::Pin(pin) => (b.pin_name(pin), vec![pin], BTreeSet::new()),
        Driver::Stage(parts) => (designators(cx, parts.iter().copied()), Vec::new(), parts),
    };
    Some(
        cx.finding(&META)
            .parts(fets.iter().copied())
            .net(gate)
            .related_parts(drive.parts.iter().copied())
            .related_parts(stage)
            .related_pins(pins)
            .message(format!(
                "{} are in parallel and {by} switches their joined gates {shared}: without a resistor at each gate they can ring against each other at every edge",
                designators(cx, fets.iter().copied())
            ))
            .fact("shared gate resistance", format_si(drive.ohms, Unit::Ohm), Provenance::Derived { rule: "the resistors between the driver and the joined gates".to_owned() })
            .input("shared gate resistance", drive.ohms)
            .fix("a resistor of a few ohms at each gate, with or without the shared one")
            .build(),
    )
}

/// The nearest driver of a gate through resistors that add up to less than `slow_gate`
fn driver(
    cx: &Ctx,
    gate: NetId,
    fets: &BTreeSet<PartId>,
    outputs: &BTreeSet<PinId>,
) -> Option<Way> {
    let slow = cx.param(&META, "slow_gate");
    let mut open = vec![(gate, BTreeSet::new(), 0.0)];
    let mut seen = BTreeSet::from([gate]);
    let mut next = 0;
    while let Some((net, parts, ohms)) = open.get(next).cloned() {
        next += 1;
        if let Some(driver) = drives(cx, net, fets, outputs) {
            return Some(Way {
                driver,
                parts,
                ohms,
            });
        }
        for edge in cx.conduction().edges_at(net) {
            let add = match edge.element {
                Element::Resistor(Some(ohms)) => ohms,
                Element::Short | Element::Ferrite => 0.0,
                _ => continue,
            };
            let far = edge.far(net);
            if cx.power().is_power_net(far) || ohms + add >= slow || !seen.insert(far) {
                continue;
            }
            let mut parts = parts.clone();
            parts.insert(edge.part);
            open.push((far, parts, ohms + add));
        }
        if seen.len() > NETS_MAX {
            return None;
        }
    }
    None
}

/// What drives a net with fast edges both ways: an output of a gate driver, a push-pull pin of a logic part or an
/// MCU, or a transistor to a rail with one to ground
fn drives(
    cx: &Ctx,
    net: NetId,
    fets: &BTreeSet<PartId>,
    outputs: &BTreeSet<PinId>,
) -> Option<Driver> {
    let b = cx.board();
    let pin = net_pins(b, net).find(|p| {
        let part = b.pin(*p).part;
        let class = cx.classes().get(part);
        let logic = class.is_programmable() || matches!(class, PartClass::Logic { .. });
        let push_pull = matches!(
            cx.pins().drive(*p),
            Some(Drive::PushPull | Drive::Tristate | Drive::Bidirectional)
        );
        cx.fitted(part) && (outputs.contains(p) || (logic && push_pull))
    });
    if let Some(pin) = pin {
        return Some(Driver::Pin(pin));
    }
    let stage: Vec<(PartId, NetId, NetId)> = switches_on(cx, net)
        .into_iter()
        .filter(|(part, ..)| !fets.contains(part))
        .collect();
    let power = cx.power();
    let to_rail = stage.iter().any(|(.., far)| power.is_rail(*far));
    let to_ground = stage.iter().any(|(.., far)| power.is_ground(*far));
    (to_rail && to_ground).then(|| Driver::Stage(stage.iter().map(|(part, ..)| *part).collect()))
}

inventory::submit!(Registered(&Drv23));

#[cfg(test)]
mod tests {
    #[test]
    fn parallel_gates_joined_straight() {
        // Q1 and Q2 behind one 10 Ω resistor of a gate driver; Q3 and Q4 at a pin of an MCU; Q5 and Q6 behind 4.7 Ω at
        // a push-pull stage. Right or not judged: Q9 and Q10 with a resistor each, Q11 and Q12 as a load switch pulled
        // by one transistor, Q14 and Q15 with a capacitor at their gates, Q16 and Q17 with their own drains, Q18 and Q19
        // straight on a gate driver (DRV-19)
        let found = crate::testing::fingerprints(&super::Drv23, "drv-23_parallel_gates");
        assert_eq!(
            found,
            [
                "DRV-23:net /GATE1|part Q1|part Q2",
                "DRV-23:net /GATE2|part Q3|part Q4",
                "DRV-23:net /GATE3|part Q5|part Q6",
            ],
            "{found:?}"
        );
    }
}
