//! The panel of the Blocks page: the level, the sheets to fold, the kinds of harness, the blocks by kind, the blocks of
//! the project file, and the parts in no block. What is chosen is the page's filter, which the page, this panel and
//! the inspector's harness section follow.

use super::doors::folded;
use super::query::BlocksQuery;
use super::{WHAT, own};
use crate::draw::{self, PanelRow, content};
use crate::panels::inspector::parts::long_list;
use crate::session::{Focus, GroupFilter, Request, Session};
use better_erc::workspace::Scope;
use better_erc::workspace::query::{
    BlockDiagram, BlockId, BlockKind, BlockOptions, HarnessKind, LeftoverReason, Level, Named,
};
use egui::Ui;
use erc_diagram::{Shown, count_minor, sheets};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ve_theme::icons::ph;
use ve_theme::{ActionButton, UiExt};

/// What the page shows of the blocks
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BlocksFilter {
    /// What the blocks are at first
    pub level: Level,
    /// The blocks opened into what they hold
    pub open: BTreeSet<BlockId>,
    /// What is drawn of the harnesses and the kinds of block
    pub shown: Shown,
}

impl BlocksFilter {
    /// What the page's query asks for
    pub fn options(&self) -> BlockOptions {
        BlockOptions {
            level: self.level,
            open: self.open.clone(),
        }
    }

    /// Whether something of the diagram is not shown or dimmed
    pub(super) fn is_narrowed(&self) -> bool {
        self.shown.only.is_some() || !self.shown.hidden.is_empty()
    }
}

impl GroupFilter for BlocksFilter {
    fn label(&self) -> String {
        let hidden = self.shown.hidden.iter().map(|k| format!("no {}", k.name()));
        let only = self.shown.only.map(|k| block_kind(k).1.to_owned());
        let words: Vec<String> = only.into_iter().chain(hidden).collect();
        match words.is_empty() {
            true => level_words(self.level).0.to_owned(),
            false => words.join(", "),
        }
    }

    /// The level, the open blocks and the folded sheets stay: they leave nothing out
    fn cleared(&self) -> Option<Self> {
        let mut all = self.clone();
        all.shown.only = None;
        all.shown.hidden.clear();
        Some(all)
    }
}

/// The name and the help of a level
fn level_words(level: Level) -> (&'static str, &'static str) {
    match level {
        Level::Sheets => ("Sheets", "A block for each sheet, as drawn"),
        Level::Functions => (
            "Functions",
            "A block for each IC or connector, with the parts that serve it on any sheet",
        ),
        Level::Parts => ("Parts", "A block for each part"),
    }
}

/// The icon and the name of a kind of block
pub(super) fn block_kind(kind: BlockKind) -> (&'static str, &'static str) {
    match kind {
        BlockKind::Mcu => (ph::CPU, "Controllers"),
        BlockKind::Supply => (ph::LIGHTNING, "Supplies"),
        BlockKind::Connector => (ph::PLUGS, "Connectors"),
        BlockKind::Interface => (ph::SHARE_NETWORK, "Interfaces"),
        BlockKind::Sensor => (ph::THERMOMETER, "Sensors"),
        BlockKind::Memory => (ph::DATABASE, "Memories"),
        BlockKind::Protection => (ph::SHIELD, "Protection"),
        BlockKind::Other => (ph::SQUARE, "Other"),
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let focus = session.focus();
    let scope = focus.scope.clone();
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).blocks.unwrap_or_default();
    let blocks = session.ask(&scope, &BlocksQuery(filter.options()));
    content(
        ui,
        (&projects, &scope),
        (WHAT, &blocks),
        out,
        |ui, diagrams, out| {
            let mut wanted = filter.clone();
            levels(ui, &mut wanted);
            frames(ui, diagrams, &mut wanted);
            harness_kinds(ui, diagrams, &mut wanted.shown);
            minor_lines(ui, diagrams, &mut wanted.shown);
            block_kinds(ui, diagrams, &mut wanted.shown);
            if wanted != filter {
                ask(&scope, wanted, out);
            }
            own::section(ui, session, &focus, diagrams, out);
            leftovers(ui, &focus, diagrams, out);
        },
    );
}

/// Makes `wanted` the page's filter, or none when it is what a fresh page shows
pub(super) fn ask(scope: &Scope, wanted: BlocksFilter, out: &mut Vec<Request>) {
    out.push(Request::Filter(scope.clone(), wanted.into()));
}

