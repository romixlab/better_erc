//! The whole design as black boxes with the harnesses between them (VIEW-9, VIEW-61). `query.rs` has what is asked,
//! `diagram.rs` the canvas with `keys.rs` for its keys and `minor.rs` for the harnesses that show with the selection,
//! `doors.rs` what opens and closes, `panel.rs` the page's panel with the level and what is shown, `own.rs` the
//! controls for the blocks of the project file (VIEW-62). The boxes and lines themselves are drawn by the crate
//! `erc_diagram`.

mod diagram;
mod doors;
mod keys;
mod minor;
mod own;
pub(crate) mod panel;
mod query;

pub use panel::BlocksFilter;
pub use query::BlocksQuery;

use crate::draw::{self, Filtered};
use crate::puck;
use crate::session::{Focus, Request, Session, ViewScope};
use crate::views::power::export;
use better_erc::workspace::Scope;
use better_erc::workspace::query::BlockDiagram;
use diagram::Canvas;
use doors::Doors;
use std::sync::Arc;
use ve_app::prelude::*;
use ve_theme::icons::ph;
use ve_theme::{ActionButton, EmptyState};

/// What the answer is called in the texts of the empty and loading states
const WHAT: &str = "blocks";

/// The block diagram of the scope's boards
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BlocksView {
    scope: ViewScope,
    #[serde(skip)]
    canvas: Canvas,
}

#[typetag::serde(name = "blocks")]
impl Widget for BlocksView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Blocks"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let filter = session.filters(&scope).blocks.unwrap_or_default();
        let blocks = session.ask(&scope, &BlocksQuery(filter.options()));
        let page = Filtered {
            scope: &scope,
            current: Some(&filter).filter(|f| f.is_narrowed()),
        };

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                draw::scope_picker(ui, &mut self.scope, &session);
                page.chip(ui, &mut out);
                let diagrams = blocks.value.as_ref().map_or(&[][..], |d| d.as_slice());
                self.open_and_close(ui, (&scope, &filter), diagrams, &mut out);
                self.save_button(ui, &session, diagrams);
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &blocks),
                &mut out,
                |ui, diagrams, out| self.show(ui, &focus, (&scope, &filter), diagrams, out),
            );
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The open designs as blocks with the harnesses between them. A click on a block or a line selects \
                    its parts or nets, a double click on a block shows it on its sheet. With the pointer on the \
                    diagram the arrows go from block to block, Enter opens one, Escape closes it, and F shows the \
                    whole diagram."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl BlocksView {
    fn show(
        &mut self,
        ui: &mut Ui,
        focus: &Focus,
        (scope, filter): (&Scope, &BlocksFilter),
        diagrams: &Arc<Vec<BlockDiagram>>,
        out: &mut Vec<Request>,
    ) {
        if diagrams.iter().all(|d| d.blocks.is_empty()) {
            self.canvas.forget();
            let _nothing_to_click = EmptyState::new("No blocks")
                .text("The boards in scope have no sheet, IC or connector. The panel lists the parts and why.")
                .show(ui);
            return;
        }
        if let Some(wanted) = self.canvas.show(ui, focus, (diagrams, filter), out) {
            panel::ask(scope, wanted, out);
        }
        let Doors { opens, closes } = Doors::of(self.canvas.picked(), diagrams, filter);
        for (name, icon, wanted) in [
            ("Open block", ph::FOLDER_OPEN, opens),
            ("Close block", ph::FOLDER, closes),
        ] {
            let off = wanted.as_ref().err().copied();
            if puck::offer(ui, (name, icon), off)
                && let Ok(wanted) = wanted
            {
                panel::ask(scope, wanted, out);
            }
        }
    }

    /// The buttons that open the marked block into what it holds, and close it or the one it is in; the same for a
    /// sheet and its box
    fn open_and_close(
        &self,
        ui: &mut Ui,
        (scope, filter): (&Scope, &BlocksFilter),
        diagrams: &[BlockDiagram],
        out: &mut Vec<Request>,
    ) {
        let Doors { opens, closes } = Doors::of(self.canvas.picked(), diagrams, filter);
        let open = "Show in place what the block or the sheet holds";
        let close = "Show the open block or the sheet as one box again";
        for (label, key, help, wanted) in [
            ("Open block", "Enter", open, opens),
            ("Close block", "Esc", close, closes),
        ] {
            let button = ActionButton::new(label, help)
                .key(key)
                .disabled_because(wanted.as_ref().err().copied());
            if ui.add(button).clicked()
                && let Ok(wanted) = wanted
            {
                panel::ask(scope, wanted, out);
            }
        }
    }

    fn save_button(&self, ui: &mut Ui, session: &Session, diagrams: &[BlockDiagram]) {
        let missing = (!self.canvas.is_drawn()).then_some("There is no diagram yet");
        let button = ActionButton::new(
            "Save SVG…",
            "Save the diagram to a file, with its open blocks and folded sheets",
        )
        .disabled_because(missing);
        if ui.add(button).clicked()
            && let Some(svg) = self.canvas.to_svg()
        {
            let name = diagrams.first().map_or("design", |d| d.project.as_str());
            let title = "Save the block diagram";
            export::save(session, title, format!("{name} blocks.svg"), svg);
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Blocks",
    group_path: "",
    tags: &["block", "diagram", "harness", "overview", "interface"],
    spawn_fn: || Box::<BlocksView>::default(),
});
