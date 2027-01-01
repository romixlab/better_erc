//! The panel of the Sheets page (VIEW-13): the tree of the sheets. A click shows the sheet.

use super::changes::{self, Known};
use super::query::{SheetsQuery, shown};
use super::tree_marks;
use crate::draw::{PanelRow, content};
use crate::session::{GroupFilter, Request, Session};
use better_erc::workspace::query::{SheetRow, SheetTree};
use better_erc::workspace::{Item, ItemRef, Scope};
use egui::collapsing_header::CollapsingState;
use egui::{Id, Ui};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ve_theme::UiExt;
use ve_theme::icons::ph;

/// What the tree is called in the texts of the empty and loading states
const WHAT: &str = "sheets";

/// Why a sheet of a netlist or a PDF cannot be shown, and what would help
pub(super) const NOT_DRAWN: &str = "The design was read from a file without drawings, such as a netlist or a PDF. Open its KiCad project (.kicad_pro) \
     or its root sheet (.kicad_sch) to see the sheets.";

/// The sheet the page shows, one of the places of its file
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetsFilter(pub ItemRef);

impl GroupFilter for SheetsFilter {
    fn label(&self) -> String {
        match &self.0.item {
            Item::Sheet(path) => path.name.clone(),
            _ => self.0.to_string(),
        }
    }

    fn item(&self) -> Option<&ItemRef> {
        Some(&self.0)
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let chosen = session.filters(&scope).sheets;
    let trees = session.ask(&scope, &SheetsQuery);
    content(
        ui,
        (&projects, &scope),
        (WHAT, &trees),
        out,
        |ui, trees, out| {
            let marked = tree_marks::showing(session, &scope).value;
            let marked = marked.unwrap_or_default();
            let changes: Vec<Known> = trees
                .iter()
                .map(|tree| changes::known(session, &tree.board.item.project))
                .collect();
            let chosen = chosen.as_ref();
            show(ui, &scope, (trees, chosen, &marked, &changes), out);
        },
    );
}

fn show(
    ui: &mut Ui,
    scope: &Scope,
    (trees, chosen, marked, changes): (
        &[SheetTree],
        Option<&SheetsFilter>,
        &BTreeSet<ItemRef>,
        &[Known],
    ),
    out: &mut Vec<Request>,
) {
    let current = shown(trees, chosen).map(|s| &s.sheet.item);
    for (at, (tree, changes)) in trees.iter().zip(changes).enumerate() {
        if at > 0 {
            let gap = ui.tokens().space.m;
            ui.add_space(gap);
        }
        // The sheets of one board alone need no name over them
        let under = usize::from(trees.len() > 1);
        if under > 0 && !heading(ui, tree, (current, marked)) {
            continue;
        }
        if tree.sheets.is_empty() {
            ui.muted_label(format!("{} has no sheets.", tree.board.name));
        }
        for sheet in &tree.sheets {
            let item = &sheet.sheet.item;
            let is = (current == Some(item), marked.contains(item));
            row(ui, scope, (sheet, sheet.depth + under, changes), is, out);
        }
    }
}

/// The row over the sheets of a board, which a click folds away and shows again; whether they show
fn heading(
    ui: &mut Ui,
    tree: &SheetTree,
    (current, marked): (Option<&ItemRef>, &BTreeSet<ItemRef>),
) -> bool {
    let name = &tree.board.name;
    let id = Id::unique(("sheets of board", tree.board.item.to_string()));
    let mut fold = CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let is_open = fold.is_open();
    let count = match tree.sheets.len() {
        1 => "1 sheet".to_owned(),
        n => format!("{n} sheets"),
    };
    // What a row of the folded ones would show
    let has = |is: &dyn Fn(&ItemRef) -> bool| {
        let mut sheets = tree.sheets.iter();
        !is_open && sheets.any(|s| is(&s.sheet.item))
    };
    let is_marked = has(&|sheet| marked.contains(sheet));
    let row = PanelRow {
        icon: match (is_open, is_marked) {
            (true, _) => ph::CARET_DOWN.into(),
            (false, false) => ph::CARET_RIGHT.into(),
            (false, true) => tree_marks::ICON,
        },
        label: name,
        count: &count,
        depth: 0,
        is_on: true,
        is_current: has(&|sheet| current == Some(sheet)),
        about: Some(&tree.board.item),
    };
    let response = row.show(ui).on_hover_ui(|ui| {
        ui.strong(name);
        ui.label(format!("Board of {}, {count}", tree.board.item.project));
        if is_marked {
            ui.label("A sheet of it shows the selection");
        }
        ui.muted_label(match is_open {
            true => "Click: fold its sheets away",
            false => "Click: show its sheets",
        });
    });
    if response.clicked() {
        fold.toggle(ui);
        fold.store(ui.ctx());
    }
    fold.is_open()
}

fn row(
    ui: &mut Ui,
    scope: &Scope,
    (sheet, depth, changes): (&SheetRow, usize, &Known),
    (is_current, is_marked): (bool, bool),
    out: &mut Vec<Request>,
) {
    let name = &sheet.sheet.name;
    let page = sheet.page.as_deref().unwrap_or_default();
    let marks = changes.marks(&sheet.sheet.item);
    let changed = marks.map_or(0, |marks| marks.changes.len());
    let count = match (changed, page) {
        (0, page) => page.to_owned(),
        (n, "") => changes::count(n),
        (n, page) => format!("{} · {page}", changes::count(n)),
    };
    let row = PanelRow {
        icon: match is_marked {
            true => tree_marks::ICON,
            false => ph::FILE_TEXT.into(),
        },
        label: name,
        count: &count,
        depth,
        is_on: sheet.is_drawn,
        is_current,
        about: None,
    };
    let response = row
        .show(ui)
        .on_hover_ui(|ui| {
            ui.strong(name);
            ui.label(&sheet.file);
            if let Some(page) = &sheet.page {
                ui.label(format!("Page {page}"));
            }
            for line in changes.about(&sheet.sheet.item) {
                ui.label(line);
            }
            ui.muted_label("Click: show the sheet");
        })
        .on_disabled_hover_text(format!("{name} has no drawing. {NOT_DRAWN}"));
    if response.clicked() && !is_current {
        let filter = SheetsFilter(sheet.sheet.item.clone());
        out.push(Request::Filter(scope.clone(), filter.into()));
    }
}
