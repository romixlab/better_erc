//! `ANA-24` Weakest link wastes a precise part of its chain

use super::ana_grades::{
    Added, Graded, Grades, is_precise, quantity_name, share_text, with_figures,
};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::class_figures::Quantity;
use erc_model::PartId;
use std::collections::{BTreeMap, BTreeSet};

pub struct Ana24;

static META: CheckMeta = CheckMeta {
    id: "ANA-24",
    category: "ANA",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    // The pin data of microcontrollers and the figures of resistors are used where they are known: a chain with
    // neither, before a converter of its own, is read all the same
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &["PAS-40", "BOM-19"],
    params: &[
        Param {
            name: "dominance",
            default: 3.0,
            unit: "",
            doc: "how many times what the precision part adds a weaker stage adds",
            choices: &[],
        },
        Param {
            name: "temperature_swing",
            default: 30.0,
            unit: "K",
            doc: "how far the board goes from 25 °C when the project states no ambient temperatures",
            choices: &[],
        },
    ],
};

/// A stage that adds more than a precision part of its chain, on one quantity
struct Weak {
    stage: PartId,
    quantity: Quantity,
    converter: PartId,
    adds: Added,
    precise_adds: Added,
}

impl Check for Ana24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each part marked as a precision grade against the ICs before the converter in its chains. A precision part is
    /// wasted on a quantity when every chain that it serves has a stage that adds `dominance` times as much, more
    /// than the converter itself and more than the converter resolves. One finding for the stages that waste it, with
    /// all the precision parts that they waste.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let grades = Grades::of(cx, &META, "temperature_swing");
        let mut by_stage: BTreeMap<BTreeSet<PartId>, Vec<(PartId, Weak)>> = BTreeMap::new();
        for part in grades.precise(cx) {
            let Some(uses) = grades.all_uses(cx, part) else {
                continue;
            };
            for quantity in Quantity::ALL {
                let weak: Option<Vec<Weak>> = uses
                    .iter()
                    .map(|g| weakest(cx, g, part, quantity))
                    .collect();
                let weak = weak.unwrap_or_default();
                let stages: BTreeSet<PartId> = weak.iter().map(|w| w.stage).collect();
                // The chain where it shows most speaks for the others
                let worst = weak
                    .into_iter()
                    .max_by(|a, b| a.adds.share.total_cmp(&b.adds.share));
                if let Some(worst) = worst {
                    by_stage.entry(stages).or_default().push((part, worst));
                }
            }
        }
        by_stage
            .iter()
            .map(|(stages, wasted)| finding(cx, &grades, stages, wasted))
            .collect()
    }
}

/// The stage of a chain that adds the most to a quantity, when that wastes `precise`
fn weakest(cx: &Ctx, graded: &Graded, precise: PartId, quantity: Quantity) -> Option<Weak> {
    let precise_adds = graded.at_most(precise, quantity)?;
    let converter = graded.at_most(graded.converter, quantity)?.share;
    let floor = converter
        .max(graded.resolved(quantity)?)
        .max(precise_adds.share * cx.param(&META, "dominance"));
    graded
        .stages(quantity)
        .into_iter()
        .filter(|stage| *stage != precise && !is_precise(cx, *stage))
        .filter_map(|stage| Some((stage, graded.at_least(stage, quantity)?)))
        .max_by(|a, b| a.1.share.total_cmp(&b.1.share))
        .filter(|(_, adds)| adds.share > floor)
        .map(|(stage, adds)| Weak {
            stage,
            quantity,
            converter: graded.converter,
            adds,
            precise_adds,
        })
}

fn finding(
    cx: &Ctx,
    grades: &Grades,
    stages: &BTreeSet<PartId>,
    wasted: &[(PartId, Weak)],
) -> Finding {
    let name = |part: PartId| cx.board().part(part).designator.clone();
    let precise: BTreeSet<PartId> = wasted.iter().map(|(part, _)| *part).collect();
    let converters: BTreeSet<PartId> = wasted.iter().map(|(_, w)| w.converter).collect();
    let figures: Vec<String> = Quantity::ALL
        .into_iter()
        .filter_map(|quantity| {
            // Against the precision part that shows the difference least
            let (part, weak) = wasted
                .iter()
                .filter(|(_, w)| w.quantity == quantity)
                .max_by(|a, b| a.1.precise_adds.share.total_cmp(&b.1.precise_adds.share))?;
            Some(format!(
                "{} {} from {} against {} from {}",
                quantity_name(quantity),
                share_text(weak.adds.share),
                name(weak.stage),
                share_text(weak.precise_adds.share),
                name(*part)
            ))
        })
        .collect();
    let plural = precise.len() > 1;
    let mut f = cx
        .finding(&META)
        .parts(stages.iter().copied())
        .related_parts(precise.iter().copied())
        .related_parts(converters.iter().copied())
        .message(format!(
            "{} {} the precision of {} in the readings of {}: {} of full scale",
            designators(cx, stages.iter().copied()),
            if stages.len() > 1 { "waste" } else { "wastes" },
            designators(cx, precise.iter().copied()),
            designators(cx, converters.iter().copied()),
            and_list(&figures)
        ));
    for (_, weak) in wasted {
        f = with_figures(cx, f, &weak.adds.used);
        f = with_figures(cx, f, &weak.precise_adds.used);
    }
    if wasted.iter().any(|(_, w)| w.quantity == Quantity::Drift) {
        f = f
            .fact(
                "farthest from 25 °C",
                format!("{} K", grades.kelvin),
                grades.kelvin_source.clone(),
            )
            .input("kelvin", grades.kelvin);
    }
    // A fixed error goes with a calibration, a drift and a noise do not
    if wasted.iter().all(|(_, w)| w.quantity == Quantity::Error) {
        f = f.severity(Severity::Suggestion);
    }
    f.fact(
        "dominance",
        cx.param(&META, "dominance"),
        cx.param_source(&META, "dominance"),
    )
    .input("dominance", cx.param(&META, "dominance"))
    .fix(format!(
        "a part of a better grade for {}, or a general grade for {} where {} precision is not needed",
        designators(cx, stages.iter().copied()),
        designators(cx, precise.iter().copied()),
        if plural { "their" } else { "its" }
    ))
    .build()
}

inventory::submit!(Registered(&Ana24));

#[cfg(test)]
mod tests {
    use crate::Severity;

    #[test]
    fn a_weak_stage_beside_a_precision_reference() {
        // The buffer U2 has an error of 0.2 % against 0.025 % of the reference U1, and U6 drifts at a gain of 51 more
        // than U4. Right: U7 feeds the converter U10 directly too, and the thermistor TH1 moves with the reference
        // U11.
        let sheet = "ana-24_weakest_stage";
        let found = crate::testing::fingerprints(&super::Ana24, sheet);
        assert_eq!(found, ["ANA-24:part U2", "ANA-24:part U6"], "{found:?}");
        let report =
            crate::testing::report_with(&super::Ana24, sheet, &crate::RunOptions::default());
        // A calibration takes the error of U2 out, not the drift of U6
        for finding in &report.findings {
            let is_error_alone = finding.message.starts_with("U2 ");
            let wanted = if is_error_alone {
                Severity::Suggestion
            } else {
                Severity::Warning
            };
            assert_eq!(finding.severity, wanted, "{}", finding.message);
        }
    }
}
