//! The state of the product in the bottom bar: what it is now, and a short list that changes it. The list has the named
//! states and the switches, never a combination of them.

use super::list;
use super::query::{ProjectStates, StatesQuery};
use super::words::{self, EVERYTHING_ON};
use crate::pages::Page;
use crate::session::{Request, Session};
use better_erc::workspace::states::SwitchKind;
use better_erc::workspace::{ProjectInfo, Scope};
use egui::Ui;
use std::sync::Arc;
use ve_dash::Item;
use ve_theme::menu::LinkButton;
use ve_theme::props::filter_field;
use ve_theme::{Tone, UiExt};

/// The id of the bar's item that opens the list
pub(crate) const SELECTOR: &str = "state";
const MARK: &str = "state.mark";

/// With more switches than this the list has a filter
const UNFILTERED_MAX: usize = 10;

/// The selector
#[derive(Debug, Default)]
pub(crate) struct Selector {
    last: Option<Arc<Vec<ProjectStates>>>,
    /// The text the switches are filtered by
    filter: String,
}

/// The items of the bottom bar: the state now, after a mark when it is not everything on
pub(crate) fn items(session: &Session) -> Vec<Item> {
    let projects = shown(session);
    let switched: Vec<&ProjectInfo> = projects
        .iter()
        .filter(|p| !p.product_state.is_everything_on())
        .collect();
    let (text, about) = match switched.as_slice() {
        [] => (EVERYTHING_ON.to_owned(), EVERYTHING_ON.to_owned()),
        [one] => {
            let text = words::state(&one.product_state);
            let changed = words::all_changed(&one.product_state.changed);
            let about = if changed.is_empty() {
                text.clone()
            } else {
                changed
            };
            (text, about)
        }
        many => {
            let states = many.iter();
            let states = states.map(|p| format!("{}: {}", p.name, words::state(&p.product_state)));
            let states: Vec<String> = states.collect();
            (
                format!("{} projects switched", many.len()),
                states.join("\n"),
            )
        }
    };
    let mut items = Vec::new();
    if !switched.is_empty() {
        let mark = Item::link(Tone::Warn, "Switched").id(MARK);
        items.push(mark.hover(format!("Not everything is on: {about}")));
    }
    let state = Item::popover(SELECTOR, text).hover(format!(
        "The state every page shows: {about}\nClick: choose a state or turn a switch"
    ));
    items.push(if projects.iter().any(|p| p.generation.is_some()) {
        state
    } else {
        state.disabled_because("No project is loaded")
    });
    items
}

/// The project in front, or every one while the views show all
fn shown(session: &Session) -> Vec<ProjectInfo> {
    let scope = session.focus().scope;
    let projects = session.workspace().projects().into_iter();
    projects
        .filter(|p| scope.project().is_none_or(|name| *name == p.name))
        .collect()
}

impl Selector {
    /// Draws the list
    pub(crate) fn show(&mut self, ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
        let projects = shown(session);
        let states = session.ask(&Scope::Workspace, &StatesQuery);
        let states = states.or_last(&mut self.last);
        let known = states.value.as_deref().map_or(&[][..], Vec::as_slice);
        let known: Vec<&ProjectStates> = projects
            .iter()
            .filter_map(|p| known.iter().find(|k| k.project == p.name))
            .collect();
        if known.is_empty() {
            ui.muted_label(match &states.error {
                Some(error) => format!("The switches cannot be read: {error}"),
                None => "Reading the switches…".to_owned(),
            });
        }
        let switches: usize = known.iter().map(|k| k.switches.len()).sum();
        if switches > UNFILTERED_MAX {
            filter_field(ui, &mut self.filter, "Filter the switches");
        } else {
            self.filter.clear();
        }
        for of in &known {
            ui.push_id(&of.project, |ui| {
                if known.len() > 1 {
                    ui.strong(of.project.as_str());
                }
                self.project(ui, of, out);
            });
        }
        ui.separator();
        let page = ui
            .add(LinkButton::new("States page"))
            .on_hover_text("What each switch takes down, every rail, and the named states");
        if page.clicked() {
            out.push(Request::ShowPage(Page::States));
            ui.close();
        }
    }

    fn project(&self, ui: &mut Ui, of: &ProjectStates, out: &mut Vec<Request>) {
        let now = (&of.project, &of.state);
        let mut is_chosen = list::everything_on(ui, now, out);
        for named in &of.named {
            is_chosen |= list::named(ui, now, named, out);
        }
        if is_chosen {
            ui.close();
        }
        if of.switches.is_empty() {
            ui.muted_label("Nothing to switch").on_hover_text(
                "Every rail is always on: no linked board, no source that could be absent and no supply that is switched",
            );
        }
        let mut is_found = of.switches.is_empty();
        for kind in SwitchKind::ALL {
            let mut rows = of.of_kind(kind, &self.filter).peekable();
            if rows.peek().is_none() {
                continue;
            }
            is_found = true;
            let (title, help) = list::group_title(kind);
            ui.muted_label(title).on_hover_text(help);
            for row in rows {
                ui.push_id(row.key.to_string(), |ui| {
                    ui.horizontal_wrapped(|ui| list::toggle(ui, &of.project, row, out));
                });
            }
        }
        if !is_found {
            ui.muted_label("No switch matches the filter");
        }
    }
}
