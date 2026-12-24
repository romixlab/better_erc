//! `BOM-9` Part without a value

use super::order_codes;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::value_text;
use erc_model::{PartClass, PartId};
use std::collections::BTreeMap;

pub struct Bom9;

static META: CheckMeta = CheckMeta {
    id: "BOM-9",
    category: "BOM",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

impl Check for Bom9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Parts with an empty or `~` value. A part the schematic excludes from the BOM (a documentation link, a
    /// logo) is not a part to buy and needs none. Parts with an order code can be bought: one finding per order codes.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let view = cx.view();
        let classes = cx.classes();
        let mut out = Vec::new();
        let mut ordered: BTreeMap<(Severity, Vec<&str>), Vec<PartId>> = BTreeMap::new();
        let empty = cx
            .components()
            .filter(|p| view.flag(*p, "in_bom") != Some(false))
            .filter(|p| value_text(view, *p).is_none_or(|t| t.fact.value.trim().is_empty()));
        for p in empty {
            let codes = order_codes(view, p);
            if codes.is_empty() {
                out.push(
                    cx.finding(&META)
                        .part(p)
                        .message(format!("{} has no value", cx.board().part(p).designator))
                        .fix("fill in the value (and the MPN)")
                        .build(),
                );
                continue;
            }
            let class = classes.get(p);
            // Other checks work with the value of these
            let severity =
                if class.is_resistor() || class.is_capacitor() || class == PartClass::Inductor {
                    Severity::Warning
                } else {
                    Severity::Suggestion
                };
            ordered.entry((severity, codes)).or_default().push(p);
        }
        out.extend(ordered.into_iter().map(|((severity, codes), parts)| {
            let refs = designators(cx, parts.iter().copied());
            let have = if parts.len() > 1 { "have" } else { "has" };
            cx.finding(&META)
                .parts(parts)
                .severity(severity)
                .message(format!(
                    "{refs} {have} no value: only the order code {} says what is fitted",
                    codes.join(", ")
                ))
                .fix("fill in the value; for a part without one, its type (the order code)")
                .build()
        }));
        out
    }
}

inventory::submit!(Registered(&Bom9));

#[cfg(test)]
mod tests {
    #[test]
    fn empty_value() {
        assert_eq!(
            crate::testing::fingerprints(&super::Bom9, "bom-10_values"),
            ["BOM-9:part R2"]
        );
    }

    /// A documentation link excluded from the BOM needs no value; a part in the BOM with `~` still does.
    #[test]
    fn excluded_from_bom_needs_no_value() {
        assert_eq!(
            crate::testing::fingerprints(&super::Bom9, "bom-9_graphic_symbols"),
            ["BOM-9:part R1"]
        );
    }

    /// Q1 and Q2 with one order code can be bought; R1 too, but no check knows its resistance; Q3 has neither, and
    /// Q5 only `TBD`. The value of Q4 is its order code.
    #[test]
    fn an_order_code_can_be_bought() {
        use crate::meta::Severity;
        assert_eq!(
            super::super::judged(&super::Bom9, "bom-9_order_codes"),
            [
                ("BOM-9:part Q1|part Q2".to_owned(), Severity::Suggestion),
                ("BOM-9:part Q3".to_owned(), Severity::Error),
                ("BOM-9:part Q5".to_owned(), Severity::Error),
                ("BOM-9:part R1".to_owned(), Severity::Warning),
            ]
        );
    }
}
