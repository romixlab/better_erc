//! The block diagram as a terminal shows it.

use super::BlocksReport;
use crate::lookup::text::{BOLD, Cell, DIM, WARN, paint, plain, table};
use crate::workspace::query::{Block, BlockId, Harness, HarnessFlow, HarnessKind, LeftoverReason};
use std::collections::BTreeMap;
use std::fmt::Write as _;

impl BlocksReport {
    /// The report as text, coloured when `colour`; `with_supplies` lists the supply lines between blocks too, which are
    /// on the blocks already
    pub fn render(&self, colour: bool, with_supplies: bool) -> String {
        let diagram = &self.diagram;
        let mut out = String::new();
        let _ = writeln!(out, "{}", paint(colour, BOLD, "Blocks"));
        if diagram.blocks.is_empty() {
            let _ = writeln!(out, "  none: no sheet, IC or connector");
        }
        let rows: Vec<Vec<Cell>> = diagram.blocks.iter().map(|b| self.block(b)).collect();
        table(&mut out, "  ", &rows, colour);

        let _ = writeln!(out, "\n{}", paint(colour, BOLD, "Harnesses"));
        let is_shown = |h: &&Harness| with_supplies || h.kind != HarnessKind::Supply;
        let rows = diagram.harnesses.iter().filter(is_shown);
        let rows: Vec<Vec<Cell>> = rows.map(|h| self.harness(h)).collect();
        if rows.is_empty() {
            let _ = writeln!(out, "  none: no signal runs between two blocks");
        }
        table(&mut out, "  ", &rows, colour);

        let mut by_reason: BTreeMap<&LeftoverReason, Vec<&str>> = BTreeMap::new();
        for leftover in &diagram.leftovers {
            let parts = by_reason.entry(&leftover.reason).or_default();
            parts.push(&leftover.part.name);
        }
        if !by_reason.is_empty() {
            let _ = writeln!(out, "\n{}", paint(colour, BOLD, "Not in a block"));
        }
        for (reason, parts) in by_reason {
            let _ = writeln!(out, "  {reason}: {}", parts.join(", "));
        }
        for note in &diagram.notes {
            let _ = writeln!(out, "\n{}", paint(colour, WARN, note));
        }
        out
    }

    fn title(&self, id: &BlockId) -> &str {
        self.diagram.block(id).map_or("", |b| &b.title)
    }

    fn block(&self, block: &Block) -> Vec<Cell> {
        let depth = std::iter::successors(block.parent.as_ref(), |id| {
            self.diagram.block(id)?.parent.as_ref()
        });
        let count = match block.alike.len() {
            0 | 1 => String::new(),
            count => format!("{count} x "),
        };
        let title = format!("{}{count}{}", "  ".repeat(depth.count()), block.title);
        let supplies = |is_source: bool| {
            let tags = block.supplies.iter().filter(|t| t.is_source == is_source);
            let names: Vec<&str> = tags
                .map(|t| erc_analysis::names::base(&t.net.name))
                .collect();
            names.join(", ")
        };
        let mut about: Vec<String> = block.text.iter().cloned().collect();
        for (word, names) in [("makes", supplies(true)), ("takes", supplies(false))] {
            if !names.is_empty() {
                about.push(format!("{word} {names}"));
            }
        }
        vec![
            plain(title),
            plain(block.kind.name()),
            plain(match block.parts.len() {
                1 => "1 part".to_owned(),
                count => format!("{count} parts"),
            }),
            Cell(about.join("; "), DIM),
        ]
    }

    fn harness(&self, harness: &Harness) -> Vec<Cell> {
        let arrow = match harness.flow {
            HarnessFlow::Unknown => "-",
            HarnessFlow::AToB => "->",
            HarnessFlow::BToA => "<-",
            HarnessFlow::Both => "<->",
        };
        let nets = harness.lines.iter().map(|line| {
            let net = erc_analysis::names::base(&line.net.name);
            match &line.signal {
                Some(signal) if signal != net => format!("{signal}={net}"),
                _ => net.to_owned(),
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
