//! The first row of a page's panel: everything on the page, the current one while no filter is set.

use super::group::{Filtered, PanelRow};
use crate::session::{FilteredPage, GroupFilter, Request};
use egui::{Response, Ui};
use ve_theme::UiExt;
use ve_theme::icons::Icon;

/// The row's name
pub const ALL: &str = "All";

/// Everything a page shows without a filter
pub struct All<'a> {
    /// The page whose filter a click clears
    pub page: FilteredPage,
    pub icon: Icon,
    /// How many rows the page has
    pub count: usize,
    /// What the page holds, for the hover
    pub help: &'a str,
}

impl<F: GroupFilter> Filtered<'_, F> {
    /// Draws the row that shows everything again. It is the current one while the page has no filter, and a click then
    /// asks for nothing.
    pub fn all(&self, ui: &mut Ui, all: All<'_>, out: &mut Vec<Request>) -> Response {
        let is_current = self.current.is_none();
        let count = all.count.to_string();
        let row = PanelRow {
            icon: all.icon,
            label: ALL,
            count: &count,
            depth: 0,
            is_on: true,
            is_current,
            about: None,
        };
        let response = row.show(ui);
        if response.clicked() && !is_current {
            out.push(Request::ClearFilter(self.scope.clone(), all.page));
        }
        response.on_hover_ui(|ui| {
            ui.strong(ALL);
            ui.label(all.help);
            ui.muted_label(match is_current {
                true => "The page has no filter",
                false => "Click: show everything again",
            });
        })
    }
}
