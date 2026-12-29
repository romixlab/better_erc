//! The block diagram as a terminal shows it: the blocks by kind, each with its line, its rails and what it is
//! connected to.

use super::BlocksReport;
use crate::lookup::text::{BOLD, Cell, DIM, WARN, paint, plain, table};
use crate::workspace::query::{
    Block, BlockId, BlockKind, Harness, HarnessFlow, HarnessKind, LeftoverReason,
};
use crate::workspace::{ItemRef, Nth};
use erc_analysis::names::base;
use erc_model::natural_cmp;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The columns the title of a block is padded to at most; a longer one moves its own line only
const TITLE_WIDTH_MAX: usize = 36;

/// The blocks that a block is connected to: the name of each and those of the harnesses to it
type Ends<'r> = BTreeMap<&'r BlockId, (String, Vec<&'r str>)>;

impl BlocksReport {
    /// The report as text, coloured when `colour`; `with_supplies` names the blocks that share a supply too, whose
    /// rails are with each block anyway
    pub fn render(&self, colour: bool, with_supplies: bool) -> String {
        let diagram = &self.diagram;
        let mut out = String::new();
        if diagram.blocks.is_empty() {
            let _ = writeln!(out, "No blocks: the design has no sheet, IC or connector");
        }
        let ends = self.ends(with_supplies);
        for board in &diagram.boards {
            let is_here = |b: &&Block| b.parent.is_none() && b.board == board.item;
            let roots: Vec<&Block> = diagram.blocks.iter().filter(is_here).collect();
            if diagram.boards.len() > 1 {
                let _ = writeln!(out, "{}\n", paint(colour, BOLD, &board.name));
            }
            for kind in BlockKind::ALL {
                let of_kind = roots.iter().filter(|b| b.kind == kind);
                let of_kind: Vec<&Block> = of_kind.copied().collect();
                if of_kind.is_empty() {
                    continue;
                }
                let title = format!("{} ({})", heading(kind), of_kind.len());
                let _ = writeln!(out, "{}", paint(colour, BOLD, &title));
                for (depth, block) in self.with_inner(&of_kind) {
                    self.block(&mut out, colour, (depth, block), &ends);
                }
                out.push('\n');
            }
        }
        self.leftovers(&mut out, colour);
        for note in &diagram.notes {
            let _ = writeln!(out, "{}", paint(colour, WARN, note));
        }
        out.truncate(out.trim_end().len());
        out.push('\n');
        out
    }

    /// Every harness with its nets as text, coloured when `colour`; `with_supplies` lists the supplies between blocks
    /// too
    pub fn render_harnesses(&self, colour: bool, with_supplies: bool) -> String {
        let mut out = format!("{}\n", paint(colour, BOLD, "Harnesses"));
        let is_shown = |h: &&Harness| with_supplies || h.kind != HarnessKind::Supply;
        let rows = self.diagram.harnesses.iter().filter(is_shown);
        let rows: Vec<Vec<Cell>> = rows.map(|h| self.harness(h)).collect();
        if rows.is_empty() {
            let _ = writeln!(out, "  none: no signal runs between two blocks");
        }
        table(&mut out, "  ", &rows, colour);
        out
    }

    fn leftovers(&self, out: &mut String, colour: bool) {
        let mut by_reason: BTreeMap<&LeftoverReason, Vec<String>> = BTreeMap::new();
        for leftover in &self.diagram.leftovers {
            let parts = by_reason.entry(&leftover.reason).or_default();
            let part = &leftover.part;
            parts.push(self.on_board(&part.item.board, &part.name));
        }
        if by_reason.is_empty() {
            return;
        }
        let _ = writeln!(out, "{}", paint(colour, BOLD, "Not in a block"));
        for (reason, parts) in by_reason {
            let _ = writeln!(out, "  {reason}: {}", parts.join(", "));
        }
        out.push('\n');
    }

    /// The blocks with those in them, each behind the one it is in, and how deep it is
    fn with_inner<'r>(&'r self, roots: &[&'r Block]) -> Vec<(usize, &'r Block)> {
        let mut inner: BTreeMap<&BlockId, Vec<&Block>> = BTreeMap::new();
        for block in &self.diagram.blocks {
            if let Some(parent) = &block.parent {
                inner.entry(parent).or_default().push(block);
            }
        }
        let mut open: Vec<(usize, &Block)> = roots.iter().rev().map(|b| (0, *b)).collect();
        let mut out = Vec::new();
        while let Some((depth, block)) = open.pop() {
            out.push((depth, block));
            let mut held = inner.remove(&block.id).unwrap_or_default();
            held.sort_by_key(|b| b.kind);
            // The first one is taken from the end
            open.extend(held.into_iter().rev().map(|b| (depth + 1, b)));
        }
        out
    }

    /// What each block is connected to
    fn ends(&self, with_supplies: bool) -> BTreeMap<&BlockId, Ends<'_>> {
        let blocks = self.diagram.blocks.iter();
        let blocks: BTreeMap<&BlockId, &Block> = blocks.map(|b| (&b.id, b)).collect();
        let mut out: BTreeMap<&BlockId, Ends<'_>> = BTreeMap::new();
        for harness in &self.diagram.harnesses {
            if harness.kind == HarnessKind::Supply && !with_supplies {
                continue;
            }
            let (Some(a), Some(b)) = (blocks.get(&harness.a), blocks.get(&harness.b)) else {
                continue;
            };
            for (at, other) in [(a, b), (b, a)] {
                let ends = out.entry(&at.id).or_default();
                let new = || (self.short_name(other, &at.board), Vec::new());
                let (_, harnesses) = ends.entry(&other.id).or_insert_with(new);
                harnesses.push(&harness.name);
            }
        }
        out
    }

    /// The reference of the part a block is about, else its title, with the board in front when that is another one
    fn short_name(&self, block: &Block, seen_from: &ItemRef) -> String {
        let name = block.main.as_ref().map_or(&block.title, |main| &main.name);
        // The name of a block that a linked board brings has the board already
        if block.board == *seen_from || block.own_name.is_some() {
            return name.clone();
        }
        let mut boards = self.diagram.boards.iter();
        match boards.find(|b| b.item == block.board) {
            Some(board) => format!("{}/{name}", board.name),
            None => name.clone(),
        }
    }

    /// `name` of something on a board, with the board in front when that is a linked one
    fn on_board(&self, board: &Nth, name: &str) -> String {
        let mut linked = self.diagram.boards.iter().skip(1);
        match linked.find(|b| b.item.board == *board) {
            Some(board) => format!("{}/{name}", board.name),
            None => name.to_owned(),
        }
    }

    /// A block with its line, and below it its rails and its harnesses
    fn block(
        &self,
        out: &mut String,
        colour: bool,
        (depth, block): (usize, &Block),
        ends: &BTreeMap<&BlockId, Ends<'_>>,
    ) {
        let indent = "  ".repeat(depth + 1);
        let title = match block.alike.len() {
            0 | 1 => block.title.clone(),
            count => format!("{count} x {}", block.title),
        };
        match &block.text {
            Some(text) => {
                let used = indent.len() + title.chars().count();
                let gap = TITLE_WIDTH_MAX.saturating_sub(used).max(2);
                let _ = writeln!(out, "{indent}{title}{}{text}", " ".repeat(gap));
            }
            None => {
                let _ = writeln!(out, "{indent}{title}");
            }
        }
        let mut about: Vec<String> = Vec::new();
        if block.parts.len() > 1 {
            about.push(format!("{} parts", block.parts.len()));
        }
        if block.alike.len() > 1 {
            let names: Vec<&str> = block.alike.iter().map(|m| m.name.as_str()).collect();
            about.push(names.join(", "));
        }
        for (word, is_source) in [("makes", true), ("takes", false)] {
            let tags = block.supplies.iter().filter(|t| t.is_source == is_source);
            let names: Vec<&str> = tags.map(|t| base(&t.net.name)).collect();
            if !names.is_empty() {
                about.push(format!("{word} {}", names.join(", ")));
            }
        }
        if let Some(ends) = ends.get(&block.id) {
            let mut ends: Vec<&(String, Vec<&str>)> = ends.values().collect();
            ends.sort_by(|(x, _), (y, _)| natural_cmp(x, y));
            let ends = ends.into_iter();
            let ends: Vec<String> = ends
                .map(|(name, harnesses)| format!("{name} ({})", harnesses.join(", ")))
                .collect();
            about.push(format!("to {}", ends.join(", ")));
        }
        if !about.is_empty() {
            let about = paint(colour, DIM, &about.join("; "));
            let _ = writeln!(out, "{indent}    {about}");
        }
    }

    fn title(&self, id: &BlockId) -> String {
        let Some(block) = self.diagram.block(id) else {
            return String::new();
        };
        match block.own_name {
            Some(_) => block.title.clone(),
            None => self.on_board(&block.board.board, &block.title),
        }
    }

    fn harness(&self, harness: &Harness) -> Vec<Cell> {
        let arrow = match harness.flow {
            HarnessFlow::Unknown => "-",
            HarnessFlow::AToB => "->",
            HarnessFlow::BToA => "<-",
            HarnessFlow::Both => "<->",
        };
        let nets = harness.lines.iter().map(|line| {
            let net = base(&line.net.name);
            let text = match &line.signal {
                Some(signal) if signal != net => format!("{signal}={net}"),
                _ => net.to_owned(),
            };
            match harness.kind {
                HarnessKind::Contacts => format!("{text} ({})", line.touching()),
                _ => text,
            }
        });
        let nets: Vec<String> = nets.collect();
        vec![
            plain(format!(
                "{} {arrow} {}",
                self.title(&harness.a),
                self.title(&harness.b)
            )),
            plain(harness.kind.name()),
            plain(harness.name.clone()),
            Cell(nets.join(" "), DIM),
        ]
    }
}

/// What stands over the blocks of a kind
fn heading(kind: BlockKind) -> &'static str {
    match kind {
        BlockKind::Mcu => "Controllers",
        BlockKind::Supply => "Supplies",
        BlockKind::Connector => "Connectors",
        BlockKind::Interface => "Interfaces",
        BlockKind::Sensor => "Sensors",
        BlockKind::Memory => "Memories",
        BlockKind::Protection => "Protection",
        BlockKind::Other => "Other",
    }
}
