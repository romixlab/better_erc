//! `PAS-42` Converter behind an undamped input filter

use super::pas_35::{damped, grounded};
use super::paspower_circuit::{joined, switches};
use crate::losses::{Stated, about, assumed, output_current};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::power_tree::Converter;
use erc_analysis::value::format_si;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

pub struct Pas42;

static META: CheckMeta = CheckMeta {
    id: "PAS-42",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::PassiveTech,
    ],
    overlaps: &["PAS-35", "PAS-16", "PIN-6"],
    params: &[
        Param {
            name: "resistance",
            default: 0.1,
            unit: "Ω",
            doc: "the DC resistance taken for an inductor or bead that states none",
            choices: &[],
        },
        Param {
            name: "esr",
            default: 0.005,
            unit: "Ω",
            doc: "the series resistance of the ceramic capacitors together",
            choices: &[],
        },
    ],
};

/// The frequency that a bead's impedance is given at
const IMPEDANCE_AT: f64 = 100e6;

/// An inductor or bead in front of switching converters, with nothing but ceramic capacitors behind it
struct Filter<'a> {
    part: PartId,
    /// The side of the supply
    source: NetId,
    /// The nets on the converters' side
    input: BTreeSet<NetId>,
    converters: Vec<&'a Converter>,
    caps: BTreeSet<PartId>,
    farads: f64,
    henries: f64,
    /// Where the inductance or the impedance is stated
    inductance_from: Provenance,
    /// The DC resistance, where a source states it
    dcr: Option<(f64, Provenance)>,
}

impl<'a> Filter<'a> {
    /// `None` when something damps the filter, when power comes to the converters another way too, or a capacitor is
    /// not known to be ceramic or has no value
    fn of(cx: &'a Ctx, edge: &Edge, source: NetId) -> Option<Filter<'a>> {
        let input = joined(cx, edge.far(source), 0.0, false);
        if input.contains(&source) || !is_only_way_in(cx, edge, &input) {
            return None;
        }
        let mut seen = BTreeSet::new();
        let converters: Vec<&Converter> = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| switches(c) && c.power_input.is_some_and(|net| input.contains(&net)))
            .filter(|c| seen.insert((c.part, c.output)))
            .collect();
        if converters.is_empty() {
            return None;
        }
        let caps = grounded(cx, &input);
        let mut farads = 0.0;
        for cap in &caps {
            if cx.passive_tech().get(*cap)?.technology() != Some(Technology::Mlcc) {
                return None;
            }
            farads += cx.values().get(*cap).value?;
        }
        if farads <= 0.0 || damped(cx, edge, &input, farads) {
            return None;
        }
        let (henries, inductance_from) = inductance(cx, edge.part)?;
        let dcr = cx.passive_tech().get(edge.part).and_then(|passive| {
            let stated = passive.best(PassiveParam::Dcr)?;
            let ohms = stated.value().number().filter(|ohms| *ohms > 0.0)?;
            Some((ohms, stated.fact.source.clone()))
        });
        Some(Filter {
            part: edge.part,
            source,
            input,
            converters,
            caps,
            farads,
            henries,
            inductance_from,
            dcr,
        })
    }

    /// The series resistance that damps the filter: the part's own and that of the capacitors
    fn ohms(&self, cx: &Ctx) -> f64 {
        let dcr = self
            .dcr
            .as_ref()
            .map_or_else(|| cx.param(&META, "resistance"), |(ohms, _)| *ohms);
        dcr + cx.param(&META, "esr")
    }

    /// The impedance at its resonance that the converters see: L/(C·R)
    fn peak(&self, cx: &Ctx) -> f64 {
        self.henries / (self.farads * self.ohms(cx))
    }
}

/// The inductance of an inductor or bead, henries
fn inductance(cx: &Ctx, part: PartId) -> Option<(f64, Provenance)> {
    let value = cx.values().get(part);
    if let (Some(henries), Some(Unit::Henry)) = (value.value, value.unit) {
        let rule = "the inductor's value".to_owned();
        return (henries > 0.0).then_some((henries, Provenance::Derived { rule }));
    }
    let passive = cx.passive_tech().get(part)?;
    if let Some(stated) = passive.best(PassiveParam::Inductance) {
        let henries = stated.value().number().filter(|h| *h > 0.0)?;
        return Some((henries, stated.fact.source.clone()));
    }
    let ohms = passive.best(PassiveParam::Impedance)?.value().number()?;
    let rule = "the impedance at 100 MHz is all inductive".to_owned();
    (ohms > 0.0).then(|| (ohms / (TAU * IMPEDANCE_AT), Provenance::Assumed { rule }))
}

