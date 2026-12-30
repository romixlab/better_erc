//! What powers what: sources, converters and switches, rails and loads of the open designs as a diagram, in the
//! state now. `query.rs` has what is asked, `diagram.rs` what is drawn for it, `list.rs` the rails beside it.

mod backfeed;
pub(in crate::views) mod diagram;
pub(in crate::views) mod export;
mod list;
pub(crate) mod panel;
pub(in crate::views) mod query;
pub(in crate::views) mod switch;

pub use panel::PowerFilter;

use crate::draw::{self, BoardInks, Filtered};
use crate::session::{Focus, Request, Session, StateChange, ViewScope};
use crate::views::states::words;
use better_erc::workspace::states::ALL_ON;
use diagram::Picture;
use egui::Vec2;
use query::{PowerMap, PowerQuery};
use std::collections::BTreeSet;
use std::sync::Arc;
use switch::Menu;
use ve_app::prelude::*;
use ve_dash::Message;
use ve_diagram::{Camera, DiagramView, Item};
use ve_theme::{ActionButton, EmptyState, Tone, UiExt};

/// What the answer is called in the texts of the empty and loading states
const WHAT: &str = "supplies";
/// Room for a rail's name, its feed, its voltage and its switch
const LIST_WIDTH: f32 = 390.0;
/// The least zoom at which the texts of a node read well
const READABLE_ZOOM: f32 = 1.0;

/// The supplies of the scope's boards
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerView {
    scope: ViewScope,
    /// The nodes folded where they start open, and the other way round
    turned: BTreeSet<String>,
    #[serde(skip)]
    canvas: Canvas,
}

/// What the view keeps between frames
#[derive(Default)]
struct Canvas {
    view: Option<DiagramView>,
    drawn: Option<Drawn>,
    menu: Menu,
    /// The selection the canvas shows
    selection: Arc<BTreeSet<better_erc::workspace::ItemRef>>,
    /// The rail of the page's filter the view went to last
    rail: Option<PowerFilter>,
    /// What the view selected for it
    followed: BTreeSet<better_erc::workspace::ItemRef>,
    /// The history brought the filter: it has a selection of its own
    is_return: bool,
}

/// The picture of an answer, made again only when that or a fold changes
struct Drawn {
    of: Arc<Vec<PowerMap>>,
    turned: BTreeSet<String>,
    inks: BoardInks,
    picture: Picture,
}

