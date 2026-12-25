//! The section of a selected harness (VIEW-61): the two blocks and each net with its pins at both.

use super::parts;
use crate::draw;
use crate::session::{Focus, Request, Session};
use crate::views::BlocksQuery;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{BlockDiagram, BlockId, Harness, HarnessFlow};
use egui::Ui;
use std::collections::BTreeSet;
use ve_theme::UiExt;

/// Draws the harness that the selected nets are, with the blocks the Blocks page shows; nothing when they are none
pub(super) fn show(ui: &mut Ui, (session, focus): (&Session, &Focus), out: &mut Vec<Request>) {
    let filter = session.filters(&focus.scope).blocks.unwrap_or_default();
    let blocks = session.ask(&focus.scope, &BlocksQuery(filter.options()));
    let diagrams = blocks.value.iter().flat_map(|d| d.iter());
    let found = diagrams
        .into_iter()
        .find_map(|d| Some((d, find(d, &focus.selection)?)));
    if let Some((diagram, harness)) = found {
        section(ui, focus, (diagram, harness), out);
        parts::gap(ui);
    }
}

fn find<'a>(diagram: &'a BlockDiagram, selection: &BTreeSet<ItemRef>) -> Option<&'a Harness> {
    let mut harnesses = diagram.harnesses.iter();
    harnesses.find(|h| {
        let items = h.items();
        items.len() == selection.len() && items.iter().all(|i| selection.contains(i))
    })
}

fn section(
    ui: &mut Ui,
    focus: &Focus,
    (diagram, harness): (&BlockDiagram, &Harness),
    out: &mut Vec<Request>,
) {
    let title = |id: &BlockId| diagram.block(id).map_or("", |b| b.title.as_str());
    let (a, b) = (title(&harness.a), title(&harness.b));
    let ends = match harness.flow {
        HarnessFlow::AToB => format!("{a} to {b}"),
        HarnessFlow::BToA => format!("{b} to {a}"),
        HarnessFlow::Both | HarnessFlow::Unknown => format!("{a} and {b}"),
    };
    parts::title(ui, &harness.name, "harness", harness.kind.name());
    ui.label(ends);
    let help = "Each net with its pins at both blocks";
    parts::long_list("Nets", harness.lines.len(), help).show(ui, |ui| {
        for line in &harness.lines {
            ui.horizontal(|ui| {
                if let Some(signal) = &line.signal {
                    ui.muted_label(signal);
                }
                draw::name(ui, focus, &line.net, &line.members, out);
            });
            for (block, pins) in [(a, &line.a), (b, &line.b)] {
                ui.indent((&line.net.item, block), |ui| {
                    ui.muted_label(block);
                    draw::names(ui, focus, pins.iter().map(|pin| (pin, &[][..])), out);
                });
            }
        }
    });
}