/// Whether the filter's part alone brings power to the nets behind it: no supply is on them, and nothing but
/// capacitors and the large resistors of dividers and pull-ups leads to another net
fn is_only_way_in(cx: &Ctx, filter: &Edge, input: &BTreeSet<NetId>) -> bool {
    /// The least resistance that brings no supply current, ohms
    const BLEED_MIN: f64 = 100.0;
    input.iter().all(|net| {
        cx.feeds().sources_on(*net).is_empty()
            && cx.power_tree().made_by(*net).is_none()
            && !cx.power().switching_nodes.contains(net)
            && cx.conduction().edges_at(*net).all(|e| {
                let far = e.far(*net);
                e.part == filter.part
                    || input.contains(&far)
                    || cx.power().is_ground(far)
                    // Its output stage and body diodes
                    || cx.power().switching_nodes.contains(&far)
                    || match e.element {
                        Element::Capacitor(_) | Element::Isolated | Element::Coupled => true,
                        // Small ones in series with a capacitor are damping, which is asked for apart
                        Element::Resistor(Some(ohms)) => {
                            ohms >= BLEED_MIN || !grounded(cx, &BTreeSet::from([far])).is_empty()
                        }
                        Element::Inner => true,
                        _ => false,
                    }
            })
    })
}

/// What the converters of a filter draw at the lowest supply voltage
struct Drawn {
    /// The stated output currents, each with the voltage of its rail
    outputs: Vec<(Stated, f64)>,
    /// The lowest input voltage, and the net and the source that state it
    volts: f64,
    volts_at: NetId,
    volts_from: Provenance,
}

impl Drawn {
    /// `None` without a voltage at the input, or without a stated current for any of the outputs. An output without a
    /// current makes the sum smaller than it is.
    fn of(cx: &Ctx, filter: &Filter) -> Option<Drawn> {
        let tree = cx.power_tree();
        let (volts_at, stated) = filter
            .input
            .iter()
            .chain([&filter.source])
            .find_map(|net| Some((*net, tree.voltage(*net)?)))?;
        let outputs: Vec<(Stated, f64)> = filter
            .converters
            .iter()
            .filter_map(|c| {
                let output = c.output?;
                let volts = tree.volts(output)?.abs();
                Some((output_current(cx, c.part, output)?, volts))
            })
            .collect();
        let volts = stated.value.0.min;
        (volts > 0.0 && !outputs.is_empty()).then(|| Drawn {
            outputs,
            volts,
            volts_at,
            volts_from: stated.source.clone(),
        })
    }

    fn watts(&self) -> f64 {
        self.outputs
            .iter()
            .map(|(i, volts)| i.amperes * volts)
            .sum()
    }

    /// The size of the converters' negative input resistance, V²/P
    fn resistance(&self) -> f64 {
        self.volts * self.volts / self.watts()
    }
}