#[typetag::serde(name = "power")]
impl Widget for PowerView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Power"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let power = session.ask(&scope, &PowerQuery);

        let filter = session.filters(&scope).power;
        let page = Filtered {
            scope: &scope,
            current: filter.as_ref(),
        };

        self.canvas.is_return |= focus.is_return;
        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                draw::scope_picker(ui, &mut self.scope, &session);
                page.chip(ui, &mut out);
                if let Some(maps) = &power.value {
                    states_shown(ui, maps, &mut out);
                    backfeeds_shown(ui, maps);
                }
                self.canvas.save_button(ui, &session);
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &power),
                &mut out,
                |ui, maps, out| self.show(ui, &session, (&focus, page), maps, out),
            );
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "What powers what in the open designs: sources on the left, then converters, switches, rails and \
                    loads. A click on a switch in a wire turns that switch and keeps the others."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl PowerView {
    fn show(
        &mut self,
        ui: &mut Ui,
        session: &Session,
        (focus, page): (&Focus, Filtered<'_, PowerFilter>),
        maps: &Arc<Vec<PowerMap>>,
        out: &mut Vec<Request>,
    ) {
        if maps.iter().all(|m| m.rails.is_empty()) {
            let _nothing_to_click = EmptyState::new("No supplies")
                .text("No connector, battery, converter or named rail was found on the boards in scope.")
                .show(ui);
            return;
        }
        let picked = egui::Panel::right("rails")
            .resizable(true)
            .default_size(LIST_WIDTH)
            .show(ui, |ui| {
                list::rails(ui, maps, focus, &mut self.canvas.menu, out)
            })
            .inner;
        self.canvas
            .show(ui, (session, focus), maps, &mut self.turned, out);
        if let Some(item) = picked {
            self.canvas.go_to(&item);
        }
        self.canvas.follow(page.current, (focus, maps), out);
        self.canvas.menu.show(ui, maps, out);
    }
}

impl Canvas {
    fn show(
        &mut self,
        ui: &mut Ui,
        (session, focus): (&Session, &Focus),
        maps: &Arc<Vec<PowerMap>>,
        turned: &mut BTreeSet<String>,
        out: &mut Vec<Request>,
    ) {
        let inks = BoardInks::of(ui);
        let is_same =
            |d: &Drawn| Arc::ptr_eq(&d.of, maps) && d.turned == *turned && d.inks == inks;
        if !self.drawn.as_ref().is_some_and(is_same) {
            self.drawn = Some(Drawn {
                of: maps.clone(),
                turned: turned.clone(),
                picture: Picture::new(maps, turned, &inks),
                inks,
            });
        }
        let Some(Drawn { picture, .. }) = &self.drawn else {
            return;
        };
        let view = self.view.get_or_insert_with(|| {
            DiagramView::new("power diagram")
                .title("Power diagram")
                .min_size(Vec2::splat(100.0))
        });
        if self.selection != focus.selection {
            self.selection = focus.selection.clone();
            view.select(picture.find(|items| focus.selects(items)));
        }
        if let Some(lit) = picture.find(|items| focus.hovers(items)) {
            view.highlight(lit);
        }
        view.set_style(picture.style);
        let shown = view.show(ui, &picture.diagram);
        crate::puck::move_diagram(ui, &shown.response, view);
        if let Some(item) = &shown.hovered {
            out.push(Request::Hover(picture.items(item).to_vec()));
        }
        if let Some(item) = &shown.clicked {
            let items = picture.items(item).to_vec();
            let adds = ui.input(|i| i.modifiers.command);
            out.push(if adds {
                Request::Toggle(items)
            } else {
                Request::Select(items)
            });
        }
        if let Some(node) = &shown.fold_clicked {
            let id = node.to_string();
            if !turned.remove(&id) {
                turned.insert(id);
            }
        }
        if let Some((edge, _)) = &shown.switch_wanted
            && let Some(asked) = picture.switches.get(edge)
        {
            let at = ui.input(|i| i.pointer.interact_pos());
            let at = at.unwrap_or(shown.response.rect.center());
            if let Some(refusal) = self.menu.ask((asked, maps.as_slice()), at, out) {
                session.say(Message::new(Tone::Warn, refusal));
            }
        }
    }

    /// Selects the rail of the page's filter and brings it into sight, once for each new filter. A rail that is let go
    /// leaves the selection, unless something else was selected since.
    fn follow(
        &mut self,
        wanted: Option<&PowerFilter>,
        (focus, maps): (&Focus, &[PowerMap]),
        out: &mut Vec<Request>,
    ) {
        let is_laid_out = self.view.as_ref().is_some_and(|v| v.layout().is_some());
        if self.rail.as_ref() == wanted {
            self.is_return = false;
            return;
        }
        if !is_laid_out {
            return;
        }
        let is_return = std::mem::take(&mut self.is_return);
        let mut select = |items| {
            if !is_return {
                out.push(Request::Follow(Box::new(Request::Select(items))));
            }
        };
        self.rail = wanted.cloned();
        let mut rails = maps.iter().flat_map(|m| &m.rails);
        let rail = wanted.and_then(|w| rails.find(|r| r.members.contains(&w.0.item)));
        let followed = std::mem::take(&mut self.followed);
        if let Some(rail) = rail {
            self.followed = rail.members.iter().cloned().collect();
            select(rail.members.clone());
            self.go_to(&Picture::rail_node(rail));
        } else if !followed.is_empty() && *focus.selection == followed {
            select(Vec::new());
        }
    }

    /// Brings a node into the middle, large enough to read
    fn go_to(&mut self, item: &Item) {
        let (Some(view), Item::Node(node)) = (&mut self.view, item) else {
            return;
        };
        let nodes = view.layout().into_iter().flat_map(|l| l.nodes());
        let place = nodes.into_iter().find(|(id, _)| *id == node).map(|n| n.1);
        if let Some(rect) = place {
            let zoom = view.camera().zoom;
            // The whole diagram is in sight already, and readable
            if view.is_following() && zoom >= READABLE_ZOOM {
                return;
            }
            view.set_camera(Camera {
                center: rect.center(),
                zoom: zoom.max(READABLE_ZOOM),
            });
        }
    }

    fn save_button(&self, ui: &mut Ui, session: &Session) {
        let svg = || self.view.as_ref().and_then(DiagramView::to_svg);
        let missing = self.view.is_none().then_some("There is no diagram yet");
        let button = ActionButton::new("Save SVG…", "Save the diagram as it is shown to a file")
            .disabled_because(missing);
        if ui.add(button).clicked()
            && let Some(svg) = svg()
        {
            let name = self.drawn.as_ref().and_then(|d| d.of.first());
            let name = name.map_or("power", |m| m.name.as_str());
            export::save(
                session,
                "Save the power diagram",
                format!("{name} power.svg"),
                svg,
            );
        }
    }
}

/// The state each project is shown in, with the way back to All on
fn states_shown(ui: &mut Ui, maps: &[PowerMap], out: &mut Vec<Request>) {
    let switched = maps.iter().filter(|m| !m.state.is_everything_on());
    let mut projects = BTreeSet::new();
    for map in switched {
        if !projects.insert(&map.project) {
            continue;
        }
        let state = words::state(&map.state);
        let text = if maps.iter().any(|m| m.project != map.project) {
            format!("{}: {state}", map.project)
        } else {
            state
        };
        ui.badge(
            text,
            Tone::Accent,
            format!(
                "The state shown: {}",
                words::all_changed(&map.state.changed)
            ),
        );
        let back = ActionButton::new(ALL_ON, "Put every switch back in its usual position");
        if ui.add(back).clicked() {
            out.push(Request::State(map.project.clone(), StateChange::AllOn));
        }
    }
}

/// How many backfeed findings there are, each on hover
fn backfeeds_shown(ui: &mut Ui, maps: &[PowerMap]) {
    let paths: Vec<_> = maps.iter().flat_map(|m| &m.backfeeds).collect();
    if paths.is_empty() {
        return;
    }
    let text = match paths.len() {
        1 => "1 backfeed".to_owned(),
        many => format!("{many} backfeeds"),
    };
    let told: Vec<String> = paths
        .iter()
        .map(|p| format!("{}: {}", p.check, p.message))
        .collect();
    ui.badge(text, Tone::Warn, told.join("\n\n"));
}

inventory::submit!(WidgetInfo {
    base_title: "Power",
    group_path: "",
    tags: &["power", "rail", "converter", "switch", "backfeed", "supply"],
    spawn_fn: || Box::<PowerView>::default(),
});
