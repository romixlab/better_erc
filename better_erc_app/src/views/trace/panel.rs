//! The panel of the Trace page (VIEW-6): every net of the open designs, by group and name, to start a trace from.

use super::diagram::counted;
use super::listed::{Line, ListQuery, Listed, Listing};
use crate::draw::{ALL, BoardInks, Filtered, MARK, content, paint_mark};
use crate::session::{GroupFilter, Request, Session};
use crate::views::NetsFilter;
use crate::views::nets::panel::{GroupsQuery, groups};
use better_erc::workspace::{ItemRef, ProjectName, Scope};
use egui::{
    ComboBox, CornerRadius, Id, Key, Modifiers, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, TextStyle, TextWrapMode, Ui, WidgetInfo, WidgetText, WidgetType, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::sync::Arc;
use ve_theme::props::{ListRow, ListUi, ListView, filter_field};
use ve_theme::{UiExt, shows_focus};

const HINT: &str = "Find a net";
/// The least height of the list, points: a lower panel scrolls as a whole
const LIST_HEIGHT_MIN: f32 = 120.0;
/// The most characters at the right of a row; the hover text has all of them
const TRAIL_CHARS_MAX: usize = 18;

/// Which nets the Trace page's panel lists: a group of the Nets page, chosen apart from that page
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TraceFilter(pub NetsFilter);

impl GroupFilter for TraceFilter {
    fn label(&self) -> String {
        self.0.label()
    }
}

impl From<NetsFilter> for TraceFilter {
    fn from(group: NetsFilter) -> TraceFilter {
        TraceFilter(group)
    }
}

impl Borrow<NetsFilter> for TraceFilter {
    fn borrow(&self) -> &NetsFilter {
        &self.0
    }
}

/// What the panel keeps between frames
#[derive(Clone, Debug, Default)]
struct Kept {
    text: String,
    field: Option<Id>,
    /// The net Enter starts from; the first one that can be taken when `None` or not in the list
    at: Option<ItemRef>,
    /// The start the panel itself asked for last: the list does not scroll to it
    own: Option<ItemRef>,
    /// The traced net as the list last showed it
    net: Arc<Vec<ItemRef>>,
    /// Enter was pressed, and the answer to the text may still be on its way
    enter: bool,
    /// The text changed, and the list has not gone back to its top yet
    to_top: bool,
    /// The height of a row as it was drawn last
    row_height: Option<f32>,
    last: Option<Arc<Listed>>,
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let id = ui.id().with("kept");
    let mut kept: Kept = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    kept.show(ui, session, out);
    ui.data_mut(|d| d.insert_temp(id, kept));
}

impl Kept {
    fn show(&mut self, ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
        let step = self.step(ui);
        let field = filter_field(ui, &mut self.text, HINT);
        self.follow_field(ui, &field);
        let field = field.on_hover_text(
            "By words of the net's name. Up and Down move in the list, Enter starts the trace.",
        );
        let scope = session.focus().scope;
        let group = session.filters(&scope).trace;
        let page = Filtered {
            scope: &scope,
            current: group.as_ref(),
        };
        choice(ui, session, page, out);

        let query = ListQuery {
            text: self.text.trim().to_owned(),
            group: group.map(|g| g.0),
        };
        let listed = session.ask(&Scope::Workspace, &query);
        let listed = listed.or_last(&mut self.last);
        let projects = session.workspace().projects();
        content(
            ui,
            (&projects, &Scope::Workspace),
            ("nets", &listed),
            out,
            |ui, value, out| {
                let count = match value.shown == value.total {
                    true => counted(value.total, "net"),
                    false => format!("{} of {}", value.shown, counted(value.total, "net")),
                };
                ui.muted_label(count);
                let mut to = self.moved(value, step);
                if !listed.pending {
                    to = to.or_else(|| self.settled(value, session.traced_net()));
                    if std::mem::take(&mut self.enter)
                        && let Some(net) = self.cursor(value).and_then(|at| value.start(at))
                    {
                        self.start(net, out);
                    }
                }
                let empty = || match (query.text.is_empty(), &query.group) {
                    (true, None) => "The open designs have no nets.".to_owned(),
                    (true, Some(group)) => format!("No net is in the group ‘{}’.", group.label()),
                    (false, None) => format!("No net matches ‘{}’.", query.text),
                    (false, Some(group)) => {
                        format!(
                            "No net of the group ‘{}’ matches ‘{}’.",
                            group.label(),
                            query.text
                        )
                    }
                };
                let clicked = self.list(ui, (value, &field), (to, empty), out);
                if let Some(net) = clicked {
                    self.start(net, out);
                    field.request_focus();
                }
            },
        );
    }

    /// Up and Down, taken before the field gets them: a step down is 1
    fn step(&self, ui: &Ui) -> isize {
        if !self.field.is_some_and(|id| ui.memory(|m| m.has_focus(id))) {
            return 0;
        }
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        isize::from(pressed(Key::ArrowDown)) - isize::from(pressed(Key::ArrowUp))
    }

    fn follow_field(&mut self, ui: &Ui, field: &Response) {
        self.field = Some(field.id);
        if field.changed() {
            self.at = None;
            self.enter = false;
            self.to_top = true;
        }
        if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.enter = true;
            field.request_focus();
        }
    }

    /// The line Enter starts from
    fn cursor(&self, listed: &Listed) -> Option<usize> {
        let at = self.at.as_ref();
        let at = at.and_then(|item| listed.place(std::slice::from_ref(item)));
        at.or_else(|| listed.first())
    }

    /// Moves the cursor; the line to scroll to
    fn moved(&mut self, listed: &Listed, step: isize) -> Option<usize> {
        if step == 0 {
            return None;
        }
        let at = listed.next(self.cursor(listed)?, step > 0);
        self.at = listed.start(at).map(|net| net.item.clone());
        Some(at)
    }

    /// The line to scroll to once the answer is there: the top of another text's nets, or the net of a trace that
    /// started elsewhere
    fn settled(&mut self, listed: &Listed, net: Arc<Vec<ItemRef>>) -> Option<usize> {
        let top = std::mem::take(&mut self.to_top).then_some(0);
        if self.net == net {
            return top;
        }
        let is_own = self.own.take().is_some_and(|own| net.contains(&own));
        self.net = net;
        if is_own {
            return top;
        }
        let at = listed.place(&self.net)?;
        self.at = listed.start(at).map(|net| net.item.clone());
        Some(at)
    }

    fn start(&mut self, net: &Listing, out: &mut Vec<Request>) {
        self.at = Some(net.item.clone());
        self.own = Some(net.item.clone());
        out.push(Request::Trace {
            start: net.item.clone(),
            select: net.items.clone(),
        });
    }

    /// The lines in sight, of a list as high as the room under it; the net clicked
    fn list<'l>(
        &mut self,
        ui: &mut Ui,
        (listed, field): (&'l Listed, &Response),
        (to, empty): (Option<usize>, impl Fn() -> String),
        out: &mut Vec<Request>,
    ) -> Option<&'l Listing> {
        let t = ui.tokens();
        // The panel scrolls, so its own height is no limit; what is in sight is
        let under = 2.0 * (t.space.xs + t.stroke.thin) + t.space.s;
        let room = ui.clip_rect().bottom() - ui.cursor().top() - under;
        let list = ListView::new("nets").max_height(room.max(LIST_HEIGHT_MIN));
        let has_cursor = field.has_focus() && (shows_focus(field) || !self.text.is_empty());
        let cursor = has_cursor.then(|| self.cursor(listed)).flatten();
        list.show(ui, |list| {
            if listed.lines.is_empty() {
                list.empty(empty());
                return None;
            }
            let ui = list.ui();
            let guess = ui.spacing().interact_size.y;
            let height = self.row_height.unwrap_or(guess);
            let count = listed.lines.len();
            let (top, sight) = (ui.cursor().top(), ui.clip_rect());
            let place = |y: f32| ((y - top) / height).max(0.0);
            let first = (place(sight.top()).floor() as usize).min(count);
            let end = (place(sight.bottom()).ceil() as usize).clamp(first, count);
            if let Some(to) = to {
                let from = pos2(ui.cursor().left(), top + to as f32 * height);
                let row = Rect::from_min_size(from, vec2(ui.available_width(), height));
                ui.scroll_to_rect(row, None);
            }
            ui.add_space(first as f32 * height);
            // A row keeps its id while the list scrolls
            ui.skip_ahead_auto_ids(first);
            let mut clicked = None;
            for (at, line) in listed.lines.iter().enumerate().take(end).skip(first) {
                let net = match line {
                    Line::Board {
                        project,
                        board,
                        name,
                    } => {
                        header(list.ui(), (project, board, name), height);
                        continue;
                    }
                    Line::Net(net) => net,
                };
                let is_traced = net.items.iter().any(|i| self.net.contains(i));
                let row = row(list, net, is_traced);
                if cursor == Some(at) {
                    let ring = Stroke::new(t.stroke.medium, t.colors.focus);
                    let radius = CornerRadius::same(t.radius.s);
                    let painter = list.ui().painter();
                    painter.rect_stroke(row.rect, radius, ring, StrokeKind::Inside);
                }
                if row.hovered() {
                    out.push(Request::Hover(net.items.clone()));
                }
                if row.clicked() {
                    clicked = Some(&**net);
                }
                if self.row_height != Some(row.rect.height()) {
                    self.row_height = Some(row.rect.height());
                    row.ctx.request_repaint();
                }
            }
            list.ui().add_space((count - end) as f32 * height);
            clicked
        })
    }
}

