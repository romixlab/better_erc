//! What the needle checks (`TEST-8` to `TEST-11`) share: the position links whose breakout is the context's board,
//! and a finding on one needle

use crate::meta::CheckMeta;
use crate::needles::{Matched, Needle, NeedleState, on_breakout, pad_name, state};
use crate::{Ctx, Finding};
use erc_model::Subject;
use erc_model::layout::{Layout, PadId};

/// The position links whose breakout is this board, matched
pub(super) fn links(cx: &Ctx) -> Vec<Matched> {
    on_breakout(cx.design, cx.config(), cx.board_id)
}

/// The needles of `m` in state `want`
pub(super) fn with_state<'m>(cx: &Ctx, m: &'m Matched, want: NeedleState) -> Vec<&'m Needle> {
    let board = board_layout(cx, m);
    m.needles
        .iter()
        .filter(|n| state(m, board, n) == want)
        .collect()
}

/// The layout of the board the needles press on
pub(super) fn board_layout<'c>(cx: &'c Ctx, m: &Matched) -> &'c Layout {
    cx.design
        .board(m.board)
        .layout
        .as_ref()
        .expect("a matched link's board has a layout")
}

/// The breakout's layout
fn breakout_layout<'c>(cx: &'c Ctx) -> &'c Layout {
    cx.board()
        .layout
        .as_ref()
        .expect("a matched link's breakout has a layout")
}

/// `TP3.1`, a needle by its pad on the breakout
pub(super) fn needle_name(cx: &Ctx, n: &Needle) -> String {
    pad_name(breakout_layout(cx), n.needle)
}

/// `dut J1.1`, a pad of the board the needles press on
pub(super) fn pad_of(cx: &Ctx, m: &Matched, pad: erc_model::layout::PadId) -> String {
    format!(
        "{} {}",
        cx.design.board(m.board).name,
        pad_name(board_layout(cx, m), pad)
    )
}

/// A finding of `meta` on `needles` (each by its schematic pin, by its pad when it has none) and on `pads` of the
/// board under test (by name: they are on another board), the link as a fact
pub(super) fn finding(
    cx: &Ctx,
    meta: &'static CheckMeta,
    m: &Matched,
    needles: &[&Needle],
    pads: &[PadId],
    message: String,
    fix: &str,
) -> Finding {
    let b = cx.board();
    let lo = breakout_layout(cx);
    let mut f = cx.finding(meta);
    for n in needles {
        let number = &lo.pad(n.needle).number;
        let pin = n.part.and_then(|p| b.pins_by_number(p, number).next());
        f = match pin {
            Some(pin) => f.pin(pin),
            None => f.subject(Subject::Pad(cx.board_id, n.needle)),
        };
    }
    for p in pads {
        f = f.item(Subject::Board(m.board), pad_of(cx, m, *p));
    }
    f.message(message)
        .fact(
            "position link",
            format!("links.{}", m.name),
            erc_model::Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("links.{}", m.name),
            },
        )
        .fix(fix)
        .build()
}
