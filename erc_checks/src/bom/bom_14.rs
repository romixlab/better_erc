//! `BOM-14` Mounted part without an MPN

use super::order_codes;
use super::written_value::is_not_fitted;
use crate::board_facts::{Damage, Fact, FactRules, Follows};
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
        doc: "when more than this share of the passives to buy has no MPN, those are one finding for the board",
        choices: &[],
    }],
};

const FACTS: FactRules = FactRules {
    damage: Damage::Never("a missing part number stops an order, and no board"),
    follows: &[Follows::toned(
        Fact::Study,
        "the parts of a few boards are picked by hand",
    )],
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

/// Resistors, capacitors, inductors, ferrite beads and thermistors: another part of the same value may do, and a board
/// whose passives have no MPN on purpose is common. Any other part without an MPN is a finding of its own.
fn passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_thermistor()
        || matches!(class, PartClass::Inductor | PartClass::FerriteBead)
}

/// The one finding for a board whose passives have mostly no MPN: `missing` of `bought`, by class and value
fn most_passives(
    cx: &Ctx,
    missing: &BTreeMap<(String, &str), Vec<PartId>>,
    bought: usize,
) -> Finding {
    let count: usize = missing.values().map(Vec::len).sum();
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
    let who = if count == bought {
        format!("no passive has an MPN: {count} parts in the BOM")
    } else {
        format!("{count} of {bought} passives in the BOM have no MPN and")
    };
    cx.finding(&META)
        .subject(Subject::Board(cx.board_id))
        .related_parts(missing.values().flatten().copied())
        .message(format!(
            "{who} leave the choice to the assembler ({})",
            kinds.join("; ")
        ))
        .fact(
            "most",
            cx.param(&META, "most"),
            cx.param_source(&META, "most"),
        )
        .fix("add an MPN field (`MPN`, `Mpn1`) to the parts, with alternates")
        .build()
}

impl Check for Bom14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// Fitted parts in the BOM without an MPN (a placeholder such as `TBD` is none), one finding per value of a class;
    /// when more than `most` of the
    /// passives have none, those are one finding for the board
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let view = cx.view();
        let classes = cx.classes();
        let bought: Vec<PartId> = view
            .fitted_components()
            .filter(|p| view.in_bom(*p) && !never_bought(cx, *p))
            .collect();
        let mut missing: BTreeMap<(String, &str), Vec<PartId>> = BTreeMap::new();
        let mut passives: BTreeMap<(String, &str), Vec<PartId>> = BTreeMap::new();
        for &p in bought.iter().filter(|p| order_codes(view, **p).is_empty()) {
            let class = classes.get(p);
            // The value of a connector is its label (`+3V3 in`), not what to buy
            let value = if matches!(class, PartClass::Connector { .. }) {
                ""
            } else {
                view.value_text(p).unwrap_or("").trim()
            };
            let kinds = if passive(class) {
                &mut passives
            } else {
                &mut missing
            };
            kinds.entry((class.describe(), value)).or_default().push(p);
        }
        let without: usize = passives.values().map(Vec::len).sum();
        let of = bought.iter().filter(|p| passive(classes.get(**p))).count();
        let mut out = Vec::new();
        if without > 1 && without as f64 > cx.param(&META, "most") * of as f64 {
            out.push(most_passives(cx, &passives, of));
        } else {
            missing.append(&mut passives);
        }
        out.extend(missing.into_iter().map(|((class, value), parts)| {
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
        }));
        out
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

    /// An MPN field that says `TBD` is no MPN: with it in the MPN of R4, most passives have none
    #[test]
    fn a_placeholder_is_no_mpn() {
        let sheet = include_str!("../../../test_schematics/sources/bom-14_groups.kicad_sch");
        let sheet = sheet.replace("RC0402FR-0733KL", "TBD");
        let found = crate::testing::fingerprints_of(&super::Bom14, &sheet);
        assert_eq!(found, ["BOM-14:board sheet"], "{found:?}");
    }

    /// Three of four passives have none: one finding, which names each of them. The IC U1 is a finding of its own.
    #[test]
    fn most_passives_are_one_finding() {
        let report = crate::testing::report_with(
            &super::Bom14,
            "bom-14_most",
            &crate::RunOptions::default(),
        );
        let mut found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint.as_str())
            .collect();
        found.sort_unstable();
        assert_eq!(found, ["BOM-14:board bom-14_most", "BOM-14:part U1"]);
        let board = report
            .findings
            .iter()
            .find(|f| f.fingerprint == "BOM-14:board bom-14_most")
            .expect("found above");
        assert_eq!(
            board.message,
            "3 of 4 passives in the BOM have no MPN and leave the choice to the assembler (capacitor 100n: C1; \
             resistor 10k: R1 and R2)"
        );
    }
}
