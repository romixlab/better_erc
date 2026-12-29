//! The words of the picture: titles, rows and tooltips.

use crate::lines::Line;
use crate::sheets::SheetBlocks;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{Block, BlockDiagram, BlockId, Harness, HarnessKind, SupplyTag};
use std::collections::BTreeSet;
use ve_diagram::Row;

/// How many rails a block lists before the row says how many there are; all are in its tooltip
const RAILS_MAX: usize = 3;

/// The title with how many of the same the block stands for
pub(crate) fn title(block: &Block) -> String {
    match block.alike.len() {
        0 | 1 => block.title.clone(),
        count => format!("{count} x {}", block.title),
    }
}

/// `1 block`, `12 blocks`
pub(crate) fn blocks(count: usize) -> String {
    match count {
        1 => "1 block".to_owned(),
        count => format!("{count} blocks"),
    }
}

/// The rails at some blocks, each once: those made there, and those taken from elsewhere
pub(crate) fn tags<'a>(blocks: &[&'a Block]) -> [(&'static str, Vec<&'a SupplyTag>); 2] {
    let all = || blocks.iter().flat_map(|b| &b.supplies);
    let mut met: BTreeSet<&ItemRef> = BTreeSet::new();
    // The rails made go first, so one that is made and taken here is not taken from elsewhere
    let makes = all().filter(|t| t.is_source);
    let makes = makes.filter(|t| met.insert(&t.net.item)).collect();
    let takes = all().filter(|t| !t.is_source);
    let takes = takes.filter(|t| met.insert(&t.net.item)).collect();
    [("Makes", makes), ("Takes", takes)]
}

pub(crate) fn rails(tags: &[&SupplyTag]) -> String {
    if tags.len() > RAILS_MAX {
        return format!("{} supplies", tags.len());
    }
    let names: Vec<&str> = tags.iter().map(|t| bare(&t.net.name)).collect();
    names.join(", ")
}

pub(crate) fn block_tooltip(block: &Block) -> String {
    let mut lines = vec![title(block)];
    lines.extend(block.text.clone());
    if block.alike.len() > 1 {
        let names: Vec<&str> = block.alike.iter().map(|m| &*m.name).collect();
        lines.push(names.join(", "));
    }
    lines.push(match block.parts.len() {
        1 => "1 part".to_owned(),
        count => format!("{count} parts"),
    });
    lines.extend(rail_lines(&[block]));
    lines.join("\n")
}

/// Every block of a sheet by its title: a folded one shows no other trace of them
pub(crate) fn sheet_tooltip(sheet: &SheetBlocks<'_>) -> String {
    let mut lines = vec![blocks(sheet.count())];
    lines.extend(sheet.blocks.iter().map(|b| title(b)));
    lines.extend(rail_lines(&sheet.blocks));
    lines.join("\n")
}

fn rail_lines(blocks: &[&Block]) -> Vec<String> {
    let tags = tags(blocks)
        .into_iter()
        .filter(|(_, tags)| !tags.is_empty());
    let line = |(label, tags): (&str, Vec<&SupplyTag>)| {
        let names: Vec<&str> = tags.iter().map(|t| bare(&t.net.name)).collect();
        format!("{label} {}", names.join(", "))
    };
    tags.map(line).collect()
}

fn bare(net: &str) -> &str {
    better_erc::analysis::names::base(net)
}

/// The name of a line and how many signals it carries
pub(crate) fn line_row(line: &Line<'_>, tooltip: &str) -> Row {
    let says_count = matches!(line.kind, HarnessKind::Signals | HarnessKind::Supply);
    let value = if says_count {
        String::new()
    } else {
        line.count().to_string()
    };
    Row::new(line.name(), value).tooltip(tooltip)
}

/// The nets of a line; of a joined one, first the harnesses in it with the blocks they join
pub(crate) fn line_tooltip(line: &Line<'_>, diagram: &BlockDiagram) -> String {
    let mut lines = vec![format!("{}: {}", line.kind.name(), line.name())];
    if let [harness] = line.harnesses[..] {
        lines.extend(nets(harness));
        return lines.join("\n");
    }
    let of = |id: &BlockId| diagram.block(id).map(title).unwrap_or_default();
    let joined = line.harnesses.iter();
    lines.extend(joined.map(|h| format!("{} – {}: {}", of(&h.a), of(&h.b), h.name)));
    lines.join("\n")
}

fn nets(harness: &Harness) -> impl Iterator<Item = String> {
    harness.lines.iter().map(|line| {
        let net = bare(&line.net.name);
        let text = match &line.signal {
            Some(signal) if signal != net => format!("{signal}: {net}"),
            _ => net.to_owned(),
        };
        match harness.kind {
            HarnessKind::Contacts => format!("{text} ({})", line.touching()),
            _ => text,
        }
    })
}
