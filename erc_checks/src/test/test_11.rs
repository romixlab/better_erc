//! `TEST-11` Fixture needle on a pad or hole without a net

use super::needle::{finding, links, needle_name, pad_of, with_state};
use crate::meta::*;
use crate::needles::NeedleState;
use crate::{Ctx, Finding};
use erc_model::layout::BoardData;

pub struct Test11;

static META: CheckMeta = CheckMeta {
    id: "TEST-11",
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

impl Check for Test11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A needle on a pad that is on no net of the board's schematic (a mounting hole, a pad the schematic does
    /// not connect) is a finding: it tests nothing
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for m in links(cx) {
            for n in with_state(cx, &m, NeedleState::NoNet) {
                let Some(pad) = n.contact() else { continue };
                out.push(finding(
                    cx,
                    &META,
                    &m,
                    &[n],
                    &[pad],
                    format!(
                        "needle {} lands on {}, which is on no net",
                        needle_name(cx, n),
                        pad_of(cx, &m, pad)
                    ),
                    "move the needle to a pad with a net, or connect the pad in the schematic",
                ));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Test11));

#[cfg(test)]
mod tests {
    #[test]
    fn needle_on_a_hole() {
        let found = crate::testing::fingerprints(&super::Test11, "test-8_pogo_needles");
        assert_eq!(found, ["TEST-11:item dut H1|pin TP5.1"], "{found:?}");
    }
}
