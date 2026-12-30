//! The pieces the details of every kind of item are drawn from.

use super::query::Statement;
use super::source::Source;
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::analysis::power_tree::Span;
use better_erc::model::Fact;
use better_erc::workspace::query::{Named, Supply};
use better_erc::workspace::{Item, ItemRef};
use egui::{Align, Label, Layout, Rect, Response, RichText, Sense, Ui, UiBuilder, pos2, vec2};
use ve_theme::UiExt;
use ve_theme::props::{Facts, FactsUi, SubPane};

pub(crate) const NOT_WRITTEN: &str = "The design does not say";
pub(crate) const NO_NAME: &str = "The symbol gives the pin no name";
/// The room at the right of a row for a supply or a voltage
const RIGHT: f32 = 74.0;
const LINE: f32 = 20.0;

/// The name of the item, and what kind of item it is; with the board that `on` is on, where boards have colours
pub(crate) fn title(
    ui: &mut Ui,
    (name, on): (&str, Option<&ItemRef>),
    kind: &str,
    about: &str,
) {
    ui.section_header(name, format!("The selected {kind}"));
    let text = match about {
        "" => kind.to_owned(),
        about => format!("{kind} · {about}"),
    };
    let Some(on) = on.filter(|on| draw::BoardInks::of(ui).mark(on).is_some()) else {
        ui.muted_label(text);
        return;
    };
    ui.horizontal_wrapped(|ui| match on.item {
        Item::Board => {
            draw::on_board(ui, on, text);
        }
        _ => {
            ui.muted_label(text);
            draw::on_board(ui, on, format!("on {}", on.board.name));
        }
    });
}

/// A box with a list in it, its title with how many there are
pub(crate) fn list(title: &str, count: usize, help: &str) -> SubPane<'static> {
    SubPane::new(format!("{title} ({count})"))
        .id_salt(title.to_owned())
        .tooltip(help.to_owned())
}

/// A longer list starts folded: its header has the name and the count of what is inside
const FOLD_OVER: usize = 24;

/// A list that can be long: over [`FOLD_OVER`] lines it starts folded
pub(crate) fn long_list(title: &str, count: usize, help: &str) -> SubPane<'static> {
    list(title, count, help).default_open(count <= FOLD_OVER)
}

/// A value in words with what states it, or a dash with what would make it known
pub(crate) fn known<T>(
    f: &mut FactsUi<'_>,
    name: &str,
    fact: Option<&Fact<T>>,
    words: impl Fn(&T) -> String,
    why_none: &str,
) {
    f.row(name, |ui| {
        let text = fact.map(|fact| words(&fact.value));
        let from = fact.map(Source::of);
        text_from(ui, text.as_deref(), why_none, from.as_ref());
    });
}

