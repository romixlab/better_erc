//! The needle tables of the position links (NET-13) in the text and Markdown reports: one row per needle, with
//! the pad it lands on, both nets, how far inside the pad's edge it lands and what became of it.

use crate::needles::{NeedleRow, NeedleState, NeedleTable};
use std::fmt::Write;

/// The table's heading: `Needles of links.head: breakout on dut, 12 needles, 1 not ok`
pub(super) fn heading(t: &NeedleTable) -> String {
    let bad = t.rows.iter().filter(|r| r.state != NeedleState::Ok).count();
    let bad = match bad {
        0 => String::new(),
        n => format!(", {n} not ok"),
    };
    format!(
        "Needles of links.{}: {} on {}, {}{bad}",
        t.link,
        t.breakout,
        t.board,
        super::plural(t.rows.len(), "needle")
    )
}

/// `ok`, `edge`, `miss`, `shared`, `no net`
pub(super) fn state(s: NeedleState) -> &'static str {
    match s {
        NeedleState::Ok => "ok",
        NeedleState::Edge => "edge",
        NeedleState::Miss => "miss",
        NeedleState::Shared => "shared",
        NeedleState::NoNet => "no net",
    }
}

/// The cells of a row: needle, its net, pad, its net, margin, state
fn cells(r: &NeedleRow) -> [String; 6] {
    let or_dash = |s: &Option<String>| s.clone().unwrap_or_else(|| "-".to_owned());
    [
        r.needle.clone(),
        or_dash(&r.needle_net),
        or_dash(&r.pad),
        or_dash(&r.pad_net),
        r.margin_mm
            .map_or_else(|| "-".to_owned(), |m| format!("{m:.2}")),
        state(r.state).to_owned(),
    ]
}

const HEADER: [&str; 6] = ["needle", "net", "pad", "net", "in mm", "state"];

/// The table as aligned plain text, indented by two spaces
pub(super) fn text(out: &mut String, t: &NeedleTable) {
    let rows: Vec<[String; 6]> = t.rows.iter().map(cells).collect();
    let mut widths = HEADER.map(str::len);
    for r in &rows {
        for (w, c) in widths.iter_mut().zip(r) {
            *w = (*w).max(c.chars().count());
        }
    }
    let line = |out: &mut String, cells: &[&str]| {
        let mut l = String::from(" ");
        for (c, w) in cells.iter().zip(widths) {
            write!(l, " {c:<w$}").expect("writing to a String");
        }
        writeln!(out, "{}", l.trim_end()).expect("writing to a String");
    };
    line(out, &HEADER);
    for r in &rows {
        line(out, &r.each_ref().map(String::as_str));
    }
}

/// The table in Markdown
pub(super) fn markdown(out: &mut String, t: &NeedleTable, cell: impl Fn(&str) -> String) {
    writeln!(out, "| Needle | Net | Pad | Net | In mm | State |").expect("writing to a String");
    writeln!(out, "|---|---|---|---|--:|---|").expect("writing to a String");
    for r in &t.rows {
        let c = cells(r).map(|c| cell(&c));
        writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            c[0], c[1], c[2], c[3], c[4], c[5]
        )
        .expect("writing to a String");
    }
}
