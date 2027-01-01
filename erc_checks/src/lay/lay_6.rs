//! `LAY-6` Polarized part without a pin-1 mark on the silk

use super::lay_6_marks::{Turnable, fab_box, has_orientation, is_under, mark_name};
use super::lay_9::outline_box;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::package::inside;
use erc_model::geometry::Rect;
use erc_model::layout::{BoardData, Footprint, FootprintId, LayerKind, Layout, Pad, Pt};
use erc_model::{PartId, Provenance};
use std::collections::BTreeSet;

pub struct Lay6;

static META: CheckMeta = CheckMeta {
    id: "LAY-6",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Silk),
        Need::Board(BoardData::PartSilk),
        Need::Board(BoardData::Fab),
    ],
    overlaps: &[],
    params: &[],
};

/// What hides silk
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cover {
    /// The body of another footprint
    Body(FootprintId),
    /// The mask opening of another footprint's pad: the fab clips the silk there
    Pad(FootprintId),
    /// Nothing is printed past the edge of the board
    Edge,
}

impl Cover {
    fn footprint(self) -> Option<FootprintId> {
        match self {
            Cover::Body(id) | Cover::Pad(id) => Some(id),
            Cover::Edge => None,
        }
    }
}

/// What hides silk on one side of the board, each with the footprint it belongs to
struct Covers<'l> {
    bodies: Vec<(FootprintId, &'l Footprint, Rect)>,
    pads: Vec<(FootprintId, &'l Pad)>,
    /// The box around the board's outline: past it there is surely no board
    board: Option<(Pt, Pt)>,
}

impl<'l> Covers<'l> {
    /// The bodies and pads around the part `own`. A body over the middle of the part sits on top of it (a light
    /// pipe, a shield): it is mounted after the part is inspected, and left out.
    fn around(cx: &Ctx, layout: &'l Layout, own: &Footprint, centre: Pt) -> Covers<'l> {
        let others = || {
            layout
                .footprints
                .iter()
                .enumerate()
                .map(|(i, f)| (FootprintId::from_index(i), f))
                .filter(move |(_, f)| !std::ptr::eq(*f, own))
        };
        Covers {
            bodies: others()
                .filter(|(_, f)| {
                    f.side == own.side && !f.pads.is_empty() && f.part.is_none_or(|p| cx.fitted(p))
                })
                .filter_map(|(id, f)| Some((id, f, fab_box(f)?)))
                .filter(|(_, f, body)| !is_under(f, *body, centre))
                .collect(),
            pads: others()
                .flat_map(|(id, f)| f.pads.iter().map(move |p| (id, layout.pad(*p))))
                .filter(|(_, p)| {
                    p.on_side(LayerKind::Copper, own.side) && p.on_side(LayerKind::Mask, own.side)
                })
                .collect(),
            board: outline_box(layout),
        }
    }

    /// What hides the silk at `p`
    fn over(&self, p: Pt) -> Option<Cover> {
        let off =
            |(low, high): (Pt, Pt)| p.x < low.x || p.x > high.x || p.y < low.y || p.y > high.y;
        if self.board.is_some_and(off) {
            return Some(Cover::Edge);
        }
        let body = self
            .bodies
            .iter()
            .find(|(_, f, body)| is_under(f, *body, p))
            .map(|(id, _, _)| Cover::Body(*id));
        body.or_else(|| {
            self.pads
                .iter()
                .find(|(_, pad)| inside(pad, p))
                .map(|(id, _)| Cover::Pad(*id))
        })
    }
}

/// What hides the mark the footprint of a part has; `None` where a mark is seen, where none is needed, and for a
/// footprint without a mark that shows beside its body (`LIB-9`)
fn hidden_by(cx: &Ctx, layout: &Layout, f: &Footprint) -> Option<BTreeSet<Cover>> {
    let turnable = Turnable::of(layout, f)?;
    let marks = turnable.silk_marks(&turnable.silk());
    let beside_body = |p: Pt| !turnable.under_body(p);
    if !marks.shown(beside_body) {
        return None;
    }
    let covers = Covers::around(cx, layout, f, turnable.centre());
    let seen = |p: Pt| beside_body(p) && covers.over(p).is_none();
    if marks.shown(seen) || turnable.silk_marks(&turnable.silk_with_board()).shown(seen) {
        return None;
    }
    Some(
        marks
            .places()
            .filter(|p| beside_body(*p))
            .filter_map(|p| covers.over(p))
            .collect(),
    )
}

fn finding(cx: &Ctx, layout: &Layout, part: PartId, hiding: &BTreeSet<Cover>) -> Finding {
    let by: Vec<String> = hiding
        .iter()
        .map(|cover| match cover {
            Cover::Body(id) => format!("under {}", layout.footprint(*id).reference),
            Cover::Pad(id) => format!("over a pad of {}", layout.footprint(*id).reference),
            Cover::Edge => "past the edge of the board".to_owned(),
        })
        .collect();
    let by = and_list(&by);
    let mark = mark_name(cx.classes().get(part));
    cx.finding(&META)
        .part(part)
        .related_parts(
            hiding
                .iter()
                .filter_map(|cover| layout.footprint(cover.footprint()?).part),
        )
        .message(format!(
            "the {mark} of {} cannot be seen on the assembled board: it is {by}",
            cx.board().part(part).designator
        ))
        .fact(
            "mark",
            &by,
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .input("mark", &by)
        .fix("move the parts apart, or draw the mark where it stays visible")
        .build()
}

impl Check for Lay6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted diode, polarized capacitor, transistor, IC or connector that also fits its pads turned, whose
    /// footprint has a mark that shows beside the body, but every place of it lies under another part, over another
    /// part's pad or past the board's edge, and nothing the board's own silk draws beside the pads stands in for it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        // A panel holds each part several times
        let mut said = BTreeSet::new();
        layout
            .footprints
            .iter()
            .filter_map(|f| Some((f.part?, f)))
            .filter(|(p, _)| {
                b.is_component(*p) && cx.fitted(*p) && has_orientation(cx.classes().get(*p))
            })
            .filter_map(|(p, f)| Some((p, hidden_by(cx, layout, f)?)))
            .filter(|(p, _)| said.insert(*p))
            .map(|(p, hiding)| finding(cx, layout, p, &hiding))
            .collect()
    }
}

inventory::submit!(Registered(&Lay6));

#[cfg(test)]
mod tests {
    // D1: the cathode bar under the body of J1. U1: the pin-1 dot over a pad of R1. Right: D2 (bar in the open), D3
    // (bar under J2, and a bar on the board's own silk), D4 (under the light pipe J3, which sits on top of it), D5
    // (no mark in the footprint: LIB-9), Q1 (three pads: fits one way only), R2 (no orientation).
    #[test]
    fn hidden_marks() {
        let found = crate::testing::fingerprints(&super::Lay6, "lay-6_hidden_marks");
        assert_eq!(found, ["LAY-6:part D1", "LAY-6:part U1"], "{found:?}");
    }

    // D1: the cathode bar 1 mm past the edge of the board. Right: D2, the same diode away from the edge.
    #[test]
    fn a_mark_past_the_edge() {
        let schematic = "lay-6_mark_past_the_edge";
        let opts = crate::RunOptions::default();
        let report = crate::testing::report_with(&super::Lay6, schematic, &opts);
        let messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        let [message] = messages.as_slice() else {
            panic!("{messages:?}");
        };
        assert!(message.contains(" of D1 "), "{message}");
        assert!(message.ends_with("past the edge of the board"), "{message}");
    }
}