/// The facts of the item, each beside its name
pub(crate) fn facts(ui: &mut Ui, add: impl FnOnce(&mut FactsUi<'_>)) {
    Facts::new("facts").show(ui, add);
}

/// A text with where it comes from after it, or a dash with the reason
pub(crate) fn text_from(ui: &mut Ui, text: Option<&str>, why_none: &str, from: Option<&Source>) {
    ui.vertical(|ui| {
        draw::text_or_dash(ui, text, why_none);
        if let (Some(_), Some(from)) = (text, from) {
            source(ui, from);
        }
    });
}

/// Where a value comes from
pub(crate) fn source(ui: &mut Ui, source: &Source) {
    let is_read_back = source.is_estimate && source.words.starts_with("from");
    let text = match is_read_back {
        true => format!("{}, an estimate", source.words),
        false => source.words.clone(),
    };
    ui.muted_label(text)
        .on_hover_text(match source.detail.as_str() {
            "" => "Where the value comes from",
            detail => detail,
        });
}

/// A span of volts: `3.3 V`, or `3.2 to 3.4 V` around it
pub(crate) fn span_words(span: Span) -> String {
    let nominal = volts_words(span.nominal);
    let is_exact = short(span.min) == short(span.max);
    match is_exact {
        true => nominal,
        false => format!("{nominal} ({} to {} V)", short(span.min), short(span.max)),
    }
}

pub(crate) fn volts_words(volts: f64) -> String {
    format!("{} V", short(volts))
}

fn short(volts: f64) -> String {
    let text = format!("{volts:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

/// What states a voltage, with the part or rail it is about
pub(crate) fn stated_by(ui: &mut Ui, focus: &Focus, s: &Statement, out: &mut Vec<Request>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ui.tokens().space.s;
        let mut text = format!("from {}", s.by);
        if s.source.is_estimate {
            text.push_str(", an estimate");
        }
        let hover = match s.source.detail.as_str() {
            "" => "What states the voltage",
            detail => detail,
        };
        ui.muted_label(text).on_hover_text(hover);
        if let Some(item) = &s.item {
            draw::name(ui, focus, item, &[], out);
        }
    });
}

/// The hover text of a voltage: what states it
pub(crate) fn said_by(s: &Statement) -> String {
    let item = s.item.as_ref().map_or("", |i| i.name.as_str());
    format!("{} from {} {item}", span_words(s.span), s.by)
        .trim_end()
        .to_owned()
}

/// Whether it has its supply, with the reason and the items it comes from
pub(crate) fn supply(
    ui: &mut Ui,
    focus: &Focus,
    supply: Option<&Supply>,
    why_none: &str,
    out: &mut Vec<Request>,
) {
    if supply.is_none() {
        draw::text_or_dash(ui, None, why_none);
        return;
    }
    ui.vertical(|ui| {
        draw::supply(ui, supply);
        if let Some(Supply::Off { reason, causes, .. } | Supply::Unknown { reason, causes }) =
            supply
        {
            ui.add(Label::new(reason).wrap());
            for cause in causes {
                draw::name(ui, focus, cause, &[], out);
            }
        }
    });
}

/// A row of `lines` lines in a list: `left` in the room that `right` leaves. One out of sight takes its room only.
pub(crate) fn row(
    ui: &mut Ui,
    lines: usize,
    left: impl FnOnce(&mut Ui),
    right: impl FnOnce(&mut Ui),
) {
    let height = LINE * lines as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let split = (rect.right() - RIGHT).max(rect.left());
    let at_right = Rect::from_min_max(pos2(split, rect.top()), rect.max);
    let at_left = Rect::from_min_max(rect.min, pos2(split, rect.bottom()));
    let mut child = ui.new_child(UiBuilder::new().max_rect(at_right));
    child.spacing_mut().item_spacing.y = 0.0;
    child.with_layout(Layout::top_down(Align::Max), right);
    let mut child = ui.new_child(UiBuilder::new().max_rect(at_left));
    child.spacing_mut().item_spacing.y = 0.0;
    left(&mut child);
}

/// A muted text, cut to the room it has
pub(crate) fn muted_cut(ui: &mut Ui, text: &str) -> Response {
    let muted = ui.tokens().colors.text_muted;
    ui.add(Label::new(RichText::new(text).color(muted)).truncate())
}

/// A word and the item it leads to, under a row
pub(crate) fn leads(ui: &mut Ui, focus: &Focus, word: &str, to: &Named, out: &mut Vec<Request>) {
    ui.horizontal(|ui| {
        ui.muted_label(word);
        // Last on the line: a name is cut to the room that is left
        draw::name(ui, focus, to, &[], out);
    });
}

/// The name of an item to click, or a dash with the reason
pub(crate) fn name_or_dash(
    ui: &mut Ui,
    focus: &Focus,
    named: Option<&Named>,
    why_none: &str,
    out: &mut Vec<Request>,
) {
    match named {
        Some(named) => draw::name(ui, focus, named, &[], out),
        None => draw::text_or_dash(ui, None, why_none),
    };
}

/// The room between the facts and the lists
pub(crate) fn gap(ui: &mut Ui) {
    let room = ui.tokens().space.m;
    ui.add_space(room);
}
