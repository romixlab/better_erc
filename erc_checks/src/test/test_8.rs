//! `TEST-8` Fixture needle lands on no pad

use super::needle::{finding, links, needle_name, pad_of, with_state};
use crate::meta::*;
use crate::needles::NeedleState;
use crate::{Ctx, Finding};
use erc_model::layout::BoardData;

pub struct Test8;

static META: CheckMeta = CheckMeta {
    id: "TEST-8",
    category: "TEST",
    severity: Severity::Error,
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

impl Check for Test8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each needle of a position link whose breakout is this board, placed on the board under test by the link's
    /// position, rotation and side: one that lands on no pad facing it is a finding, with the nearest pad within
    /// the tolerance when there is one
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let u = cx.units();
        let mut out = Vec::new();
        for m in links(cx) {
            let board = &cx.design.board(m.board).name;
            for n in with_state(cx, &m, NeedleState::Miss) {
                let near = n.pad.map_or(String::new(), |p| {
                    format!("; {} is {} away", pad_of(cx, &m, p), u.len(-n.margin_nm))
                });
                out.push(finding(
                    cx,
                    &META,
                    &m,
                    &[n],
                    &[],
                    format!(
                        "needle {} lands at {} of {board}, on no pad facing it{near}",
                        needle_name(cx, n),
                        u.xy(n.at.x, n.at.y)
                    ),
                    "move the needle or the pad; check at, rotation and side of the position link",
                ));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Test8));

#[cfg(test)]
mod tests {
    #[test]
    fn needle_misses() {
        let found = crate::testing::fingerprints(&super::Test8, "test-8_pogo_needles");
        assert_eq!(found, ["TEST-8:pin TP6.1"], "{found:?}");
    }
}
