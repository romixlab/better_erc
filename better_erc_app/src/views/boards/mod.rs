//! The boards of a system and how they plug into each other. `query.rs` asks and says why two pins clash,
//! `diagram.rs` draws the boards, `pins.rs` the pins of the link that is open, `panel.rs` lists the boards and `link.rs`
//! links another open project.

mod diagram;
mod link;
pub(crate) mod panel;
mod pins;
mod query;

pub use panel::BoardsFilter;
pub use query::BoardsQuery;

use crate::draw::{self, Filtered, Follow};
use crate::session::{Focus, Request, Session, ViewScope};
use better_erc::workspace::ItemRef;
use diagram::Canvas;
use query::{Boards, Link};
use std::sync::Arc;
use ve_app::prelude::*;
use ve_theme::{EmptyState, UiExt};

/// What the answer is called in the texts of the empty and loading states
const WHAT: &str = "boards";
const PINS_HEIGHT: f32 = 340.0;
const PINS_HEIGHT_MIN: f32 = 120.0;
/// What the pins leave of the view to the diagram
const DIAGRAM_HEIGHT_MIN: f32 = 140.0;
const HOW_TO_LINK: &str = "In berc.toml, [internals.sensor] with schematic = \"sensor.kicad_sch\" adds a board, and \
                           [parts.J1] with internals = \"sensor:J2\" plugs J1 into its J2. The \
                           page's panel writes both for a design that is open too.";

/// The boards of the scope, their links and the pins of one link
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BoardsView {
    scope: ViewScope,
    /// A connector of the link whose pins show; `None` until the person picks one
    open: Option<ItemRef>,
    /// Which way that link is plugged
    way: usize,
    #[serde(skip)]
    canvas: Canvas,
    /// The board that was brought out in the last frame; `None` before the first one
    #[serde(skip)]
    picked: Option<Option<ItemRef>>,
    #[serde(skip)]
    follow_link: Follow,
    #[serde(skip)]
    follow_pin: Follow,
}

#[typetag::serde(name = "boards")]
impl Widget for BoardsView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Boards"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let boards = session.ask(&scope, &BoardsQuery);

        let filter = session.filters(&scope).boards;
        let page = Filtered {
            scope: &scope,
            current: filter.as_ref(),
        };

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                draw::scope_picker(ui, &mut self.scope, &session);
                page.chip(ui, &mut out);
                if let Some(b) = &boards.value {
                    let count = |n: usize, one: &str| match n {
                        1 => format!("1 {one}"),
                        n => format!("{n} {one}s"),
                    };
                    let (nodes, links) = (b.boards.len(), b.links.len());
                    ui.muted_label(format!(
                        "{}, {}",
                        count(nodes, "board"),
                        count(links, "link")
                    ))
                    .on_hover_text("The boards in scope and those linked to them");
                    if let Some(why) = page.current.and_then(|f| not_near(b, f)) {
                        ui.muted_label(why);
                    }
                }
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &boards),
                &mut out,
                |ui, boards, out| self.boards(ui, (&focus, id, page), boards, out),
            );
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The boards that are plugged together, the pins that meet in each link, and which of them clash or \
                    mismatch, also when a plug is turned."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl BoardsView {
    fn boards(
        &mut self,
        ui: &mut Ui,
        (focus, id, page): (&Focus, Id, Filtered<'_, BoardsFilter>),
        boards: &Arc<Boards>,
        out: &mut Vec<Request>,
    ) {
        if boards.links.is_empty() {
            let _nothing_to_click = EmptyState::new("No linked boards")
                .text(HOW_TO_LINK)
                .show(ui);
            return;
        }
        let picked = page.current.map(|f| &f.0.item);
        self.follow_picked(boards, picked);
        let is_selected = |l: &&Link| focus.selection.iter().any(|i| l.has(i));
        let selected = || boards.links.iter().position(|l| is_selected(&l));
        if let Some(link) = self.follow_link.row(focus, selected) {
            self.open(&boards.links[link]);
        }
        let Some(link) = self.link(boards, picked) else {
            return;
        };
        let height_max = (ui.available_height() - DIAGRAM_HEIGHT_MIN).max(PINS_HEIGHT_MIN);
        egui::Panel::bottom(id.with("pins"))
            .resizable(true)
            .default_size(PINS_HEIGHT)
            .size_range(PINS_HEIGHT_MIN..=height_max)
            .show(ui, |ui| {
                let way = self.way.min(link.ways.len() - 1);
                if let Some(wanted) = pins::head(ui, link, way) {
                    self.way = wanted;
                }
                pins::table(ui, focus, (&link.ways[way], &mut self.follow_pin), out);
            });
        if let Some(clicked) = self
            .canvas
            .show(ui, focus, (boards, Some(link), picked), out)
        {
            self.open(&boards.links[clicked]);
        }
    }

    /// Shows the pins of a link of `picked` when that is another board than before. A dimmed link that is clicked
    /// after it stays open.
    fn follow_picked(&mut self, boards: &Boards, picked: Option<&ItemRef>) {
        let before = self.picked.replace(picked.cloned());
        let Some(picked) = picked else { return };
        if before.is_none_or(|before| before.as_ref() == Some(picked)) {
            return;
        }
        let has_link = boards.links.iter().any(|l| l.is_of(picked));
        let is_open = self.link(boards, None).is_some_and(|l| l.is_of(picked));
        if has_link && !is_open {
            self.open = None;
            self.way = 0;
        }
    }

    /// The link that is open
    fn link<'a>(&self, boards: &'a Boards, picked: Option<&ItemRef>) -> Option<&'a Link> {
        let open = self.open.as_ref();
        let link = open.and_then(|part| boards.links.iter().find(|l| l.has(part)));
        link.or_else(|| boards.first(picked))
    }

    /// Shows the pins of `link`, as drawn unless it is the one that shows
    fn open(&mut self, link: &Link) {
        if !self.open.as_ref().is_some_and(|part| link.has(part)) {
            self.way = 0;
        }
        self.open = link.parts().next().cloned();
    }
}

/// Why nothing or only the board itself is brought out
fn not_near(boards: &Boards, filter: &BoardsFilter) -> Option<String> {
    let BoardsFilter(picked) = filter;
    if !boards.has(&picked.item) {
        return Some(format!("{} is not among these boards", picked.name));
    }
    let has_link = boards.links.iter().any(|l| l.is_of(&picked.item));
    (!has_link).then(|| format!("Nothing is plugged into {}", picked.name))
}

inventory::submit!(WidgetInfo {
    base_title: "Boards",
    group_path: "",
    tags: &["board", "link", "connector", "plug", "mate", "clash"],
    spawn_fn: || Box::<BoardsView>::default(),
});
