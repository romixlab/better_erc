//! The schematic sheets as drawn (VIEW-13). This file has the widget and what it keeps.
//!
//! | What | Where |
//! |---|---|
//! | The tree of the sheets, and which one shows | `panel.rs`, `query.rs`, `tree_marks.rs` |
//! | A sheet as a display list | `scene.rs`, `picture.rs` with `shapes.rs`, `words.rs`, `inks.rs` |
//! | Pan, zoom, fit, and what is drawn in a frame | `canvas.rs` |
//! | What lies over the sheet | `layers/`, a file each; `marks.rs` places the findings |
//! | What the pointer does | `events.rs`, `hit.rs`, `snaps.rs`, `toolbar.rs`, and the tools of `better_erc::edit` |
//! | Selections made elsewhere, links, tooltips, operations | `reveal.rs`, `follow.rs`, `tooltip.rs`, `editing.rs` |

mod canvas;
mod editing;
mod events;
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

pub use panel::SheetsFilter;
pub use query::SheetsQuery;

use crate::draw;
use crate::session::{Request, Session, ViewScope};
use better_erc::workspace::Scope;
use better_erc::workspace::query::SheetTree;
use canvas::Canvas;
use inks::Inks;
use scene::SceneQuery;
use ve_app::prelude::*;
use ve_theme::EmptyState;
use ve_theme::UiExt;

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "sheets";

/// A sheet of the scope's boards, as drawn
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SheetsView {
    scope: ViewScope,
    #[serde(skip)]
    canvas: Canvas,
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

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            ui.horizontal(|ui| {
                draw::scope_picker(ui, &mut self.scope, &session);
                if let Some(trees) = &trees.value {
                    path(ui, &session, (&scope, trees));
                }
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &trees),
                &mut out,
                |ui, trees, out| self.sheet(ui, &session, (&scope, trees), out),
            );
        });
        session.apply(out);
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
        let scene = session.ask(
            scope,
            &SceneQuery {
                sheet: sheet.sheet.item.clone(),
                inks: Inks::of(ui),
            },
        );
        let projects = session.workspace().projects();
        draw::content(
            ui,
            (&projects, scope),
            ("sheet", &scene),
            out,
            |ui, scene, out| {
                if let Some(scene) = scene.as_ref() {
                    self.canvas.show(ui, (session, scope), scene, out);
                }
            },
        );
    }
}

/// Where the shown sheet is in the tree, and its file
fn path(ui: &mut Ui, session: &Session, (scope, trees): (&Scope, &[SheetTree])) {
    let chosen = session.filters(scope).sheets;
    if let Some(sheet) = query::shown(trees, chosen.as_ref()) {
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
