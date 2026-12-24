//! `BOM-5` TODO or "calculate later" value left

use super::open_value::{self, Use};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};

pub struct Bom5;

static META: CheckMeta = CheckMeta {
    id: "BOM-5",
    category: "BOM",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Values],
    overlaps: &[],
    params: &[],
};

impl Check for Bom5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One finding per placeholder text and what is done with the parts: fitted or not, with an order code or not
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        open_value::groups(cx)
            .into_iter()
            .map(|g| {
                let refs = designators(cx, g.parts.iter().copied());
                let (has, unused) = match (g.parts.len() > 1, g.used) {
                    (true, Use::Never) => ("have", ", and are fitted in no variant"),
                    (false, Use::Never) => ("has", ", and is fitted in no variant"),
                    (true, _) => ("have", ""),
                    (false, _) => ("has", ""),
                };
                let mut f = cx
                    .finding(&META)
                    .parts(g.parts)
                    .severity(g.used.severity())
                    .message(format!(
                        "{refs} {has} the placeholder value `{}`{unused}",
                        g.text
                    ))
                    .fix("decide the value; if it stays open, mark the part DNP and say so on the sheet");
                for (label, source) in g.sources {
                    f = f.fact(label, &g.text, source);
                }
                f.build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Bom5));

#[cfg(test)]
mod tests {
    #[test]
    fn placeholders_fitted_or_not() {
        assert_eq!(
            crate::testing::fingerprints(&super::Bom5, "bom-10_values"),
            ["BOM-5:part R10", "BOM-5:part R3", "BOM-5:part R9"]
        );
    }

    /// The part's value, not a field by its name: a value an importer read from `Comment` (Altium's convention) is
    /// checked, and the finding says where it came from
    #[test]
    fn value_from_another_field() {
        use erc_model::{DirFiles, ImportOptions};
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        let mut imported = erc_kicad::project::read(
            &DirFiles(dir),
            "bom-10_values.kicad_sch",
            &ImportOptions::default(),
        )
        .unwrap();
        let b = &mut imported.design.boards[0];
        for p in &mut b.parts {
            for f in &mut p.fields {
                if f.name == "Value" {
                    f.name = "Comment".into();
                }
            }
        }
        let report = crate::run_with(
            &[&super::Bom5],
            &imported.design,
            &crate::RunOptions::default(),
        )
        .unwrap();
        let r3 = report
            .findings
            .iter()
            .find(|f| f.fingerprint == "BOM-5:part R3")
            .expect("still found");
        assert_eq!(r3.facts[0].name, "Value (from Comment)");
    }

    /// One finding per text and use: R1 and R2 have an order code, R3 has none, R4 and R5 are fitted in no variant.
    #[test]
    fn grouped_by_what_is_done_with_the_part() {
        use crate::meta::Severity;
        assert_eq!(
            super::super::judged(&super::Bom5, "bom-6_open_values"),
            [
                ("BOM-5:part R1|part R2".to_owned(), Severity::Warning),
                ("BOM-5:part R3|part R7".to_owned(), Severity::Error),
                ("BOM-5:part R4|part R5".to_owned(), Severity::Suggestion),
            ]
        );
    }
}
