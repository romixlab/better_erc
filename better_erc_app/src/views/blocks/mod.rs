//! The whole design as black boxes with the harnesses between them (VIEW-9, VIEW-61). `query.rs` has what is asked,
//! `diagram.rs` the canvas, `panel.rs` the page's panel with the level and what is shown. The boxes and lines
//! themselves are drawn by the crate `erc_diagram`.

mod diagram;
pub(crate) mod panel;
mod query;

pub use panel::BlocksFilter;
pub use query::BlocksQuery;

use crate::draw::{self, Filtered};
use crate::session::{Focus, Request, Session, ViewScope};
use crate::views::power::export;
use better_erc::workspace::Scope;
use better_erc::workspace::query::BlockDiagram;
use diagram::Canvas;
use std::sync::Arc;
use ve_app::prelude::*;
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
                |ui, diagrams, out| self.show(ui, (&focus, &filter), diagrams, out),
            );
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The open designs as blocks with the harnesses between them. A click on a block or a line selects \
                    its parts or nets, a double click on a block shows it on its sheet."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl BlocksView {
    fn show(
        &mut self,
        ui: &mut Ui,
        (focus, filter): (&Focus, &BlocksFilter),
        diagrams: &Arc<Vec<BlockDiagram>>,
        out: &mut Vec<Request>,
    ) {
        if diagrams.iter().all(|d| d.blocks.is_empty()) {
            let _nothing_to_click = EmptyState::new("No blocks")
                .text("The boards in scope have no sheet, IC or connector. The panel lists the parts and why.")
                .show(ui);
            return;
        }
        self.canvas.show(ui, focus, (diagrams, &filter.shown), out);
    }

    /// The buttons that open the block clicked last into what it holds, and close it or the one it is in
    fn open_and_close(
        &self,
        ui: &mut Ui,
        (scope, filter): (&Scope, &BlocksFilter),
        diagrams: &[BlockDiagram],
        out: &mut Vec<Request>,
    ) {
        let picked = self.canvas.picked(diagrams);
        let block = picked.and_then(|(diagram, id)| diagram.block(id));
        let opens = block.filter(|b| b.can_open && !b.is_open).map(|b| &b.id);
        let closes = block.and_then(|b| match b.is_open {
            true => Some(&b.id),
            false => b.parent.as_ref(),
        });
        // What the level itself opens does not close
        let closes = closes.filter(|id| filter.open.contains(*id));
        let why_not_open = match block {
            None => "Click a block first",
            Some(b) if b.is_open => "The block is open",
            Some(_) => "The block holds nothing more",
        };
        let why_not_closed = match block {
            None => "Click an open block or one inside it first",
            Some(_) => "The block is in no block that was opened",
        };
        let open = ActionButton::new("Open block", "Show in place what the block holds")
            .disabled_because(opens.is_none().then_some(why_not_open));
        if ui.add(open).clicked()
            && let Some(id) = opens
        {
            let mut wanted = filter.clone();
            wanted.open.insert(id.clone());
            panel::ask(scope, wanted, out);
        }
        let close = ActionButton::new("Close block", "Show the open block as one box again")
            .disabled_because(closes.is_none().then_some(why_not_closed));
        if ui.add(close).clicked()
            && let Some(id) = closes
        {
            let mut wanted = filter.clone();
            wanted.open.remove(id);
            panel::ask(scope, wanted, out);
        }
    }

    fn save_button(&self, ui: &mut Ui, session: &Session, diagrams: &[BlockDiagram]) {
        let missing = (!self.canvas.is_drawn()).then_some("There is no diagram yet");
        let button = ActionButton::new("Save SVG…", "Save the diagram as it is shown to a file")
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
