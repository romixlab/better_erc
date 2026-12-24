//! `BOM-14` Mounted part without an MPN

use super::mpns;
use super::written_value::is_not_fitted;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_tag_connect;
use erc_model::{PartClass, PartId, Subject};
use std::collections::BTreeMap;

pub struct Bom14;

static META: CheckMeta = CheckMeta {
    id: "BOM-14",
    category: "BOM",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Variant, Need::PartClasses],
    overlaps: &[],
    params: &[Param {
        name: "most",
        default: 0.5,
        unit: "ratio",
        doc: "when more than this share of the parts to buy has no MPN, that is one finding for the board",
        choices: &[],
    }],
};

/// Parts nobody buys by MPN: test points, fiducials, mounting holes, net ties, the pads of a Tag-Connect cable; and
/// those that say `DNP` in the value, whose missing flag is `DRAW-23`'s
pub(super) fn never_bought(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    class.is_mechanical()
        || matches!(class, PartClass::TestPoint | PartClass::NetTie)
        || cx.view().value_text(part).is_some_and(is_not_fitted)
        || cx
            .view()
            .field(part, "Footprint")
            .is_some_and(is_tag_connect)
}

impl Check for Bom14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted parts in the BOM without an MPN, one finding per value of a class; when more than `most` of the parts
    /// have none, one finding for the board
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let view = cx.view();
        let classes = cx.classes();
        let bought: Vec<PartId> = view
            .fitted_components()
            .filter(|p| view.in_bom(*p) && !never_bought(cx, *p))
            .collect();
        let mut missing: BTreeMap<(String, &str), Vec<PartId>> = BTreeMap::new();
        for &p in bought.iter().filter(|p| mpns(view, **p).is_empty()) {
            let class = classes.get(p);
            // The value of a connector is its label (`+3V3 in`), not what to buy
            let value = if matches!(class, PartClass::Connector { .. }) {
                ""
            } else {
                view.value_text(p).unwrap_or("").trim()
            };
            missing
                .entry((class.describe(), value))
                .or_default()
                .push(p);
        }
        let count: usize = missing.values().map(Vec::len).sum();
        if count > 1 && count as f64 > cx.param(&META, "most") * bought.len() as f64 {
            let kinds: Vec<String> = missing
                .iter()
                .map(|((class, value), parts)| {
                    let kind = format!("{class} {value}");
                    format!(
                        "{}: {}",
                        kind.trim_end(),
                        designators(cx, parts.iter().copied())
                    )
                })
                .collect();
            let who = if count == bought.len() {
                format!("no part has an MPN: {count} parts in the BOM")
            } else {
                format!(
                    "{count} of {} parts in the BOM have no MPN and",
                    bought.len()
                )
            };
            return vec![
                cx.finding(&META)
                    .subject(Subject::Board(cx.board_id))
                    .related_parts(missing.values().flatten().copied())
                    .message(format!(
                        "{who} leave the choice to the assembler ({})",
                        kinds.join("; ")
                    ))
                    .fact("most", cx.param(&META, "most"), cx.param_source(&META, "most"))
                    .fix("add an MPN field (`MPN`, `Mpn1`) to the parts, with alternates for passives")
                    .build(),
            ];
        }
        missing
            .into_iter()
            .map(|((class, value), parts)| {
                let refs = designators(cx, parts.iter().copied());
                let are = if parts.len() > 1 { "are" } else { "is" };
                cx.finding(&META)
                    .parts(parts)
                    .message(format!(
                        "{refs} ({}) {are} fitted without an MPN",
                        format!("{class} {value}").trim_end()
                    ))
                    .fix("fill in the MPN, with alternates for passives")
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Bom14));

#[cfg(test)]
mod tests {
    #[test]
    fn fitted_without_mpn() {
        // R2 has an MPN, R3 is DNP, TP1 is a test point, R4 an empty Mpn1 and an MPN in Mpn2
        assert_eq!(
            crate::testing::fingerprints(&super::Bom14, "bom-14_mpn"),
            ["BOM-14:part C1", "BOM-14:part R1"]
        );
    }

    /// R1 and R2 are one value; C1 says `DNP`, J1 is the footprint of a probe cable
    #[test]
    fn one_finding_per_value() {
        assert_eq!(
            crate::testing::fingerprints(&super::Bom14, "bom-14_groups"),
            ["BOM-14:part R1|part R2", "BOM-14:part R3"]
        );
    }

    /// Three of four parts have none: one finding, which names each of them
    #[test]
    fn most_parts_are_one_finding() {
        let report = crate::testing::report_with(
            &super::Bom14,
            "bom-14_most",
            &crate::RunOptions::default(),
        );
        let [finding] = report.findings.as_slice() else {
            panic!("one finding, not {}", report.findings.len());
        };
        assert_eq!(finding.fingerprint, "BOM-14:board bom-14_most");
        assert_eq!(
            finding.message,
            "3 of 4 parts in the BOM have no MPN and leave the choice to the assembler (capacitor 100n: C1; \
             resistor 10k: R1 and R2)"
        );
    }
}
