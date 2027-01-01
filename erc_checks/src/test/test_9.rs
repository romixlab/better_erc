//! `TEST-9` Fixture needle too close to its pad's edge or another pad

use super::needle::{finding, links, needle_name, pad_of, with_state};
use crate::meta::*;
use crate::needles::NeedleState;
use crate::{Ctx, Finding};
use erc_model::layout::BoardData;

pub struct Test9;

static META: CheckMeta = CheckMeta {
    id: "TEST-9",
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

impl Check for Test9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A needle on its pad closer to the pad's edge than the link's tolerance, or within the tolerance of a
    /// second pad, is a finding: a needle off by the tolerance misses its pad or touches the other one
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let u = cx.units();
        let mut out = Vec::new();
        for m in links(cx) {
            for n in with_state(cx, &m, NeedleState::Edge) {
                let Some(pad) = n.contact() else { continue };
                let what = match n.near {
                    Some(other) => format!(
                        "within {} of {} too",
                        u.len(m.tolerance_nm),
                        pad_of(cx, &m, other)
                    ),
                    None => format!(
                        "{} inside its edge, less than the tolerance of {}",
                        u.len(n.margin_nm),
                        u.num(m.tolerance_nm)
                    ),
                };
                out.push(finding(
                    cx,
                    &META,
                    &m,
                    &[n],
                    &[pad],
                    format!(
                        "needle {} lands on {}, {what}",
                        needle_name(cx, n),
                        pad_of(cx, &m, pad)
                    ),
                    "centre the needle on its pad, or make the pad larger",
                ));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Test9));

#[cfg(test)]
mod tests {
    #[test]
    fn needle_near_the_edge() {
        let found = crate::testing::fingerprints(&super::Test9, "test-8_pogo_needles");
        assert_eq!(found, ["TEST-9:item dut TP2.1|pin TP2.1"], "{found:?}");
    }
}
