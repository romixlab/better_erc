//! `TEST-10` Two fixture needles on one pad

use super::needle::{finding, links, needle_name, pad_of, with_state};
use crate::meta::*;
use crate::needles::{Needle, NeedleState};
use crate::{Ctx, Finding};
use erc_model::layout::BoardData;
use std::collections::BTreeMap;

pub struct Test10;

static META: CheckMeta = CheckMeta {
    id: "TEST-10",
    category: "TEST",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Project("links"),
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Test10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The needles that land on one pad together are one finding per pad
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for m in links(cx) {
            let mut by_pad: BTreeMap<_, Vec<&Needle>> = BTreeMap::new();
            for n in with_state(cx, &m, NeedleState::Shared) {
                if let Some(p) = n.contact() {
                    by_pad.entry(p).or_default().push(n);
                }
            }
            for (pad, needles) in by_pad {
                let names: Vec<String> = needles.iter().map(|n| needle_name(cx, n)).collect();
                out.push(finding(
                    cx,
                    &META,
                    &m,
                    &needles,
                    &[pad],
                    format!(
                        "needles {} land on one pad, {}",
                        crate::text::and_list(&names),
                        pad_of(cx, &m, pad)
                    ),
                    "give each needle a pad of its own; two needles on one pad are right only for a 4-wire (Kelvin) contact",
                ));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Test10));

#[cfg(test)]
mod tests {
    #[test]
    fn needles_share_a_pad() {
        let found = crate::testing::fingerprints(&super::Test10, "test-8_pogo_needles");
        assert_eq!(
            found,
            ["TEST-10:item dut J1.1|pin TP3.1|pin TP4.1"],
            "{found:?}"
        );
    }
}
