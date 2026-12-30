//! The block diagram on its canvas: what is selected and what stands out around it, hover, a double click, the keys.
//! What it draws is in `erc_diagram`.

use super::doors::Doors;
use super::keys::{self, Step};
use super::{BlocksFilter, minor};
use crate::draw::{self, BoardInks};
use crate::pages::Page;
use crate::session::{Focus, Request};
use crate::views::SheetsFilter;
use better_erc::workspace::query::BlockDiagram;
use better_erc::workspace::{ItemRef, Scope};
use egui::{Rect, Ui, Vec2};
use erc_diagram::{BlockPicture, Mark, Meaning, Reach, Shown, Standout};
use std::collections::BTreeSet;
use std::sync::Arc;
use ve_diagram::{Camera, DiagramResponse, DiagramView, Item, NodeId, Picture, Style};
use ve_theme::Tokens;

/// The zoom from which the rows of a block are read without effort
const READABLE_ZOOM: f32 = 0.7;

/// What the canvas keeps between frames
#[derive(Default)]
pub(super) struct Canvas {
    view: Option<DiagramView>,
    drawn: Option<Drawn>,
    /// What was clicked or gone to last: it stays marked while its items are selected, also in a new picture
    chosen: Option<Meaning>,
    /// The selection the canvas shows, and [`Focus::selected`] of it
    selection: (u64, Arc<BTreeSet<ItemRef>>),
    /// How the canvas itself made the selection that comes with the next frame
    own: Option<Own>,
    /// Whether to bring the mark into view, and the least zoom for it
    go_to: Option<f32>,
    /// The item clicked last, for a double click
    clicked: Option<Item>,
    /// Whether the pointer was on an item of the canvas in the last frame: that one is lit already
    is_pointed: bool,
}

/// What on the canvas made a selection
#[derive(Clone, Copy)]
enum Own {
    /// It is under the pointer
    Click,
    /// It can be out of sight
    Key,
}

/// The picture of an answer, made again only when that, what is shown of it, the theme or the colours of the boards
/// change
struct Drawn {
    of: Arc<Vec<BlockDiagram>>,
    shown: Shown,
    is_dark: bool,
    inks: BoardInks,
    tokens: Arc<Tokens>,
    picture: BlockPicture,
    /// What is selected of it, and the picture with that standing out
    marked: Option<(Mark, Standout)>,
}

impl Canvas {
    /// The block, sheet or harness that is marked
    pub(super) fn picked(&self) -> Option<&Meaning> {
        let drawn = self.drawn.as_ref()?;
        let (mark, _) = drawn.marked.as_ref()?;
        drawn.picture.meaning_of(mark)
    }

    /// Drops the picture and what is marked of it, when there is nothing to draw
    pub(super) fn forget(&mut self) {
        self.drawn = None;
        self.chosen = None;
        self.clicked = None;
    }

    /// Whether there is a picture to save
    pub(super) fn is_drawn(&self) -> bool {
        self.drawn.is_some()
    }

    /// The diagram as an SVG document, with its folds and nothing selected; `None` before the first frame
    pub(super) fn to_svg(&self) -> Option<String> {
        let drawn = self.drawn.as_ref()?;
        let layout = self.view.as_ref()?.layout()?;
        let diagram = &drawn.picture.diagram;
        let picture = Picture::new(diagram, layout, &Style::default(), &drawn.tokens);
        Some(picture.to_svg())
    }

