//! A page's panel: the groups a click filters the page by, and the chip that shows the filter in a view's toolbar.

use super::board::{BoardInks, MARK, board_mark, board_text, paint_mark};
use super::sign::{Side, with_icon};
use crate::session::{GroupFilter, Request};
use better_erc::workspace::{Item, ItemRef, Scope};
use egui::{
    Button, CornerRadius, Rect, Response, RichText, Sense, TextStyle, TextWrapMode, Ui, WidgetInfo,
    WidgetText, WidgetType, pos2, vec2,
};
use ve_theme::icons::{Icon, IconImage, ph};
use ve_theme::{Tokens, UiExt};

/// The height of a group's row, points
const ROW_HEIGHT: f32 = 24.0;
/// The side of a group's icon, points
const ICON: f32 = 16.0;

/// How far a row stands in from the one it is under, points
const INDENT: f32 = 14.0;

/// The number at the right of a group's row
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupCount {
    /// How many rows of the page the group has: with 0 it takes no click
    Known(usize),
    /// How many of something the row's item holds, such as a controller's conflicts: with 0 the row still takes a click
    Inside(usize),
    /// Something else to say of the row's item, such as a rail's `3.3 V` or `off`; the row takes a click
    Text(String),
    /// Why it is not known
    Unknown(String),
}

/// A group of a page's panel
pub struct Group<'a, F> {
    pub icon: Icon,
    /// What a click shows; its label is the row's name
    pub filter: F,
    pub count: GroupCount,
    /// What the group holds, for the hover
    pub help: &'a str,
}

/// A page and what it is filtered by, for its panel and its views: `scope` is the one the panel counts in or the view
/// shows, `current` the page's filter
pub struct Filtered<'a, F> {
    pub scope: &'a Scope,
    pub current: Option<&'a F>,
}

impl<F> Clone for Filtered<'_, F> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F> Copy for Filtered<'_, F> {}

impl<F: GroupFilter> Filtered<'_, F> {
    /// Draws a group's row. A click filters the page by it, a click on the current one shows everything again. A group
    /// that holds nothing takes no click, unless it is the current one.
    pub fn row(&self, ui: &mut Ui, group: Group<'_, F>, out: &mut Vec<Request>) -> Response {
        let is_current = self.current == Some(&group.filter);
        let is_on = is_current || group.count != GroupCount::Known(0);
        let label = group.filter.label();
        let is_dimming = group.filter.is_dimming();
        let count = match &group.count {
            GroupCount::Known(count) | GroupCount::Inside(count) => count.to_string(),
            GroupCount::Text(text) => text.clone(),
            GroupCount::Unknown(_) => "—".to_owned(),
        };
        let row = PanelRow {
            icon: group.icon,
            label: &label,
            count: &count,
            depth: 0,
            is_on,
            is_current,
            about: group.filter.item(),
        };
        let response = row.show(ui);
        if response.clicked() {
            let page = group.filter.clone().into().page();
            out.push(match is_current {
                true => Request::ClearFilter(self.scope.clone(), page),
                false => Request::Filter(self.scope.clone(), group.filter.into()),
            });
        }
        response
            .on_hover_ui(|ui| {
                ui.strong(&label);
                ui.label(group.help);
                if let GroupCount::Unknown(why) = &group.count {
                    ui.label(format!("How many is not known: {why}"));
                }
                ui.muted_label(match (is_current, is_dimming) {
                    (true, false) => "Click: show everything again",
                    (false, false) => "Click: show only these",
                    (true, true) => "Click: dim nothing",
                    (false, true) => "Click: bring it out and dim the rest",
                });
            })
            .on_disabled_hover_text(format!("{label}: {}\nNone here", group.help))
    }

    /// The filter in a view's toolbar: a chip that clears it; nothing without a filter
    pub fn chip(&self, ui: &mut Ui, out: &mut Vec<Request>) {
        let Some(filter) = self.current else { return };
        let label = filter.label();
        if let Some(item) = filter.item().filter(|i| names_board(&label, i)) {
            board_mark(ui, item);
        }
        let t = ui.tokens();
        let ink = t.legible(t.colors.text, t.colors.selection);
        let text = with_icon(ui, (Side::After, ph::X), &label, ink);
        let chip = ui
            .add(Button::new(text).fill(t.colors.selection))
            .on_hover_ui(|ui| {
                let (state, click) = match filter.is_dimming() {
                    true => (
                        format!("The page brings out {label} and dims the rest"),
                        "Click: dim nothing",
                    ),
                    false => (
                        format!("The page is filtered by {label}"),
                        "Click: show everything again",
                    ),
                };
                ui.label(state);
                ui.muted_label(click);
            });
        let name = format!("Clear the page's filter: {label}");
        chip.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
        if chip.clicked() {
            self.clear(out);
        }
    }

    /// Shows everything on the page again, for the button of a view that has no row left
    pub fn clear(&self, out: &mut Vec<Request>) {
        let Some(filter) = self.current else { return };
        out.push(match filter.cleared() {
            Some(rest) => Request::Filter(self.scope.clone(), rest.into()),
            None => {
                let page = filter.clone().into().page();
                Request::ClearFilter(self.scope.clone(), page)
            }
        });
    }
}

