//! The schematic sheets as drawn (VIEW-13). This file has the widget and what it keeps.
//!
//! | What | Where |
//! |---|---|
//! | The tree of the sheets, and which one shows | `panel.rs`, `query.rs`, `tree_marks.rs` |
//! | A sheet as a display list | `scene.rs`, `picture/` with `shapes.rs`, `words.rs`, `inks.rs` |
//! | KiCad's colours or the app's (VIEW-59) | `colours.rs` |
//! | What is under the pointer, in short (VIEW-60) | `facts.rs`, `card.rs` |
//! | Pan, zoom, fit, and what is drawn in a frame | `canvas.rs` |
//! | What changed since an older revision (VIEW-56) | `changes/` |
//! | What lies over the sheet | `layers/`, a file each; `marks.rs` places the findings |
//! | The glow and the moving charge of nets with power (VIEW-66) | `layers/powered.rs`, `glow.rs`, `charge.rs` |
//! | What the pointer does | `events.rs`, `hit.rs`, `snaps.rs`, `toolbar.rs`, and the tools of `better_erc::edit` |
//! | Selections made elsewhere, links, tooltips, operations | `reveal.rs`, `follow.rs`, `tooltip.rs` with `again.rs`, `editing.rs` |

mod again;
mod canvas;
mod card;
mod changes;
mod colours;
mod editing;
mod events;
mod facts;
mod follow;
mod hit;
mod inks;
mod layers;
mod marks;
pub(crate) mod panel;
mod picture;
mod query;
mod reveal;
mod scene;
mod shapes;
mod snaps;
#[cfg(test)]
mod support;
mod toolbar;
mod tooltip;
mod tree_marks;
mod words;

pub(crate) use editing::SheetFiles;
pub use panel::SheetsFilter;
pub use query::SheetsQuery;

use crate::draw;
use crate::session::{Request, Session, ViewScope};
use better_erc::workspace::Scope;
use better_erc::workspace::query::SheetTree;
use canvas::Canvas;
use changes::Switch;
use colours::SheetColours;
use egui::UiBuilder;
use layers::Powered;
use scene::SceneQuery;
use ve_app::prelude::*;
use ve_theme::props::notice;
use ve_theme::settings::SettingsUi;
use ve_theme::{EmptyState, Tone, UiExt};

/// The pages of the Settings window about the sheets
pub(crate) fn settings(s: &mut SettingsUi<'_>, ctx: &egui::Context) {
    colours::settings(s, ctx);
    layers::settings(s, ctx);
    editing::settings(s, ctx);
}

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "sheets";

/// A sheet of the scope's boards, as drawn
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetsView {
    scope: ViewScope,
    #[serde(skip)]
    canvas: Canvas,
    /// Whether the marks of what changed since the older revision are off
    hides_changes: bool,
    /// [`Focus::selected`](crate::session::Focus::selected) of the selection that needs no other sheet: made here, or a
    /// sheet of it was opened
    #[serde(skip)]
    settled: u64,
}