    /// Draws the diagram and takes the input; the filter of the page when a key changes it
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        focus: &Focus,
        (diagrams, filter): (&Arc<Vec<BlockDiagram>>, &BlocksFilter),
        out: &mut Vec<Request>,
    ) -> Option<BlocksFilter> {
        self.draw(ui, diagrams, &filter.shown, focus);
        let step = keys::pressed(ui, ui.available_rect_before_wrap());
        let wanted = step.and_then(|step| self.step(step, (diagrams.as_slice(), filter), out));

        let drawn = self.drawn.as_ref()?;
        let picture = &drawn.picture;
        let view = self.view.get_or_insert_with(|| {
            DiagramView::new("block diagram")
                .title("Block diagram")
                .min_size(Vec2::splat(100.0))
        });
        let (mark, around) = match &drawn.marked {
            Some((mark, around)) => (Some(mark), Some(around)),
            None => (None, None),
        };
        view.select(match mark {
            Some(Mark::Item(item)) => Some(item.clone()),
            Some(Mark::Minor(_)) | None => None,
        });
        if !self.is_pointed
            && let Some(lit) = picture.find(|items| focus.hovers(items))
        {
            view.highlight(lit);
        }
        let response = view.show(ui, around.map_or(&picture.diagram, |a| &a.diagram));
        self.is_pointed = response.hovered.is_some();
        let area = response.response.rect;

        // The lines of the selection, and those of what the pointer rests on
        let selected = around.map_or(&[][..], |a| a.minor.as_slice());
        let pointed = response.hovered.as_ref();
        let pointed = pointed.map_or_else(Vec::new, |item| picture.minor_at(item));
        let is_new = |r: &Reach| selected.iter().all(|s| s.minor != r.minor);
        let fading = view.dimming();
        let pointed = pointed.into_iter().filter(is_new).map(|r| (r, fading));
        let reaches = selected.iter().map(|r| (*r, 1.0)).chain(pointed);
        let strands = minor::strands(picture, view, area, reaches);
        let marked = match mark {
            Some(Mark::Minor(at)) => Some(*at),
            Some(Mark::Item(_)) | None => None,
        };
        let painter = ui.painter_at(area);
        minor::paint(&painter, &drawn.tokens, picture.minor(), &strands, marked);

        if let Some(least) = self.go_to.take()
            && let Some(mark) = mark
            && let Some(target) = place(view, picture, mark)
        {
            bring(view, area, target, least);
            ui.ctx().request_repaint();
        }
        // The strands are drawn already, with the camera of this frame
        crate::puck::move_diagram(ui, &response.response, view);
        let on_line = line_under(&response, &strands);
        self.pointer(ui, &response, on_line, out);
        wanted
    }

    /// Makes the picture and its mark again when what they show has changed
    fn draw(&mut self, ui: &Ui, diagrams: &Arc<Vec<BlockDiagram>>, shown: &Shown, focus: &Focus) {
        let is_dark = ui.visuals().dark_mode;
        let inks = BoardInks::of(ui);
        let is_same = |d: &Drawn| {
            Arc::ptr_eq(&d.of, diagrams)
                && d.shown == *shown
                && d.is_dark == is_dark
                && d.inks == inks
        };
        let mut is_new = false;
        if !self.drawn.as_ref().is_some_and(is_same) {
            is_new = true;
            let tokens = Tokens::of_ui(ui);
            self.drawn = Some(Drawn {
                of: diagrams.clone(),
                shown: shown.clone(),
                is_dark,
                picture: BlockPicture::with_boards(diagrams, shown, &tokens, &|b| inks.text(b)),
                inks,
                tokens,
                marked: None,
            });
        }
        if self.selection.0 != focus.selected {
            self.go_to = match self.own.take() {
                None => Some(READABLE_ZOOM),
                Some(Own::Key) => Some(0.0),
                Some(Own::Click) => None,
            };
        }
        let selection = (focus.selected, focus.selection.clone());
        if (is_new || self.selection != selection)
            && let Some(drawn) = &mut self.drawn
        {
            let picture = &drawn.picture;
            let mark = picture.marked(self.chosen.as_ref(), &focus.selection);
            drawn.marked = mark.map(|mark| {
                let around = picture.around(&mark, &focus.selection);
                (mark, around)
            });
        }
        self.selection = selection;
    }

    /// Does what a key asks for; the filter it leads to
    fn step(
        &mut self,
        step: Step,
        (diagrams, filter): (&[BlockDiagram], &BlocksFilter),
        out: &mut Vec<Request>,
    ) -> Option<BlocksFilter> {
        let doors = || Doors::of(self.picked(), diagrams, filter);
        match step {
            Step::Open => return doors().opens.ok(),
            Step::Close => {
                let closed = doors().closes.ok();
                if closed.is_none() && !self.selection.1.is_empty() {
                    self.select(None, Vec::new(), Own::Key, out);
                }
                return closed;
            }
            Step::Fit => {
                if let Some(view) = &mut self.view {
                    view.fit();
                }
            }
            Step::To(toward) => {
                let node = Item::Node(self.next(toward)?);
                let picture = &self.drawn.as_ref()?.picture;
                let items = picture.items(&node).to_vec();
                let meaning = picture.meaning(&node).cloned();
                self.select(meaning, items, Own::Key, out);
            }
        }
        None
    }

    /// The box an arrow goes to: from the marked one, else the one nearest to the middle of the view
    fn next(&self, toward: Vec2) -> Option<NodeId> {
        let (view, drawn) = (self.view.as_ref()?, self.drawn.as_ref()?);
        let nodes = view.layout()?.nodes();
        let here = drawn.marked.as_ref();
        let here = here.and_then(|(mark, _)| place(view, &drawn.picture, mark));
        let node = match here {
            Some(here) => keys::next(nodes, here.center(), toward),
            None => keys::nearest(nodes, view.camera().center),
        };
        node.cloned()
    }

    fn select(
        &mut self,
        chosen: Option<Meaning>,
        items: Vec<ItemRef>,
        own: Own,
        out: &mut Vec<Request>,
    ) {
        self.chosen = chosen;
        self.own = Some(own);
        out.push(Request::Select(items));
    }

    /// What the pointer did, on an item of the diagram or on a line of little weight
    fn pointer(
        &mut self,
        ui: &Ui,
        response: &DiagramResponse,
        on_line: Option<usize>,
        out: &mut Vec<Request>,
    ) {
        let Some(drawn) = &self.drawn else {
            return;
        };
        let picture = &drawn.picture;
        if let Some(at) = on_line {
            let canvas = response.response.clone();
            canvas.on_hover_text_at_pointer(&*picture.minor()[at].tooltip);
        }
        if let Some(mark) = mark_at(response.hovered.as_ref(), on_line) {
            out.push(Request::Hover(picture.items_of(&mark).to_vec()));
        }
        if response.clicked.is_none() && !response.response.clicked() {
            return;
        }
        let Some(mark) = mark_at(response.clicked.as_ref(), on_line) else {
            // Beside everything
            self.clicked = None;
            if !self.selection.1.is_empty() {
                self.select(None, Vec::new(), Own::Click, out);
            }
            return;
        };
        let items = picture.items_of(&mark).to_vec();
        let meaning = picture.meaning_of(&mark).cloned();
        let sheet = meaning.as_ref().and_then(|m| sheet_of(m, &drawn.of));
        let is_line = matches!(mark, Mark::Minor(_));
        let clicked = response.clicked.clone().filter(|_| !is_line);
        if draw::is_double(ui, &mut self.clicked, clicked)
            && !matches!(meaning, None | Some(Meaning::Harnesses(..)))
        {
            out.extend(sheet);
            self.select(meaning, items, Own::Click, out);
            out.push(Request::ShowPage(Page::Sheets));
        } else if ui.input(|i| i.modifiers.command) {
            self.chosen = meaning;
            self.own = Some(Own::Click);
            out.push(Request::Toggle(items));
        } else {
            self.select(meaning, items, Own::Click, out);
        }
    }
}

