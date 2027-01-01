//! `RATE-32` Surge stages without an impedance between them

use super::rate_11_supply::{database, part_number};
use crate::component::SAME_REL;
use crate::conn::protect::Stated;
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::part_nets;
use erc_analysis::surge::{SurgeKind, surge_part};
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::{Fact, NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rate32;

static META: CheckMeta = CheckMeta {
    id: "RATE-32",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &["PIN-9", "RATE-14"],
    params: &[],
};

/// The widest tolerance of the sparkover voltage of a gas discharge tube, for one whose value gives only the nominal
/// voltage (Bourns 2038 series, REV. Q, characteristics p. 1: ±25 %)
const SPARKOVER_TOLERANCE: f64 = 0.25;

/// The tolerance of a varistor's voltage at 1 mA (Bourns MOV-14DxxxK series, REV. 07/25, p. 1: ±10 %). A value that
/// gives the rated voltage instead is lower still.
const VARISTOR_TOLERANCE: f64 = 0.1;

/// A gas discharge tube, spark gap or varistor
struct Stage {
    part: PartId,
    kind: Fact<SurgeKind>,
}

/// A TVS that conducts between the same two lines as a stage
struct Tvs {
    part: PartId,
    /// The resistance between the two parts, over both lines
    ohms: f64,
    /// The resistors that make it up
    resistors: BTreeSet<PartId>,
}

/// A net reached over links and resistors
#[derive(Clone, Default)]
struct Reached {
    ohms: f64,
    resistors: BTreeSet<PartId>,
}

/// The nets joined to `net` by links and resistors alone, each with the least resistance on the way. A winding, a
/// ferrite or a fuse ends the way: each is an impedance between the stages. So do a ground, the other surge parts, and a
/// rail unless `net` is one.
fn reached(cx: &Ctx, net: NetId, stages: &BTreeSet<PartId>) -> BTreeMap<NetId, Reached> {
    let power = cx.power();
    let mut nets = BTreeMap::from([(net, Reached::default())]);
    if power.is_ground(net) {
        return nets;
    }
    let from_rail = power.is_power_net(net);
    let mut open = vec![net];
    while let Some(at) = open.pop() {
        let here = nets[&at].clone();
        for edge in cx.conduction().edges_at(at) {
            let ohms = match edge.element {
                Element::Resistor(Some(ohms)) if !stages.contains(&edge.part) => ohms,
                Element::Short => 0.0,
                _ => continue,
            };
            let far = edge.far(at);
            let total = here.ohms + ohms;
            let ends = power.is_ground(far) || (!from_rail && power.is_power_net(far));
            if ends || nets.get(&far).is_some_and(|r| r.ohms <= total) {
                continue;
            }
            let mut resistors = here.resistors.clone();
            if ohms > 0.0 {
                resistors.insert(edge.part);
            }
            let next = Reached {
                ohms: total,
                resistors,
            };
            nets.insert(far, next);
            open.push(far);
        }
    }
    nets
}

/// Whether a part is a TVS, drawn as one
fn is_tvs(cx: &Ctx, part: PartId) -> bool {
    matches!(
        cx.classes().get(part),
        PartClass::Diode {
            kind: Some(DiodeKind::Tvs { .. })
        }
    )
}

/// The TVS diodes between the same two lines as a stage, each with the least resistance between them
fn tvs_beside(cx: &Ctx, stage: &Stage, stages: &BTreeSet<PartId>) -> Vec<Tvs> {
    let nets: Vec<NetId> = part_nets(cx.board(), stage.part).into_iter().collect();
    let two = nets.len() == 2;
    let mut found: BTreeMap<PartId, Tvs> = BTreeMap::new();
    for (i, x) in nets.iter().enumerate() {
        for y in &nets[i + 1..] {
            // The voltage of a gas tube for two lines is stated from each line to its ground
            if !two && !cx.power().is_ground(*x) && !cx.power().is_ground(*y) {
                continue;
            }
            let (near, far) = (reached(cx, *x, stages), reached(cx, *y, stages));
            for edge in &cx.conduction().edges {
                if !matches!(edge.element, Element::Clamp | Element::Zener)
                    || !is_tvs(cx, edge.part)
                {
                    continue;
                }
                let ends = [(edge.a, edge.b), (edge.b, edge.a)];
                for (a, b) in ends {
                    let (Some(a), Some(b)) = (near.get(&a), far.get(&b)) else {
                        continue;
                    };
                    let ohms = a.ohms + b.ohms;
                    if found.get(&edge.part).is_some_and(|t| t.ohms <= ohms) {
                        continue;
                    }
                    let tvs = Tvs {
                        part: edge.part,
                        ohms,
                        resistors: a.resistors.union(&b.resistors).copied().collect(),
                    };
                    found.insert(edge.part, tvs);
                }
            }
        }
    }
    found.into_values().collect()
}

/// A figure of a part's entry in the part database, by the field that `pick` takes
fn figure(
    cx: &Ctx,
    part: PartId,
    key: &str,
    pick: impl Fn(&erc_model::part_data::Figure) -> Option<f64>,
) -> Option<Stated> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get(key)?;
    Some(Stated {
        volts: pick(figure)?,
        doc: figure.doc.clone(),
        source: database(entry),
    })
}

