//! The trace from a rail as the Power page draws supplies, with what each rail feeds in boxes by kind.

use super::diagram::{Asked, counted};
use super::query::Traced;
use super::rail::{Group, Kind, RailTrace, Stop, Way};
use crate::draw::{self, BoardInks};
use crate::session::{Focus, Request, Session};
use crate::views::power::diagram::{Draw, Picture};
use crate::views::power::switch::Menu;
use better_erc::analysis::value::format_si;
use better_erc::model::Unit;
use better_erc::workspace::ItemRef;
use egui::{Ui, Vec2};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use ve_dash::Message;
use ve_diagram::{Arrow, DiagramView, Edge, Item, Node, NodeId, Row};
use ve_theme::Tone;

/// The most rows of a box; more parts share a row
const ROWS_MAX: usize = 60;
const DASH: &str = "—";

/// The canvas, and which boxes the person folded or opened
#[derive(Default)]
pub(super) struct RailCanvas {
    view: Option<DiagramView>,
    turned: BTreeSet<String>,
    clicked: Option<NodeId>,
    menu: Menu,
    drawn: Option<Drawn>,
}

/// The picture of an answer, made again only when that or a fold changes
struct Drawn {
    of: Arc<Traced>,
    turned: BTreeSet<String>,
    inks: BoardInks,
    picture: Picture,
    asks: HashMap<NodeId, Asked>,
}

impl RailCanvas {
    /// Shows another trace whole, with its boxes as they come
    pub(super) fn reset(&mut self) {
        *self = RailCanvas::default();
    }

    /// Draws `trace`, the content of `of`; what the person asked for beside the requests in `out`
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (session, focus): (&Session, &Focus),
        (of, trace): (&Arc<Traced>, &RailTrace),
        out: &mut Vec<Request>,
    ) -> Option<Asked> {
        let inks = BoardInks::of(ui);
        let is_same =
            |d: &Drawn| Arc::ptr_eq(&d.of, of) && d.turned == self.turned && d.inks == inks;
        if !self.drawn.as_ref().is_some_and(is_same) {
            let (picture, asks) = draw(trace, &self.turned, &inks);
            self.drawn = Some(Drawn {
                of: of.clone(),
                turned: self.turned.clone(),
                inks,
                picture,
                asks,
            });
        }
        let Drawn { picture, asks, .. } = self.drawn.as_ref()?;
        let view = self.view.get_or_insert_with(|| {
            DiagramView::new("rail trace")
                .title("Signal trace")
                .min_size(Vec2::splat(100.0))
        });
        view.select(picture.find(|items| focus.selects(items)));
        if let Some(lit) = picture.find(|items| focus.hovers(items)) {
            view.highlight(lit);
        }
        view.set_style(picture.style);
        let shown = view.show(ui, &picture.diagram);
        crate::puck::move_diagram(ui, &shown.response, view);
        if let Some(node) = &shown.fold_clicked {
            let id = node.to_string();
            if !self.turned.remove(&id) {
                self.turned.insert(id);
            }
        }
        if let Some((edge, _)) = &shown.switch_wanted
            && let Some(asked) = picture.switches.get(edge)
        {
            let at = ui.input(|i| i.pointer.interact_pos());
            let at = at.unwrap_or(shown.response.rect.center());
            if let Some(refusal) = self.menu.ask((asked, trace.maps.as_slice()), at, out) {
                session.say(Message::new(Tone::Warn, refusal));
            }
        }
        self.menu.show(ui, &trace.maps, out);
        if let Some(item) = &shown.hovered {
            out.push(Request::Hover(picture.items(item).to_vec()));
        }
        let clicked = shown.clicked?;
        let mut asked = None;
        if let Item::Node(id) = &clicked {
            let is_double = draw::is_double(ui, &mut self.clicked, Some(id.clone()));
            asked = match asks.get(id) {
                Some(go_on @ Asked::GoOn(_)) => return Some(go_on.clone()),
                Some(start) if is_double => Some(start.clone()),
                _ => None,
            };
        }
        let items = picture.items(&clicked).to_vec();
        let adds = asked.is_none() && ui.input(|i| i.modifiers.command);
        out.push(match adds {
            true => Request::Toggle(items),
            false => Request::Select(items),
        });
        asked
    }
}

