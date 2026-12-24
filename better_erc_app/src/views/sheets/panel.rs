//! The panel of the Sheets page (VIEW-13): the tree of the sheets. A click shows the sheet.

use super::query::{SheetsQuery, shown};
use super::tree_marks;
use crate::draw::{PanelRow, content};
use crate::session::{GroupFilter, Request, Session};
use better_erc::workspace::query::{SheetRow, SheetTree};
use better_erc::workspace::{Item, ItemRef, Scope};
use egui::Ui;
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
            show(ui, &scope, (trees, chosen.as_ref(), &marked), out);
        },
    );
}

fn show(
    ui: &mut Ui,
    scope: &Scope,
    (trees, chosen, marked): (&[SheetTree], Option<&SheetsFilter>, &BTreeSet<ItemRef>),
    out: &mut Vec<Request>,
) {
    let current = shown(trees, chosen).map(|s| &s.sheet.item);
    for (at, tree) in trees.iter().enumerate() {
        if at > 0 {
            let gap = ui.tokens().space.m;
            ui.add_space(gap);
        }
        if tree.sheets.is_empty() {
            ui.muted_label(format!("{} has no sheets.", tree.board.name));
        }
        for sheet in &tree.sheets {
            let item = &sheet.sheet.item;
            let is = (current == Some(item), marked.contains(item));
            row(ui, scope, sheet, is, out);
        }
    }
}

fn row(
    ui: &mut Ui,
    scope: &Scope,
    sheet: &SheetRow,
    (is_current, is_marked): (bool, bool),
    out: &mut Vec<Request>,
) {
    let name = &sheet.sheet.name;
    let row = PanelRow {
        icon: match is_marked {
            true => tree_marks::ICON,
            false => ph::FILE_TEXT.into(),
        },
        label: name,
        count: sheet.page.as_deref().unwrap_or_default(),
        depth: sheet.depth,
        is_on: sheet.is_drawn,
        is_current,
    };
    let response = row
        .show(ui)
        .on_hover_ui(|ui| {
            ui.strong(name);
            ui.label(&sheet.file);
            if let Some(page) = &sheet.page {
                ui.label(format!("Page {page}"));
            }
            ui.muted_label("Click: show the sheet");
        })
        .on_disabled_hover_text(format!("{name} has no drawing. {NOT_DRAWN}"));
    if response.clicked() && !is_current {
        let filter = SheetsFilter(sheet.sheet.item.clone());
        out.push(Request::Filter(scope.clone(), filter.into()));
    }
}