/// The lowest voltage at which a stage takes any of a surge: a gas tube's lowest sparkover voltage, a varistor's lowest
/// voltage at 1 mA, from the part database, else from a value in volts. `None` for a spark gap, whose voltage nobody
/// states.
fn takes_from(cx: &Ctx, stage: &Stage) -> Option<Stated> {
    let (key, tolerance, what) = match stage.kind.value {
        SurgeKind::GasTube => ("sparkover", SPARKOVER_TOLERANCE, "sparkover voltage"),
        SurgeKind::Varistor => ("varistor_voltage", VARISTOR_TOLERANCE, "voltage at 1 mA"),
        SurgeKind::SparkGap => return None,
    };
    figure(cx, stage.part, key, |f| f.min).or_else(|| {
        let value = cx.values().get(stage.part);
        let volts = value
            .value
            .filter(|v| *v > 0.0 && value.unit == Some(Unit::Volt))?;
        let percent = tolerance * 100.0;
        let rule = format!(
            "the value {}, less {percent:.0} % for the {what}",
            value.text
        );
        Some(Stated {
            volts: volts * (1.0 - tolerance),
            doc: rule.clone(),
            source: Provenance::Derived { rule },
        })
    })
}

/// What a stage and the TVS beside it do at the TVS's rated pulse current
struct Shared {
    takes_from: Stated,
    clamp: Stated,
    /// The rated pulse current of the TVS, in amperes, where a resistor makes it matter
    current: Option<Stated>,
    /// The voltage across the stage
    volts: f64,
}

impl Shared {
    /// `None` when a figure that decides is missing
    fn of(cx: &Ctx, stage: &Stage, tvs: &Tvs) -> Option<Shared> {
        let takes_from = takes_from(cx, stage)?;
        let clamp = figure(cx, tvs.part, "clamp_voltage", |f| f.max)?;
        let current = (tvs.ohms > 0.0)
            .then(|| figure(cx, tvs.part, "clamp_current", |f| f.max))
            .flatten();
        let drop = match &current {
            Some(current) => current.volts * tvs.ohms,
            None if tvs.ohms > 0.0 => return None,
            None => 0.0,
        };
        Some(Shared {
            volts: clamp.volts + drop,
            takes_from,
            clamp,
            current,
        })
    }

    /// Whether the TVS carries more than its rated current before the stage takes anything
    fn leaves_all_to_the_tvs(&self) -> bool {
        self.volts < self.takes_from.volts * (1.0 - SAME_REL)
    }
}

