//! `BOM-6` "Calculate later" part mounted

use super::open_value::{self, Use};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};

pub struct Bom6;

static META: CheckMeta = CheckMeta {
    id: "BOM-6",
    category: "BOM",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Values],
    overlaps: &["BOM-5"],
    params: &[],
};

impl Check for Bom6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The groups of `BOM-5` whose parts are fitted
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        open_value::groups(cx)
            .into_iter()
            .filter(|g| g.used.fitted())
            .map(|g| {
                let refs = designators(cx, g.parts.iter().copied());
                let are = if g.parts.len() > 1 { "are" } else { "is" };
                let bought = if g.used == Use::Ordered {
                    "; the order code gets it built, the sheet still says that the value is open"
                } else {
                    ""
                };
                let mut f = cx
                    .finding(&META)
                    .parts(g.parts)
                    .severity(g.used.severity())
                    .message(format!(
                        "{refs} {are} mounted with the placeholder value `{}`{bought}",
                        g.text
                    ))
                    .fix("decide the value, or make the part DNP");
                for (label, source) in g.sources {
                    f = f.fact(label, &g.text, source);
                }
                f.build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Bom6));

#[cfg(test)]
mod tests {
    #[test]
    fn fitted_placeholders_only() {
        // R9 has `?` too, and is DNP
        assert_eq!(
            crate::testing::fingerprints(&super::Bom6, "bom-10_values"),
            ["BOM-6:part R10", "BOM-6:part R3"]
        );
    }

    /// Without an order code nothing says what to fit; with one the board gets built
    #[test]
    fn an_order_code_makes_it_a_warning() {
        use crate::meta::Severity;
        assert_eq!(
            super::super::judged(&super::Bom6, "bom-6_open_values"),
            [
                ("BOM-6:part R1|part R2".to_owned(), Severity::Warning),
                ("BOM-6:part R3|part R7".to_owned(), Severity::Error),
            ]
        );
    }

    /// `BOM-5` folds into it: both group in the same way
    #[test]
    fn takes_over_the_same_groups() {
        let report = crate::run_with(
            &[&super::super::bom_5::Bom5, &super::Bom6],
            &crate::testing::design("bom-6_open_values"),
            &crate::RunOptions::default(),
        )
        .unwrap();
        let mut found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint.as_str())
            .collect();
        found.sort_unstable();
        assert_eq!(
            found,
            [
                "BOM-5:part R4|part R5",
                "BOM-6:part R1|part R2",
                "BOM-6:part R3|part R7"
            ]
        );
    }
}
