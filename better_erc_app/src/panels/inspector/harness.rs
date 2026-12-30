//! The section of a selected harness (VIEW-61): the blocks at its ends and each net with its pins and level at every
//! one of them. A star, whose harnesses have the same nets, is one section with all its blocks.

use super::parts;
use crate::draw;
use crate::session::{Focus, Request, Session};
use crate::views::BlocksQuery;
use better_erc::lookup::NetPower;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{
    BlockDiagram, BlockId, Harness, HarnessFlow, HarnessKind, HarnessLine, Named,
};
use egui::Ui;
use std::collections::{BTreeMap, BTreeSet};
use ve_theme::UiExt;

const NO_LEVEL: &str = "No supply is known for these pins, so their signal level is not either";
const NO_VOLTS: &str = "Neither the name of the rail nor the project says its voltage";

/// Harnesses of one kind and name with the same nets, each between two blocks
type Star<'a> = Vec<&'a Harness>;

/// A net at one of the blocks of a star
struct End<'a> {
    block: &'a BlockId,
    /// The net on the board of the block
    net: &'a Named,
    pins: &'a [Named],
    volts: &'a [f64],
}

/// Draws the harnesses that the selected nets are, with the blocks the Blocks page shows; nothing when they are none
pub(super) fn show(ui: &mut Ui, (session, focus): (&Session, &Focus), out: &mut Vec<Request>) {
    let filter = session.filters(&focus.scope).blocks.unwrap_or_default();
    let blocks = session.ask(&focus.scope, &BlocksQuery(filter.options()));
    for diagram in blocks.value.iter().flat_map(|d| d.iter()) {
        for ((kind, name), star) in find(diagram, &focus.selection) {
            ui.push_id((&diagram.project, kind, name), |ui| {
                section(ui, focus, (diagram, &star), out);
            });
            parts::gap(ui);
        }
    }
}

/// The harnesses whose nets are the selection, those of one interface or bus together; else those that are it together,
/// as the line between two folded sheets has several
fn find<'a>(
    diagram: &'a BlockDiagram,
    selection: &BTreeSet<ItemRef>,
) -> BTreeMap<(HarnessKind, &'a str), Star<'a>> {
    let is_in = |items: &[ItemRef]| items.iter().all(|i| selection.contains(i));
    let all = diagram.harnesses.iter().map(|h| (h, h.items()));
    let within: Vec<(&Harness, Vec<ItemRef>)> = all.filter(|(_, items)| is_in(items)).collect();
    let has_one = within
        .iter()
        .any(|(_, items)| items.len() == selection.len());
    let together: BTreeSet<&ItemRef> = within.iter().flat_map(|(_, items)| items).collect();
    if !has_one && together.len() < selection.len() {
        return BTreeMap::new();
    }
    let mut out: BTreeMap<_, Star<'a>> = BTreeMap::new();
    for (harness, items) in &within {
        if !has_one || items.len() == selection.len() {
            let key = (harness.kind, harness.name.as_str());
            out.entry(key).or_default().push(harness);
        }
    }
    out
}

fn section(
    ui: &mut Ui,
    focus: &Focus,
    (diagram, star): (&BlockDiagram, &[&Harness]),
    out: &mut Vec<Request>,
) {
    let Some(first) = star.first() else {
        return;
    };
    parts::title(ui, (&first.name, None), "harness", first.kind.name());
    if let [one] = star {
        ui.label(between(diagram, one));
    } else {
        let help = "The harnesses with these nets, by the blocks at both ends";
        parts::long_list("Between", star.len(), help).show(ui, |ui| {
            for harness in star {
                ui.label(between(diagram, harness));
            }
        });
    }
    let help = "Each net with its pins and signal level at every block";
    parts::long_list("Nets", first.lines.len(), help).show(ui, |ui| {
        for (at, line) in first.lines.iter().enumerate() {
            ui.push_id(at, |ui| net(ui, focus, (diagram, star, line), out));
        }
    });
}

/// The two blocks of a harness, in the order its signals run
fn between(diagram: &BlockDiagram, harness: &Harness) -> String {
    let (a, b) = (title(diagram, &harness.a), title(diagram, &harness.b));
    match harness.flow {
        HarnessFlow::AToB => format!("{a} to {b}"),
        HarnessFlow::BToA => format!("{b} to {a}"),
        HarnessFlow::Both | HarnessFlow::Unknown => format!("{a} and {b}"),
    }
}

fn title<'a>(diagram: &'a BlockDiagram, id: &BlockId) -> &'a str {
    diagram.block(id).map_or("", |b| b.title.as_str())
}

/// A net of the harness and what is on it at each block
fn net(
    ui: &mut Ui,
    focus: &Focus,
    (diagram, star, line): (&BlockDiagram, &[&Harness], &HarnessLine),
    out: &mut Vec<Request>,
) {
    ui.horizontal(|ui| {
        if let Some(signal) = &line.signal {
            ui.muted_label(signal);
        }
        if let NetPower::Rail { volts } = line.carries {
            let volts = volts.map(parts::volts_words);
            draw::text_or_dash(ui, volts.as_deref(), NO_VOLTS);
        }
        // Last on the line: a name is cut to the room that is left
        draw::name(ui, focus, &line.net, &line.members, out);
    });
    for (at, end) in ends(star, line).into_iter().enumerate() {
        ui.indent(at, |ui| {
            ui.horizontal(|ui| {
                if !line.carries.is_power() {
                    draw::text_or_dash(ui, levels(end.volts).as_deref(), NO_LEVEL);
                }
                parts::muted_cut(ui, title(diagram, end.block));
            });
            if end.net.item != line.net.item || line.far.is_some() {
                ui.horizontal(|ui| {
                    let on = &end.net.item;
                    draw::on_board(ui, on, format!("on {}", on.board.name));
                    draw::name(ui, focus, end.net, &line.members, out);
                });
            }
            draw::names(ui, focus, end.pins.iter().map(|pin| (pin, &[][..])), out);
        });
    }
}

/// The blocks a net of a star is at, each once
fn ends<'a>(star: &[&'a Harness], line: &HarnessLine) -> Vec<End<'a>> {
    let mut out: Vec<End<'a>> = Vec::new();
    for harness in star {
        let is_it = |l: &&HarnessLine| l.net.item == line.net.item && l.far == line.far;
        // On another board of the star the net has another name, and the same nets with it
        let same = harness.lines.iter().find(is_it);
        let same = same.or_else(|| harness.lines.iter().find(|l| l.members == line.members));
        if let Some(same) = same {
            let far = same.far.as_ref().unwrap_or(&same.net);
            let both = [
                (&harness.a, &same.net, &same.a, &same.a_volts),
                (&harness.b, far, &same.b, &same.b_volts),
            ];
            for (block, net, pins, volts) in both {
                if out.iter().all(|end| end.block != block) {
                    out.push(End {
                        block,
                        net,
                        pins,
                        volts,
                    });
                }
            }
        }
    }
    out
}

/// The levels of the pins of a block: `3.3 V`, or `1.8 V, 3.3 V` when they are not the same
fn levels(volts: &[f64]) -> Option<String> {
    let mut words: Vec<String> = volts.iter().copied().map(parts::volts_words).collect();
    words.dedup();
    (!words.is_empty()).then(|| words.join(", "))
}
