//! The facts that the design contradicts: the file was not changed with the board, or a fact is a mistake.

use crate::bat::lithium::packs;
use crate::bom::bom_3;
use crate::ctx::Ctx;
use crate::project_file::stated_facts::PowerSource;
use crate::text::designators;
use erc_model::PartId;
use std::collections::BTreeSet;

/// What the board contradicts of its own facts, one message each
pub(crate) fn contradictions(cx: &Ctx) -> Vec<String> {
    let intent = &cx.config().intent;
    let says = |key: &str| intent.fact_text(key).unwrap_or_default();
    let mut out = Vec::new();
    let odd = bom_3::mounted_otherwise(cx);
    if !odd.is_empty() {
        out.push(format!(
            "{}, but {} {} mounted another way",
            says("mounting"),
            designators(cx, odd.iter().copied()),
            is_or_are(odd.len())
        ));
    }
    let is_linked = {
        let mut links = cx.linked().design.links.iter();
        links.any(|l| l.a.0 == cx.board_id || l.b.0 == cx.board_id)
    };
    if intent.host_board == Some(true) && !is_linked && cx.host_connectors().is_empty() {
        out.push(format!(
            "{}, but no connector can be the one to a host board",
            says("host_board")
        ));
    }
    let Some(power) = &intent.power else {
        return out;
    };
    if intent.host_board == Some(false) && power.contains(&PowerSource::Host) {
        out.push(format!("{}, but {}", says("host_board"), says("power")));
    }
    if !power.contains(&PowerSource::Battery) {
        let batteries: BTreeSet<PartId> = packs(cx).iter().flat_map(|p| p.parts()).collect();
        if !batteries.is_empty() {
            out.push(format!(
                "{} has no battery, but {} {} one",
                says("power"),
                designators(cx, batteries.iter().copied()),
                is_or_are(batteries.len())
            ));
        }
    }
    out
}

fn is_or_are(count: usize) -> &'static str {
    match count {
        1 => "is",
        _ => "are",
    }
}