fn finding(cx: &Ctx, filter: &Filter, drawn: &Drawn) -> Finding {
    let b = cx.board();
    let name = &b.part(filter.part).designator;
    let ohm = |v: f64| about(v, Unit::Ohm);
    let caps = designators(cx, filter.caps.iter().copied());
    let who = designators(
        cx,
        filter
            .converters
            .iter()
            .map(|c| c.part)
            .collect::<BTreeSet<_>>(),
    );
    let nets: Vec<&str> = filter
        .input
        .iter()
        .map(|n| b.net(*n).name.as_str())
        .collect();
    let (peak, negative) = (filter.peak(cx), drawn.resistance());
    let mut f = cx
        .finding(&META)
        .part(filter.part)
        .nets(filter.input.iter().copied())
        .related_parts(filter.converters.iter().map(|c| c.part))
        .related_parts(filter.caps.iter().copied())
        .related_nets([filter.source])
        .message(format!(
            "nothing damps the input filter of {who} ({name} with the ceramic {caps} on {}): at its resonance it has {}, more than the {} of negative resistance that a converter drawing {} at {} is, so the input can oscillate",
            and_list(&nets),
            ohm(peak),
            ohm(negative),
            about(drawn.watts(), Unit::Watt),
            format_si(drawn.volts, Unit::Volt),
        ))
        .fact(
            format!("{name} inductance"),
            about(filter.henries, Unit::Henry),
            filter.inductance_from.clone(),
        )
        .fact(
            "capacitance",
            format_si(filter.farads, Unit::Farad),
            Provenance::Derived {
                rule: format!("{caps} together"),
            },
        );
    f = match &filter.dcr {
        Some((ohms, source)) => f.fact(format!("{name} resistance"), ohm(*ohms), source.clone()),
        None => f
            .fact(
                format!("{name} resistance"),
                ohm(cx.param(&META, "resistance")),
                assumed(cx, &META, "resistance"),
            )
            .candidate(),
    };
    f = f
        .fact(
            "series resistance of the capacitors",
            ohm(cx.param(&META, "esr")),
            cx.param_source(&META, "esr"),
        )
        .fact(
            format!("{} lowest voltage", b.net(drawn.volts_at).name),
            format_si(drawn.volts, Unit::Volt),
            drawn.volts_from.clone(),
        )
        .input("inductance", filter.henries)
        .input("capacitance", filter.farads)
        .input("resistance", filter.ohms(cx))
        .input("watts", drawn.watts());
    for (current, _) in &drawn.outputs {
        f = current.state(cx, f);
    }
    f.fix(format!(
        "an electrolytic or polymer capacitor of several times {} beside the ceramic ones, with a series resistance between {} and {}; or a resistor of that size in series with a ceramic capacitor as large",
        format_si(filter.farads, Unit::Farad),
        ohm(filter.henries / (filter.farads * negative)),
        ohm(negative),
    ))
    .build()
}

/// Says what is missing where a filter has no damping and its load is not known
fn note(cx: &Ctx, filter: &Filter) {
    let b = cx.board();
    let who: BTreeSet<PartId> = filter.converters.iter().map(|c| c.part).collect();
    cx.note(format!(
        "PAS-42: {} and its ceramic capacitors in front of {} have no damping, and it is not known whether that is enough to oscillate: the project file needs the output's `current` (nets.NAME.current) and the voltages of the input and the output",
        b.part(filter.part).designator,
        designators(cx, who),
    ));
}

impl Check for Pas42 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each inductor and bead that alone feeds switching converters: its peak impedance with the ceramic capacitors
    /// behind it against the converters' negative input resistance
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let conduction = cx.conduction();
        let mut edges: BTreeMap<PartId, Vec<&Edge>> = BTreeMap::new();
        for edge in &conduction.edges {
            if matches!(edge.element, Element::Inductor | Element::Ferrite) {
                edges.entry(edge.part).or_default().push(edge);
            }
        }
        let mut out = Vec::new();
        for edges in edges.values() {
            // A choke with two windings filters otherwise
            let [edge] = edges[..] else {
                continue;
            };
            for source in [edge.a, edge.b] {
                if cx.power().is_ground(source) || cx.power().switching_nodes.contains(&source) {
                    continue;
                }
                let Some(filter) = Filter::of(cx, edge, source) else {
                    continue;
                };
                match Drawn::of(cx, &filter) {
                    Some(drawn) if filter.peak(cx) > drawn.resistance() => {
                        out.push(finding(cx, &filter, &drawn));
                    }
                    Some(_) => {}
                    None => note(cx, &filter),
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Pas42));

#[cfg(test)]
mod tests {
    use super::Pas42;
    use crate::testing::{fingerprints, report_with, with_project};

    const SCH: &str = "pas-42_input_filters";

    #[test]
    fn undamped_input_filters() {
        // L1 states its resistance, L3 does not. Right: L5 (an electrolytic), L7 (1 Ω in series with 22 µF), L9 (a
        // resistor across it), L11 (a light load), FB1 (too little inductance), L15 (its load is not stated), L17 (a
        // second supply behind it)
        let found = fingerprints(&Pas42, SCH);
        assert_eq!(
            found,
            ["PAS-42:net /IN_1|part L1", "PAS-42:net /IN_2|part L3"],
            "{found:?}"
        );
    }

    #[test]
    fn without_a_resistance_it_is_a_candidate() {
        let report = report_with(&Pas42, SCH, &with_project(SCH));
        for f in report.findings.iter().chain(&report.candidates) {
            assert_eq!(
                f.confidence == crate::Confidence::Candidate,
                f.fingerprint.ends_with("L3"),
                "{}",
                f.message
            );
        }
    }
}