fn finding(cx: &Ctx, stage: &Stage, tvs: &Tvs, shared: &Shared) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let name = |part: PartId| format!("{} ({})", b.part(part).designator, part_number(cx, part));
    let nets = part_nets(b, stage.part);
    let names: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
    let kind = stage.kind.value;
    let does = match kind {
        SurgeKind::Varistor => "conducts",
        SurgeKind::GasTube | SurgeKind::SparkGap => "fires",
    };
    let between = if tvs.resistors.is_empty() {
        format!(
            "with nothing between them: the TVS clamps at {}",
            volts(shared.clamp.volts)
        )
    } else {
        format!(
            "with only {} ({}) between them: at the rated pulse current of the TVS the {} sees {}",
            designators(cx, tvs.resistors.iter().copied()),
            format_si(tvs.ohms, Unit::Ohm),
            kind.name(),
            volts(shared.volts),
        )
    };
    let mut f = cx
        .finding(&META)
        .part(stage.part)
        .part(tvs.part)
        .related_nets(nets.iter().copied())
        .related_parts(tvs.resistors.iter().copied())
        .message(format!(
            "the {} {} and the TVS {} protect {} {between}, and the {} {does} from {} at the earliest, so the TVS takes the whole surge",
            kind.name(),
            name(stage.part),
            name(tvs.part),
            and_list(&names),
            kind.name(),
            volts(shared.takes_from.volts),
        ))
        .fact(
            format!("{} is a", b.part(stage.part).designator),
            kind.name(),
            stage.kind.source.clone(),
        )
        .fact(
            format!("lowest voltage at which {} {does}", b.part(stage.part).designator),
            shared.takes_from.shown(),
            shared.takes_from.source.clone(),
        )
        .fact(
            format!("{} clamping voltage", b.part(tvs.part).designator),
            shared.clamp.shown(),
            shared.clamp.source.clone(),
        )
        .input("takes_from", shared.takes_from.volts)
        .input("clamp_voltage", shared.clamp.volts)
        .input("ohms", tvs.ohms);
    if let Some(current) = &shared.current {
        let shown = format!(
            "{} ({})",
            format_si(current.volts, Unit::Ampere),
            current.doc
        );
        // A shorter pulse than the rated one may be larger and fire the stage in time
        f = f
            .fact("rated pulse current", shown, current.source.clone())
            .input("clamp_current", current.volts)
            .candidate();
    }
    f.fix(format!(
        "a resistor, an inductor or a resettable fuse in the line between the {} and the TVS, so that the voltage across it lifts the {} to where it {does}",
        kind.name(),
        kind.name(),
    ))
    .build()
}

/// Says what is missing where a stage and a TVS are side by side and their voltages are not known
fn note(cx: &Ctx, stage: &Stage, tvs: &Tvs) {
    // Nobody states the voltage of a gap in the copper, and behind a resistor nothing is known to be wrong
    if stage.kind.value == SurgeKind::SparkGap || tvs.ohms > 0.0 {
        return;
    }
    let b = cx.board();
    cx.note(format!(
        "RATE-32: {} and {} have nothing between them, and it is not known which of the two takes a surge: the part database needs the sparkover or varistor voltage of the first and the clamping voltage of the second",
        b.part(stage.part).designator,
        b.part(tvs.part).designator,
    ));
}

impl Check for Rate32 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each gas tube and varistor with a TVS between the same two lines, when nothing but links and resistors is between
    /// them and the TVS is past its rated pulse current before the other part takes anything
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let view = cx.view();
        let stages: Vec<Stage> = view
            .fitted_components()
            .filter_map(|part| {
                let kind = surge_part(view, cx.classes().get(part), part)?;
                Some(Stage { part, kind })
            })
            .collect();
        let parts: BTreeSet<PartId> = stages.iter().map(|s| s.part).collect();
        let mut out = Vec::new();
        for stage in &stages {
            for tvs in tvs_beside(cx, stage, &parts) {
                match Shared::of(cx, stage, &tvs) {
                    Some(shared) if shared.leaves_all_to_the_tvs() => {
                        out.push(finding(cx, stage, &tvs, &shared));
                    }
                    Some(_) => {}
                    None => note(cx, stage, &tvs),
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Rate32));

#[cfg(test)]
mod tests {
    use super::Rate32;
    use crate::testing::{fingerprints, report_with};

    const SCH: &str = "rate-32_surge_stages";

    #[test]
    fn stages_side_by_side() {
        // GD1 and D1 straight on /IN1; RV1 and D2 on +24V; GD2 (two lines) with D3 and D4; GD3 and D5 with 0.47 ohm
        // between them. Quiet: GD4 behind 10 ohm, GD5 behind L1, GD6 behind F1, RV2 that conducts before D9 is at its
        // rating, GD7 to EARTH, GD8 whose voltage nobody states
        let found = fingerprints(&Rate32, SCH);
        assert_eq!(
            found,
            [
                "RATE-32:part D1|part GD1",
                "RATE-32:part D2|part RV1",
                "RATE-32:part D3|part GD2",
                "RATE-32:part D4|part GD2",
                "RATE-32:part D5|part GD3",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_resistor_that_is_too_small_is_a_candidate() {
        let report = report_with(&Rate32, SCH, &Default::default());
        for f in &report.findings {
            let small = f.fingerprint.contains("GD3");
            assert_eq!(
                f.confidence == crate::Confidence::Candidate,
                small,
                "{}",
                f.message
            );
        }
    }
}