/// What the pointer or a key is at: a box or a line of the diagram, also one that a key pressed away from the pointer,
/// else the line of little weight under the pointer, else the frame
fn mark_at(item: Option<&Item>, on_line: Option<usize>) -> Option<Mark> {
    let item = item.cloned().map(Mark::Item);
    match item {
        Some(Mark::Item(Item::Node(_) | Item::Edge(_))) => item,
        _ => on_line.map(Mark::Minor).or(item),
    }
}

/// The line of little weight under the pointer, unless a box or a line of the diagram is
fn line_under(response: &DiagramResponse, strands: &[minor::Strand]) -> Option<usize> {
    if matches!(response.hovered, Some(Item::Node(_) | Item::Edge(_))) {
        return None;
    }
    minor::hit(strands, response.response.hover_pos()?)
}

/// Opens the Sheets page on the sheet of a block; `None` for one without a sheet of its own, whose parts say it
fn sheet_of(meaning: &Meaning, diagrams: &[BlockDiagram]) -> Option<Request> {
    let (project, sheet) = match meaning {
        Meaning::Sheet(project, sheet) => (project, sheet),
        Meaning::Block(project, id) => {
            let diagram = diagrams.iter().find(|d| d.project == *project)?;
            (project, &diagram.block(id)?.sheet.as_ref()?.item)
        }
        Meaning::Harnesses(..) => return None,
    };
    let filter = SheetsFilter(sheet.clone());
    Some(Request::Filter(
        Scope::System(project.clone()),
        filter.into(),
    ))
}

/// Where a mark is in the layout: its box, or both boxes of a line
fn place(view: &DiagramView, picture: &BlockPicture, mark: &Mark) -> Option<Rect> {
    let layout = view.layout()?;
    let node = |id: &NodeId| layout.nodes().find(|(n, _)| *n == id).map(|n| n.1);
    let both = |a: &NodeId, b: &NodeId| Some(node(a)?.union(node(b)?));
    match mark {
        Mark::Item(Item::Node(id)) => node(id),
        Mark::Item(Item::Frame(id)) => layout.frames().find(|(f, _)| *f == id).map(|f| f.1),
        Mark::Item(Item::Edge(id)) => both(&id.from.node, &id.to.node),
        Mark::Minor(at) => {
            let line = picture.minor().get(*at)?;
            both(&line.from, &line.to)
        }
    }
}

/// Moves the camera to `target` unless all of it is in sight at `least` zoom or more; no closer than it fits
fn bring(view: &mut DiagramView, area: Rect, target: Rect, least: f32) {
    let camera = view.camera();
    let at = |p| camera.to_layout(area, p);
    let sight = Rect::from_min_max(at(area.min), at(area.max));
    if camera.zoom >= least && sight.contains_rect(target) {
        return;
    }
    let fitting = Camera::fitting(target, area.size()).zoom;
    view.set_camera(Camera {
        center: target.center(),
        zoom: camera.zoom.max(least).min(fitting),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_that_a_key_pressed_goes_before_the_line_under_the_pointer() {
        let node = Item::Node(NodeId::from("a box"));
        let frame = Item::Frame("a frame".into());
        let of = |item: &Item, line| mark_at(Some(item), line);
        assert_eq!(of(&node, Some(3)), Some(Mark::Item(node.clone())));
        assert_eq!(of(&frame, Some(3)), Some(Mark::Minor(3)));
        assert_eq!(of(&frame, None), Some(Mark::Item(frame.clone())));
        assert_eq!(mark_at(None, Some(3)), Some(Mark::Minor(3)));
        assert_eq!(mark_at(None, None), None);
    }
}
