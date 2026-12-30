//! `PAS-26` Wirewound resistor where its inductance matters

use crate::meta::*;
use crate::rf::rf_ports::is_antenna;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::part_nets;
use erc_analysis::passive_role::{Assignment, PassiveRole};
use erc_analysis::passive_tech::{PassiveKind, Stated};
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{Fact, NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas26;

static META: CheckMeta = CheckMeta {
    id: "PAS-26",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[Param {
        name: "antenna_series_max",
        default: 22.0,
        unit: "nH",
        doc: "the largest inductor that an antenna line is followed through; a larger one feeds a supply into it",
        choices: &[],
    }],
};

/// The largest resistor in an antenna line or from it to ground that carries the signal, ohms: that of a 3 dB pad in
/// a 50 Ω line is 292 Ω. A larger one bleeds charge off, where an inductance does nothing.
const LINE_OHMS_MAX: f64 = 300.0;

/// The most parts in series that an antenna line is followed through
const LINE_PARTS_MAX: usize = 8;

/// Where a resistor's inductance does harm
struct Place {
    /// The parts whose pins it serves
    served: BTreeSet<PartId>,
    role: &'static str,
    /// What makes the role an assumption
    assumed: Option<Provenance>,
    harm: &'static str,
}

impl Check for Pas26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each resistor of which an order code is wirewound, and not wound without inductance, in a place with fast edges: at
    /// a gate or base, in a snubber or a rail's damping, at the ends of a line, and as the shunt that a switching
    /// converter reads
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let lines = antenna_lines(cx);
        cx.passive_tech()
            .iter()
            .filter(|(_, p)| p.kind == PassiveKind::Resistor)
            .filter_map(|(part, p)| {
                let coils = p.each(PassiveParam::NonInductive);
                let wound = p
                    .each(PassiveParam::Technology)
                    .into_iter()
                    .zip(coils)
                    .find_map(|(made_of, plain)| {
                        let made_of = made_of?;
                        let wound = made_of.technology() == Some(Technology::Wirewound);
                        let plain = plain.and_then(|s| s.value().flag()) == Some(true);
                        (wound && !plain).then_some(made_of)
                    })?;
                let place = cx
                    .passive_roles()
                    .get(part)
                    .iter()
                    .find_map(|f| by_role(cx, f))
                    .or_else(|| in_line(cx, part, &lines))?;
                Some(finding(cx, part, wound, &place))
            })
            .collect()
    }
}

fn by_role(cx: &Ctx, fact: &Fact<Assignment>) -> Option<Place> {
    let serves = fact.value.serves.iter();
    Some(Place {
        harm: harm(cx, fact)?,
        served: serves.map(|p| cx.board().pin(*p).part).collect(),
        role: fact.value.role.name(),
        assumed: matches!(fact.source, Provenance::Assumed { .. }).then(|| fact.source.clone()),
    })
}

/// The nets of the line to each fitted antenna, through capacitors, small inductors and small resistors, with the
/// antenna
fn antenna_lines(cx: &Ctx) -> BTreeMap<NetId, PartId> {
    let henries_max = cx.param(&META, "antenna_series_max") * 1e-9;
    let mut lines = BTreeMap::new();
    for antenna in cx.view().fitted_components() {
        if !is_antenna(cx, antenna) {
            continue;
        }
        let mut last: Vec<NetId> = part_nets(cx.board(), antenna).into_iter().collect();
        for _ in 0..=LINE_PARTS_MAX {
            last.retain(|n| !cx.power().is_power_net(*n) && !lines.contains_key(n));
            lines.extend(last.iter().map(|n| (*n, antenna)));
            last = last
                .iter()
                .flat_map(|n| {
                    let near = *n;
                    let edges = cx.conduction().edges_at(near);
                    edges.map(move |e| (e, e.far(near)))
                })
                .filter(|(edge, _)| match edge.element {
                    Element::Short | Element::Capacitor(_) => true,
                    Element::Resistor(Some(ohms)) => ohms <= LINE_OHMS_MAX,
                    Element::Inductor => {
                        let value = cx.values().get(edge.part);
                        value.unit == Some(Unit::Henry)
                            && value.value.is_some_and(|henries| henries <= henries_max)
                    }
                    _ => false,
                })
                .map(|(_, far)| far)
                .collect();
        }
    }
    lines
}

