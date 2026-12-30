//! `BOM-18` Part of the reference design left out without a reason

use crate::meta::*;
use crate::required::{Case, Found, find, optional_cases};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_model::PartId;
use erc_model::part_data::RequiredKind;
use std::collections::BTreeSet;

pub struct Bom18;

static META: CheckMeta = CheckMeta {
    id: "BOM-18",
    category: "BOM",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// How many places a message names before it counts the rest
const NAMED_MAX: usize = 6;

/// The parts of the kind that are drawn at the pins of the case and not fitted
fn drawn_only(cx: &Ctx, case: &Case) -> BTreeSet<PartId> {
    let b = cx.board();
    let is_kind = |part: PartId| {
        let class = cx.classes().get(part);
        match case.required.kind {
            RequiredKind::Capacitor => class.is_capacitor(),
            RequiredKind::Resistor => class.is_resistor(),
            RequiredKind::Inductor | RequiredKind::Tie => false,
        }
    };
    case.nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|pin| b.pin(pin).part)
        .filter(|part| !cx.fitted(*part) && is_kind(*part))
        .collect()
}

impl Check for Bom18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each resistor or capacitor that the part data gives for a pin as one the circuit works without
    /// ([`Required::optional`](erc_model::part_data::Required::optional)), where the board has none, all in one
    /// candidate for the board. A pin that is not wired is of a function that the board does not use.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let cases = optional_cases(cx);
        let left_out: Vec<(&Case, BTreeSet<PartId>)> = cases
            .iter()
            .filter(|case| {
                matches!(
                    case.required.kind,
                    RequiredKind::Capacitor | RequiredKind::Resistor
                )
            })
            .filter_map(|case| {
                let drawn = drawn_only(cx, case);
                let is_left_out = match find(cx, case) {
                    Found::Missing { open, .. } => !open || !drawn.is_empty(),
                    _ => false,
                };
                is_left_out.then_some((case, drawn))
            })
            .collect();
        if left_out.is_empty() {
            return Vec::new();
        }
        let said: Vec<String> = left_out
            .iter()
            .take(NAMED_MAX)
            .map(|(case, drawn)| {
                let there = if drawn.is_empty() {
                    "none on the board".to_owned()
                } else {
                    format!("{} not fitted", designators(cx, drawn.iter().copied()))
                };
                format!("{} at {} ({there})", case.asked(), case.pin_text(cx))
            })
            .collect();
        let more = match left_out.len().saturating_sub(NAMED_MAX) {
            0 => String::new(),
            n => format!("; and {n} more"),
        };
        let mut finding = cx
            .finding(&META)
            .message(format!(
                "the datasheets show parts that the board leaves out: {}{more}",
                said.join("; ")
            ))
            .fix("fit each part, or write next to the pin why it is left out")
            .candidate();
        for (case, drawn) in left_out {
            finding = case.on(finding).related_parts(drawn);
        }
        vec![finding.build()]
    }
}

inventory::submit!(Registered(&Bom18));

#[cfg(test)]
mod tests {
    // The LDO's datasheet gives a capacitor at SET. U1 has none and U3's C3 is not fitted; U2 has C2.
    #[test]
    fn parts_the_datasheet_shows() {
        let found = crate::testing::fingerprints(&super::Bom18, "bom-18_left_out");
        assert_eq!(found, ["BOM-18:pin U1.3|pin U3.3"], "{found:?}");
    }
}