/// A row of a panel: the icon, the name cut to the room it has, the count at the right
pub struct PanelRow<'a> {
    pub icon: Icon,
    pub label: &'a str,
    pub count: &'a str,
    /// How many rows it is under, in a tree
    pub depth: usize,
    /// Whether it takes a click
    pub is_on: bool,
    /// Whether the page shows it now
    pub is_current: bool,
    /// The item the row is about: its board gets a mark where the label names it, and as the `board/` before the item's
    /// name its colour
    pub about: Option<&'a ItemRef>,
}

/// Whether `label`, the name of `item`, is or has the name of its board, as `io /sensors` has: the mark goes with it
fn names_board(label: &str, item: &ItemRef) -> bool {
    let board = format!(" {} ", item.board.name);
    item.item == Item::Board || format!(" {label} ").contains(&board)
}

impl PanelRow<'_> {
    /// Draws the row
    pub fn show(self, ui: &mut Ui) -> Response {
        let PanelRow {
            is_on, is_current, ..
        } = self;
        let sense = match is_on {
            true => Sense::click(),
            false => Sense::hover(),
        };
        let size = vec2(ui.available_width(), ROW_HEIGHT);
        let response = ui.add_enabled_ui(is_on, |ui| ui.allocate_response(size, sense));
        let response = response.inner;
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, is_on, is_current, self.label)
        });
        if ui.is_rect_visible(response.rect) {
            self.paint(ui, &response);
        }
        response
    }

    fn paint(self, ui: &Ui, response: &Response) {
        let PanelRow {
            is_on, is_current, ..
        } = self;
        let rect = response.rect;
        let t = Tokens::of_ui(ui);
        let radius = CornerRadius::same(t.radius.s);
        if is_current {
            ui.painter().rect_filled(rect, radius, t.colors.selection);
            let end = pos2(rect.left() + t.stroke.thick, rect.bottom());
            let bar = Rect::from_min_max(rect.min, end);
            ui.painter().rect_filled(bar, radius, t.colors.primary);
        } else if is_on && (response.hovered() || response.has_focus()) {
            ui.painter().rect_filled(rect, radius, t.colors.hover);
        }
        let ink = match (is_on, is_current) {
            (false, _) => t.colors.text_muted,
            (true, true) => t.legible(t.colors.text, t.colors.selection),
            (true, false) => t.colors.text,
        };
        let middle = rect.center().y;
        let left = rect.left() + t.space.m + self.depth as f32 * INDENT;
        let place = Rect::from_min_size(pos2(left, middle - ICON / 2.0), vec2(ICON, ICON));
        IconImage::new(self.icon)
            .size(ICON)
            .ink(ink)
            .paint(ui.painter(), &t, place);
        let muted = RichText::new(self.count).color(t.colors.text_muted);
        let extend = Some(TextWrapMode::Extend);
        let count =
            WidgetText::from(muted).into_galley(ui, extend, f32::INFINITY, TextStyle::Small);
        let right = rect.right() - t.space.m - count.size().x;
        let at = pos2(right, middle - count.size().y / 2.0);
        ui.painter().galley(at, count, t.colors.text_muted);
        let mut from = place.right() + t.space.m;
        if let Some(color) = self
            .about
            .filter(|about| names_board(self.label, about))
            .and_then(|board| BoardInks::of(ui).mark(board))
        {
            paint_mark(ui.painter(), pos2(from + MARK / 2.0, middle), color);
            from += MARK + t.space.s;
        }
        let room = (right - t.space.m - from).max(0.0);
        let ground = is_current.then_some((t.colors.selection, ink));
        // A row that takes no click is quiet as a whole
        let about = self.about.filter(|_| is_on);
        let coloured = about.and_then(|about| {
            board_text(ui, &about.project, self.label, ground, |text| {
                text.color(ink)
            })
        });
        let name = coloured.map_or_else(
            || WidgetText::from(RichText::new(self.label).color(ink)),
            WidgetText::from,
        );
        let name = name.into_galley(ui, Some(TextWrapMode::Truncate), room, TextStyle::Body);
        let at = pos2(from, middle - name.size().y / 2.0);
        ui.painter().galley(at, name, ink);
    }
}