/// The groups of the Nets page in a box that opens to them
fn choice(ui: &mut Ui, session: &Session, page: Filtered<'_, TraceFilter>, out: &mut Vec<Request>) {
    let counts = session.ask(&Scope::Workspace, &GroupsQuery);
    let label = page.current.map_or_else(|| ALL.to_owned(), |g| g.label());
    let shown = ComboBox::from_id_salt("group")
        .selected_text(label)
        .width(ui.available_width())
        .truncate()
        .show_ui(ui, |ui| match &counts.value {
            Some(counts) => groups(ui, page, counts, out),
            None => {
                ui.muted_label("The nets are being counted");
            }
        });
    shown
        .response
        .on_hover_text("The group of nets the list shows. The Nets page keeps its own.");
}

fn row(list: &mut ListUi<'_>, net: &Listing, is_traced: bool) -> Response {
    let trail = match net.trail.char_indices().nth(TRAIL_CHARS_MAX) {
        Some((end, _)) => format!("{}…", &net.trail[..end]),
        None => net.trail.clone(),
    };
    let row = ListRow::new(&net.name)
        .selected(is_traced)
        .trail(trail)
        .tooltip(&net.about)
        .disabled_because(net.why_not);
    let response = list.row(row);
    // The list has the reason for a disabled `Ui` only, and the row is off in an enabled one
    match net.why_not {
        Some(why) => response.on_hover_text(format!("{}\n{}\n{why}", net.name, net.about)),
        None => response,
    }
}

/// The board of the nets under it
fn header(ui: &mut Ui, (project, board, name): (&ProjectName, &str, &str), height: f32) {
    let size = vec2(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let t = ui.tokens();
    let text = WidgetText::from(RichText::new(name).color(t.colors.title));
    let mut left = rect.left() + t.space.m;
    if let Some(color) = BoardInks::of(ui).mark_named(project, board) {
        let at = pos2(left + MARK / 2.0, rect.center().y);
        paint_mark(ui.painter(), at, color);
        left += MARK + t.space.s;
    }
    let wide = rect.right() - t.space.m - left;
    let text = text.into_galley(ui, Some(TextWrapMode::Truncate), wide, TextStyle::Body);
    let at = pos2(left, rect.center().y - text.size().y / 2.0);
    ui.painter().galley(at, text, t.colors.title);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name));
    response.on_hover_text(format!("The nets of board {name}"));
}
