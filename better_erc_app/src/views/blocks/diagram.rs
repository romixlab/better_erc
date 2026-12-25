//! The block diagram on its canvas: selection, hover, a double click. What it draws is in `erc_diagram`.

use crate::pages::Page;
use crate::session::{Focus, Request};
use crate::views::trace::is_double;
use better_erc::workspace::query::{BlockDiagram, BlockId};
use better_erc::workspace::{ItemRef, ProjectName};
use egui::{Ui, Vec2};
use erc_diagram::{BlockPicture, Meaning, Shown};
use std::collections::BTreeSet;
use std::sync::Arc;
use ve_diagram::{DiagramView, Item, NodeId};
use ve_theme::Tokens;

/// What the canvas keeps between frames
#[derive(Default)]
pub(super) struct Canvas {
    view: Option<DiagramView>,
    drawn: Option<Drawn>,
    /// The selection the canvas shows
    selection: Arc<BTreeSet<ItemRef>>,
    /// The node clicked last, for a double click
    clicked: Option<NodeId>,
    /// The block clicked last: the one the toolbar opens and closes
    picked: Option<(ProjectName, BlockId)>,
}

/// The picture of an answer, made again only when that, what is shown of it or the theme changes
struct Drawn {
    of: Arc<Vec<BlockDiagram>>,
    shown: Shown,
    is_dark: bool,
    picture: BlockPicture,
}

impl Canvas {
    /// The block clicked last, with its diagram, while there is one
    pub(super) fn picked<'a>(
        &self,
        diagrams: &'a [BlockDiagram],
    ) -> Option<(&'a BlockDiagram, &'a BlockId)> {
        let (project, id) = self.picked.as_ref()?;
        let diagram = diagrams.iter().find(|d| d.project == *project)?;
        Some((diagram, &diagram.block(id)?.id))
    }

    /// Whether there is a picture to save
    pub(super) fn is_drawn(&self) -> bool {
        self.drawn.is_some()
    }

    /// The diagram as an SVG document, as it is shown; `None` before the first frame
    pub(super) fn to_svg(&self) -> Option<String> {
        self.view.as_ref().and_then(DiagramView::to_svg)
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        focus: &Focus,
        (diagrams, shown): (&Arc<Vec<BlockDiagram>>, &Shown),
        out: &mut Vec<Request>,
    ) {
        let is_dark = ui.visuals().dark_mode;
        let is_same =
            |d: &Drawn| Arc::ptr_eq(&d.of, diagrams) && d.shown == *shown && d.is_dark == is_dark;
        if !self.drawn.as_ref().is_some_and(is_same) {
            self.drawn = Some(Drawn {
                of: diagrams.clone(),
                shown: shown.clone(),
                is_dark,
                picture: BlockPicture::new(diagrams, shown, &Tokens::of_ui(ui)),
            });
        }
        let Some(Drawn { picture, .. }) = &self.drawn else {
            return;
        };
        let view = self.view.get_or_insert_with(|| {
            DiagramView::new("block diagram")
                .title("Block diagram")
                .min_size(Vec2::splat(100.0))
        });
        if self.selection != focus.selection {
            self.selection = focus.selection.clone();
            view.select(picture.find(|items| focus.selects(items)));
        }
        if let Some(lit) = picture.find(|items| focus.hovers(items)) {
            view.highlight(lit);
        }
        let response = view.show(ui, &picture.diagram);
        if let Some(item) = &response.hovered {
            out.push(Request::Hover(picture.items(item).to_vec()));
        }
        let Some(item) = &response.clicked else {
            return;
        };
        if let Some(Meaning::Block(project, id)) = picture.meaning(item) {
            self.picked = Some((project.clone(), id.clone()));
        }
        let items = picture.items(item).to_vec();
        let opens_sheet =
            matches!(item, Item::Node(node) if is_double(ui, &mut self.clicked, node));
        if opens_sheet {
            out.push(Request::Select(items));
            out.push(Request::ShowPage(Page::Sheets));
        } else if ui.input(|i| i.modifiers.command) {
            out.push(Request::Toggle(items));
        } else {
            out.push(Request::Select(items));
        }
    }
}