/// The picture of a trace, and what its nodes ask for: a rail on a double click, a stop on a click
fn draw(
    trace: &RailTrace,
    turned: &BTreeSet<String>,
    inks: &BoardInks,
) -> (Picture, HashMap<NodeId, Asked>) {
    let mut asks = HashMap::new();
    let picture = Picture::with(&trace.maps, turned, inks, |draw| {
        for (at, rail) in trace.map().rails.iter().enumerate() {
            for (place, on) in rail.places.iter().enumerate() {
                let id = draw.rail_id((at, place));
                let is_start = at == trace.start;
                if let Some(node) = draw.node_mut(&id) {
                    if is_start {
                        node.rows.push(Row::new("Trace", "starts here"));
                    }
                    node.tooltip.push_str(match is_start {
                        true => "",
                        false => "\nDouble click: start the trace here.",
                    });
                    let net = on.net.item.clone();
                    asks.insert(node.id.clone(), Asked::Start(net));
                }
            }
        }
        for group in &trace.groups {
            self::group(draw, group);
        }
        for at in &trace.stops {
            let (id, net) = stop(draw, trace, at);
            asks.insert(id, Asked::GoOn(net));
        }
    });
    (picture, asks)
}

/// The box of one kind of parts at a rail, folded as it comes
fn group(draw: &mut Draw<'_>, group: &Group) {
    let count = group.loads.len();
    let (key, title) = match group.kind {
        Kind::Ics => ("ICs", counted(count, "IC")),
        Kind::Connectors => ("connectors", counted(count, "connector")),
        Kind::PullUps => ("pull-ups", counted(count, "pull-up")),
        Kind::Other => (
            "others",
            format!("{count} other{}", if count == 1 { "" } else { "s" }),
        ),
        Kind::Capacitors { farads, unknown } => {
            let total = match unknown {
                0 => format_si(farads, Unit::Farad),
                _ if unknown == count => DASH.to_owned(),
                _ => format!("{} known", format_si(farads, Unit::Farad)),
            };
            (
                "capacitors",
                format!("{}, {total}", counted(count, "capacitor")),
            )
        }
    };
    let names: Vec<&str> = group.loads.iter().map(|l| l.part.name.as_str()).collect();
    let mut about = names.join(", ");
    if let Kind::Capacitors { unknown, .. } = group.kind
        && unknown > 0
    {
        about = format!("{about}\n{unknown} of them state no value");
    }
    let mut node = Node::new(draw.group_id(group.at, key).as_str(), title);
    for some in group.loads.chunks(count.div_ceil(ROWS_MAX).max(1)) {
        node = node.row(match some {
            [one] => {
                let row = Row::new(one.part.name.as_str(), one.what.as_deref().unwrap_or(DASH));
                match one.what {
                    Some(_) => row,
                    None => row.tooltip("The schematic gives it no value."),
                }
            }
            many => {
                let names: Vec<&str> = many.iter().map(|l| l.part.name.as_str()).collect();
                let names = names.join(", ");
                Row::new(names.as_str(), "").tooltip(names)
            }
        });
    }
    let items = group.loads.iter().map(|l| l.part.item.clone()).collect();
    draw.hang(group.at, node, &about, items);
}

/// The box at a rail where a limit stopped the trace, and the net to go on from
fn stop(draw: &mut Draw<'_>, trace: &RailTrace, stop: &Stop) -> (NodeId, ItemRef) {
    let rail = draw.rail_id(stop.at);
    let net = trace.map().place(stop.at).net.item.clone();
    let (id, ends, about) = match stop.way {
        Way::Back => (
            format!("before {rail}"),
            [(format!("before {rail}"), "out"), (rail, "in")],
            "follow the power on to where it comes from",
        ),
        Way::Forward => (
            format!("behind {rail}"),
            [(rail.clone(), "out"), (format!("behind {rail}"), "in")],
            "follow the power on to what it feeds",
        ),
    };
    let node = Node::new(
        id.as_str(),
        format!("Go on through {}", counted(stop.left, "part")),
    )
    .tooltip(format!(
        "The trace stops here at its limit. Click to {about}."
    ));
    let node_id = node.id.clone();
    draw.add(node, &net, Vec::new());
    let [from, to] = ends.map(|(node, port)| (node, port));
    let edge = Edge::new((from.0.as_str(), from.1), (to.0.as_str(), to.1));
    draw.wire(
        edge.arrow(Arrow::None)
            .dashed()
            .tooltip("Not followed: the limit is reached"),
        Vec::new(),
    );
    (node_id, net)
}