fn row(
    ui: &mut Ui,
    (icon, label): (&'static str, &str),
    count: &str,
    is_current: bool,
) -> egui::Response {
    PanelRow {
        icon: icon.into(),
        label,
        count,
        depth: 0,
        is_on: true,
        is_current,
        about: None,
    }
    .show(ui)
}

fn levels(ui: &mut Ui, wanted: &mut BlocksFilter) {
    ui.section_header("Level", "What a block stands for");
    for level in Level::ALL {
        let icon = match level {
            Level::Sheets => ph::CIRCUITRY,
            Level::Functions => ph::SQUARES_FOUR,
            Level::Parts => ph::PUZZLE_PIECE,
        };
        let (name, help) = level_words(level);
        let is_current = wanted.level == level;
        let response = row(ui, (icon, name), "", is_current).on_hover_text(help);
        if response.clicked() && !is_current {
            wanted.level = level;
            // The blocks of another level are others
            wanted.open.clear();
        }
    }
}

/// The sheets at the functions level: a click shows the blocks of one, or folds them to a box
fn frames(ui: &mut Ui, diagrams: &[BlockDiagram], wanted: &mut BlocksFilter) {
    let sheets = sheets(diagrams, &wanted.shown);
    if sheets.is_empty() {
        return;
    }
    ui.section_header(
        "Frames",
        "A frame around the blocks of each sheet, or one box for them",
    );
    let mut turned = None;
    ui.horizontal_wrapped(|ui| {
        for (label, help, is_folded, why_not) in [
            (
                "Fold all",
                "Show each sheet as one box",
                true,
                "Every sheet is one box",
            ),
            (
                "Show all",
                "Show the blocks of every sheet",
                false,
                "Every sheet shows its blocks",
            ),
        ] {
            let is_done = sheets.iter().all(|s| s.is_folded == is_folded);
            let button = ActionButton::new(label, help);
            let button = button.disabled_because(is_done.then_some(why_not));
            if ui.add(button).clicked() {
                let all = sheets.iter().map(|s| (s.sheet.item.clone(), is_folded));
                turned = Some(all.collect::<Vec<_>>());
            }
        }
    });
    for sheet in &sheets {
        let (icon, help) = match sheet.is_folded {
            true => (ph::CARET_RIGHT, "One box now. Click: show its blocks"),
            false => (ph::CARET_DOWN, "Click: show it as one box"),
        };
        let count = sheet.count().to_string();
        let row = row(ui, (icon, sheet.sheet.name.as_str()), &count, false).on_hover_text(help);
        if row.clicked() {
            turned = Some(vec![(sheet.sheet.item.clone(), !sheet.is_folded)]);
        }
    }
    for (sheet, is_folded) in turned.into_iter().flatten() {
        *wanted = folded(wanted, &sheet, is_folded);
    }
}

/// The kinds of harness there are, each with a switch; a supply is a tag on its blocks until its switch draws it
fn harness_kinds(ui: &mut Ui, diagrams: &[BlockDiagram], shown: &mut Shown) {
    let mut counts: BTreeMap<HarnessKind, usize> = BTreeMap::new();
    for harness in diagrams.iter().flat_map(|d| &d.harnesses) {
        *counts.entry(harness.kind).or_default() += 1;
    }
    ui.section_header("Harnesses", "Click a kind to draw it, or to leave it out");
    if counts.is_empty() {
        ui.muted_label("No net runs between two blocks");
    }
    for (kind, count) in counts {
        let is_drawn = shown.draws(kind);
        let (icon, help) = match (is_drawn, kind) {
            (true, _) => (ph::EYE, "Click: leave these lines out"),
            (false, HarnessKind::Supply) => (
                ph::EYE_SLASH,
                "Shown as tags on the blocks. Click: draw the lines too",
            ),
            (false, _) => (ph::EYE_SLASH, "Click: draw these lines"),
        };
        let row = row(ui, (icon, kind.name()), &count.to_string(), is_drawn).on_hover_text(help);
        if !row.clicked() {
            continue;
        }
        match (kind, is_drawn) {
            (HarnessKind::Supply, _) => shown.supply_lines = !is_drawn,
            (_, true) => {
                shown.hidden.insert(kind);
            }
            (_, false) => {
                shown.hidden.remove(&kind);
            }
        }
    }
}

/// The harnesses of little weight: drawn all the time, or with the selection
fn minor_lines(ui: &mut Ui, diagrams: &[BlockDiagram], shown: &mut Shown) {
    let count = count_minor(diagrams, shown);
    if count == 0 {
        return;
    }
    let is_drawn = shown.minor_lines;
    let (icon, help) = match is_drawn {
        true => (
            ph::EYE,
            "Click: draw these lines only with a block that is selected",
        ),
        false => (
            ph::EYE_SLASH,
            "Single signals between two blocks. They show while one of the blocks is selected or under the pointer. \
             Click: draw them all",
        ),
    };
    let row = row(ui, (icon, "Minor lines"), &count.to_string(), is_drawn).on_hover_text(help);
    if row.clicked() {
        shown.minor_lines = !is_drawn;
    }
}

/// The closed blocks by kind: a click dims the others
fn block_kinds(ui: &mut Ui, diagrams: &[BlockDiagram], shown: &mut Shown) {
    let mut counts: BTreeMap<BlockKind, usize> = BTreeMap::new();
    let blocks = diagrams.iter().flat_map(|d| &d.blocks);
    for block in blocks.filter(|b| !b.is_open) {
        *counts.entry(block.kind).or_default() += block.alike.len().max(1);
    }
    ui.section_header("Blocks", "Click a kind to dim the others");
    for (kind, count) in counts {
        let is_current = shown.only == Some(kind);
        let help = match is_current {
            true => "Click: show every kind alike",
            false => "Click: dim the other kinds",
        };
        let row = row(ui, block_kind(kind), &count.to_string(), is_current).on_hover_text(help);
        if row.clicked() {
            shown.only = (!is_current).then_some(kind);
        }
    }
}

/// The parts that no block takes, by the reason, and what the project file says that the design does not bear out
fn leftovers(ui: &mut Ui, focus: &Focus, diagrams: &[BlockDiagram], out: &mut Vec<Request>) {
    let mut by_reason: BTreeMap<&LeftoverReason, Vec<&Named>> = BTreeMap::new();
    for leftover in diagrams.iter().flat_map(|d| &d.leftovers) {
        let parts = by_reason.entry(&leftover.reason).or_default();
        parts.push(&leftover.part);
    }
    let count: usize = by_reason.values().map(Vec::len).sum();
    if count > 0 {
        let help = "The parts that no block takes, with the reason";
        long_list("Not in a block", count, help).show(ui, |ui| {
            for (reason, parts) in by_reason {
                ui.muted_label(reason.to_string());
                draw::names(ui, focus, parts.into_iter().map(|p| (p, &[][..])), out);
            }
        });
    }
    for note in diagrams.iter().flat_map(|d| &d.notes) {
        ui.muted_label(note);
    }
}
