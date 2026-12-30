//! `ANA-25` Over-specified part a chain cannot use

use super::ana_grades::{Added, Graded, Grades, quantity_name, share_text, with_figures};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::class_figures::Quantity;
use erc_model::PartId;
use std::collections::BTreeSet;

pub struct Ana25;

static META: CheckMeta = CheckMeta {
    id: "ANA-25",
    category: "ANA",
    severity: Severity::Suggestion,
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
    overlaps: &["PAS-41", "BOM-19"],
    params: &[
        Param {
            name: "negligible",
            default: 10.0,
            unit: "%",
            doc: "the share of what the rest of the chain adds below which a part's own is negligible",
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

/// What a part adds to one quantity of a chain that cannot use it, and what the rest of the chain adds
struct Unused {
    quantity: Quantity,
    adds: Added,
    others: Added,
}

impl Check for Ana25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each part before a converter that is marked as a precision grade, in all of its chains: a finding when its
    /// error, its drift and its noise are all known and all negligible in every one of them
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let grades = Grades::of(cx, &META, "temperature_swing");
        let mut out = Vec::new();
        for part in grades.precise(cx) {
            let Some(uses) = grades.all_uses(cx, part) else {
                continue;
            };
            let unused: Option<Vec<Vec<Unused>>> =
                uses.iter().map(|g| unused(cx, g, part)).collect();
            // The chain that comes nearest to using the part speaks for the others
            let nearest = unused
                .unwrap_or_default()
                .into_iter()
                .max_by(|a, b| most_used(a).total_cmp(&most_used(b)));
            if let Some(nearest) = nearest {
                let converters = uses.iter().map(|g| g.converter).collect();
                out.push(finding(cx, &grades, part, &converters, &nearest));
            }
        }
        out
    }
}

/// The largest share that a part has of what the others add
fn most_used(unused: &[Unused]) -> f64 {
    unused
        .iter()
        .map(|u| u.adds.share / u.others.share)
        .fold(0.0, f64::max)
}

/// Every quantity of a chain with what `part` adds; `None` when one is not known or not negligible
fn unused(cx: &Ctx, graded: &Graded, part: PartId) -> Option<Vec<Unused>> {
    if part == graded.converter || graded.behind_unknown_gain(part) {
        return None;
    }
    let negligible = cx.param(&META, "negligible") / 100.0;
    Quantity::ALL
        .into_iter()
        .map(|quantity| {
            let adds = graded.at_most(part, quantity)?;
            let others = graded.others(part, quantity)?;
            // What the converter tells apart: for the error its own, which hides a smaller one
            let mut floor = graded.resolved(quantity)?;
            if quantity == Quantity::Error {
                floor = floor.max(graded.at_least(graded.converter, quantity)?.share);
            }
            (adds.share <= negligible * others.share && adds.share < floor).then_some(Unused {
                quantity,
                adds,
                others,
            })
        })
        .collect()
}

fn finding(
    cx: &Ctx,
    grades: &Grades,
    part: PartId,
    converters: &BTreeSet<PartId>,
    unused: &[Unused],
) -> Finding {
    let figures: Vec<String> = unused
        .iter()
        .map(|u| {
            format!(
                "{} {} against {}",
                quantity_name(u.quantity),
                share_text(u.adds.share),
                share_text(u.others.share)
            )
        })
        .collect();
    let name = designators(cx, [part]);
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_parts(converters.iter().copied())
        .message(format!(
            "{name} is a precision part that the readings of {} cannot use: {} of full scale from the rest of the chain",
            designators(cx, converters.iter().copied()),
            and_list(&figures)
        ));
    for u in unused {
        f = with_figures(cx, f, &u.adds.used);
        f = with_figures(cx, f, &u.others.used);
    }
    if let Some(mark) = cx
        .part_data()
        .get(part)
        .and_then(|entry| entry.data.precision.as_ref())
    {
        f = f.fact(
            "grade",
            "precision",
            super::ana_amp_levels::datasheet(&mark.doc),
        );
    }
    let negligible = cx.param(&META, "negligible");
    f.fact(
        "farthest from 25 °C",
        format!("{} K", grades.kelvin),
        grades.kelvin_source.clone(),
    )
    .fact(
        "negligible",
        format!("{negligible} %"),
        cx.param_source(&META, "negligible"),
    )
    .input("kelvin", grades.kelvin)
    .input("negligible", negligible)
    .fix(format!(
        "a general grade for {name}, or a better part where the rest of the chain adds the most"
    ))
    .build()
}

inventory::submit!(Registered(&Ana25));

#[cfg(test)]
mod tests {
    #[test]
    fn a_precision_reference_that_no_reading_uses() {
        // U1 feeds a 12-bit converter that reads a 1 % divider. Not judged: U3, which leaves the board. Right: U5 at a
        // 16-bit converter, and U7, whose error is an eighth of what the converter adds.
        let found = crate::testing::fingerprints(&super::Ana25, "ana-25_unused_precision");
        assert_eq!(found, ["ANA-25:part U1"], "{found:?}");
    }
}