/// A resistor in series with an antenna line, or from it to ground
fn in_line(cx: &Ctx, part: PartId, lines: &BTreeMap<NetId, PartId>) -> Option<Place> {
    cx.conduction()
        .edges
        .iter()
        .filter(|e| e.part == part)
        .find_map(|edge| {
            let small =
                matches!(edge.element, Element::Resistor(Some(ohms)) if ohms <= LINE_OHMS_MAX);
            let antenna = lines.get(&edge.a).or(lines.get(&edge.b))?;
            let carries = |n: NetId| lines.contains_key(&n) || cx.power().is_ground(n);
            (small && carries(edge.a) && carries(edge.b)).then(|| Place {
                served: BTreeSet::from([*antenna]),
                role: "resistor in the antenna line",
                assumed: None,
                harm: "raises its impedance at the radio's frequency",
            })
        })
}

/// What the inductance does in a role; `None` for a role where it does nothing
fn harm(cx: &Ctx, fact: &Fact<Assignment>) -> Option<&'static str> {
    match fact.value.role {
        PassiveRole::GateResistor => Some("rings with the gate's capacitance and slows the edges"),
        PassiveRole::Snubber => Some("rings with the capacitor instead of damping the node"),
        PassiveRole::Damping => Some("keeps the damping off the rail at high frequencies"),
        PassiveRole::SeriesTermination | PassiveRole::BusTermination => {
            Some("raises its impedance where the line needs it flat")
        }
        PassiveRole::Shunt => {
            let switched = fact.value.serves.iter().any(|pin| {
                let part = cx.board().pin(*pin).part;
                cx.classes().get(part).is_regulator()
            });
            switched.then_some("adds a spike to the converter's current signal at every edge")
        }
        _ => None,
    }
}

fn finding(cx: &Ctx, part: PartId, wound: &Stated, place: &Place) -> Finding {
    let b = cx.board();
    let Place { served, role, .. } = place;
    let harm = place.harm;
    let of = if served.is_empty() {
        String::new()
    } else {
        format!(" of {}", designators(cx, served.iter().copied()))
    };
    let code = wound
        .mpn
        .as_ref()
        .and_then(|field| cx.view().field(part, field))
        .map(|mpn| format!(" ({mpn})"))
        .unwrap_or_default();
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_parts(served.iter().copied())
        .message(format!(
            "{} is a wirewound resistor{code} and the {role}{of}: its winding is an inductance that {harm}",
            b.part(part).designator
        ))
        .fact("technology", "wirewound", wound.fact.source.clone())
        .input("technology", "wirewound")
        .input("role", role);
    if let Some(source) = &place.assumed {
        f = f.fact("role", role, source.clone());
    }
    f.fix("a metal film or thick film resistor made for pulses, or a non-inductive (Ayrton-Perry) winding")
        .build()
}

inventory::submit!(Registered(&Pas26));

#[cfg(test)]
mod tests {
    #[test]
    fn a_coil_at_fast_edges() {
        // R1 in series with a gate, R2 in a snubber at a switching node. Right: R3 at a gate with a non-inductive
        // winding, R4 at a gate in metal film, R5 a wirewound load on a rail
        let found = crate::testing::fingerprints(&super::Pas26, "pas-26_wirewound");
        assert_eq!(found, ["PAS-26:part R1", "PAS-26:part R2"], "{found:?}");
    }

    #[test]
    fn a_coil_in_an_antenna_line() {
        // R1 in series with the antenna AE1, R2 the 50 Ω load across the line to AE2. Right: R3 in thick film at AE3,
        // R4 of 100 kΩ from the line of AE3 to ground, R5 behind the coil that feeds a supply into the line of AE4
        let found = crate::testing::fingerprints(&super::Pas26, "pas-26_antenna_line");
        assert_eq!(found, ["PAS-26:part R1", "PAS-26:part R2"], "{found:?}");
    }
}