#[typetag::serde(name = "sheets")]
impl Widget for SheetsView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Sheets"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let trees = session.ask(&scope, &SheetsQuery);

        if focus.is_return {
            // The place in the history has its own sheet
            self.settled = focus.selected;
        }

        let mut out = Vec::new();
        if let Some(trees) = &trees.value {
            self.follow_selection(&session, (&scope, trees), &mut out);
        }
        ui.push_id(id, |ui| {
            // A long name makes the row wider than the pane, and the sheet must not go on under what is beside it: the
            // row has a place of its own, of which only the part in the pane counts
            let room = ui.available_rect_before_wrap();
            let mut row = ui.new_child(UiBuilder::new().max_rect(room));
            row.horizontal(|ui| {
                draw::scope_picker(ui, &mut self.scope, &session);
                if let Some(trees) = &trees.value {
                    path(ui, &session, (&scope, trees));
                }
            });
            ui.advance_cursor_after_rect(row.min_rect().intersect(room));
            if let Some(why) = tree_marks::showing(&session, &scope).error {
                let what = "The sheets that show the selection are not known.";
                notice(ui, Tone::Crit, format!("{what} {why}"));
            }
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &trees),
                &mut out,
                |ui, trees, out| self.sheet(ui, &session, (&scope, trees), out),
            );
        });
        let is_own = |r: &Request| matches!(r, Request::Select(_) | Request::Toggle(_));
        let is_own = out.iter().any(is_own);
        session.apply(out);
        if is_own {
            self.settled = session.focus().selected;
        }
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The schematic sheets of the open designs as drawn. A sheet file used twice is two sheets, each with \
                    its own references."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl SheetsView {
    /// Opens a sheet of a selection that was made elsewhere, once, when the shown one has nothing of it
    fn follow_selection(
        &mut self,
        session: &Session,
        (scope, trees): (&Scope, &[SheetTree]),
        out: &mut Vec<Request>,
    ) {
        let selected = session.focus().selected;
        if self.settled == selected {
            return;
        }
        let showing = tree_marks::showing(session, scope);
        // After an error the value is an older answer
        if showing.pending || showing.error.is_some() {
            return;
        }
        let Some(showing) = showing.value else {
            return;
        };
        let chosen = session.filters(scope).sheets;
        let current = query::shown(trees, chosen.as_ref());
        // With no sheet of it here it stays open: the boards of another scope can have one
        if current.is_some_and(|c| showing.contains(&c.sheet.item)) {
            self.settled = selected;
        } else if let Some(sheet) = query::to_open(trees, current, &showing) {
            self.settled = selected;
            let filter = Request::Filter(scope.clone(), SheetsFilter(sheet.clone()).into());
            out.push(Request::Follow(Box::new(filter)));
        }
    }

    fn sheet(
        &mut self,
        ui: &mut Ui,
        session: &Session,
        (scope, trees): (&Scope, &[SheetTree]),
        out: &mut Vec<Request>,
    ) {
        let chosen = session.filters(scope).sheets;
        let Some(sheet) = query::shown(trees, chosen.as_ref()) else {
            let _nothing_to_click = EmptyState::new("There is no drawing to show")
                .text(panel::NOT_DRAWN)
                .show(ui);
            return;
        };
        let colours = SheetColours::of(ui.ctx());
        let scene = session.ask(
            scope,
            &SceneQuery {
                sheet: sheet.sheet.item.clone(),
                inks: colours.inks(ui, session),
            },
        );
        if let Some(why) = colours.problem(session) {
            notice(ui, Tone::Warn, &why);
        }
        let template = scene.value.as_ref().and_then(|s| s.as_ref().as_ref());
        if let Some(why) = template.and_then(|s| s.problem.as_deref()) {
            notice(ui, Tone::Warn, why);
        }
        if let Some(why) = layers::failure(session, scope) {
            notice(ui, Tone::Crit, why);
        }
        let powered = Powered::of(ui.ctx(), (session, scope), &sheet.sheet.item);
        if let Some(why) = powered.failure {
            notice(ui, Tone::Crit, why);
        }
        let known = changes::known(session, &sheet.sheet.item.project);
        if let Some(why) = known.failure().filter(|_| !self.hides_changes) {
            notice(ui, Tone::Crit, why);
        }
        let projects = session.workspace().projects();
        draw::content(
            ui,
            (&projects, scope),
            ("sheet", &scene),
            out,
            |ui, scene, out| {
                if let Some(scene) = scene.as_ref() {
                    let changes = Switch {
                        known: &known,
                        sheet: &sheet.sheet.item,
                        is_off: &mut self.hides_changes,
                    };
                    self.canvas
                        .show(ui, (session, scope), (scene, changes), out);
                }
            },
        );
    }
}

/// Where the shown sheet is in the tree, and its file
fn path(ui: &mut Ui, session: &Session, (scope, trees): (&Scope, &[SheetTree])) {
    let chosen = session.filters(scope).sheets;
    if let Some(sheet) = query::shown(trees, chosen.as_ref()) {
        let item = &sheet.sheet.item;
        if draw::board_mark(ui, item).is_some() {
            ui.label(&item.board.name)
                .on_hover_text("The board the sheet is of");
        }
        ui.label(&sheet.sheet.name);
        ui.muted_label(&sheet.file);
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Sheets",
    group_path: "",
    tags: &["sheet", "schematic", "drawing", "hierarchy"],
    spawn_fn: || Box::<SheetsView>::default(),
});
