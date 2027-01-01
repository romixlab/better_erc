//! The drawing of the named states, the switches and the rails in the state now. The bottom bar's selector draws its
//! states and switches with it too.

use super::query::{ProjectStates, RailNow, Row, has};
use super::words;
use crate::draw;
use crate::session::{Focus, Request, StateChange};
use better_erc::workspace::ProjectName;
use better_erc::workspace::query::Named;
use better_erc::workspace::states::{ALL_ON, NamedState, OFF, ProjectState, SwitchKind};
use egui::{Align, Button, CollapsingHeader, Layout, Response, Role, Ui, WidgetInfo};
use egui_extras::{Column, TableBuilder};
use ve_theme::props::Switch;
use ve_theme::{Tone, UiExt};

const ROW_HEIGHT: f32 = 22.0;
/// The most names of rails a switch shows before they fold
const NAMES_SHOWN_MAX: usize = 12;

const NO_VOLTAGE: &str = "Neither the net's name nor the project file nor a converter states it";

/// The columns of the rails with their help and first width; the last takes the room that is left
const COLUMNS: [(&str, &str, f32); 4] = [
    ("Rail", "Click: select it in every view", 220.0),
    ("Voltage", "Its nominal voltage in the state", 90.0),
    ("Supply", "Whether it has its supply in the state", 60.0),
    (
        "Why",
        "What switches it off, or why berc cannot tell",
        300.0,
    ),
];

/// The two states every project has, to choose: Off, then All on; whether one was clicked
pub(super) fn given(ui: &mut Ui, of: &ProjectStates, out: &mut Vec<Request>) -> bool {
    let has_source = of.switches.iter().any(|r| r.key.kind == SwitchKind::Source);
    let is_off = of.state.name.as_deref() == Some(OFF);
    // An Off that is chosen stays readable, whatever the design lost meanwhile
    let off = ui
        .add_enabled(has_source || is_off, Button::selectable(is_off, OFF))
        .on_hover_text("Every source absent, so no rail has power. Every project has this state.")
        .on_disabled_hover_text(
            "No connector or battery is known to bring power, so there is no source to take away",
        );
    if off.clicked() {
        let change = StateChange::Named(OFF.to_owned());
        out.push(Request::State(of.project.clone(), change));
    }
    let on = ui
        .selectable_label(of.state.is_everything_on(), ALL_ON)
        .on_hover_text(
            "Every board attached, every source present, every supply on. Every project has this state.",
        );
    if on.clicked() {
        out.push(Request::State(of.project.clone(), StateChange::AllOn));
    }
    off.clicked() || on.clicked()
}

/// A named state, to choose; whether it was clicked
pub(super) fn named(
    ui: &mut Ui,
    (project, state): (&ProjectName, &ProjectState),
    named: &NamedState,
    out: &mut Vec<Request>,
) -> bool {
    let is_chosen = state.name.as_ref() == Some(&named.name);
    let row = ui
        .selectable_label(is_chosen, &named.name)
        .on_hover_text(about(named));
    if row.clicked() {
        let change = StateChange::Named(named.name.clone());
        out.push(Request::State(project.clone(), change));
    }
    row.clicked()
}

/// What the project file says of a state
fn about(named: &NamedState) -> String {
    let mut lines: Vec<String> = named.def.description.iter().cloned().collect();
    if !named.changed.is_empty() {
        lines.push(words::all_changed(&named.changed));
    }
    let volts = named.def.voltages.iter();
    lines.extend(volts.map(|(net, v)| format!("{} at {v}", words::rail(net))));
    lines.join("\n")
}

/// The problems of a named state, if it has any
pub(super) fn problems(ui: &mut Ui, named: &NamedState) {
    let problems = named.problems();
    if problems.is_empty() {
        return;
    }
    let text = match problems.len() {
        1 => "1 problem".to_owned(),
        many => format!("{many} problems"),
    };
    ui.badge(text, Tone::Warn, problems.join("\n"));
}

/// What a named state changes, beside its name
pub(super) fn description(ui: &mut Ui, named: &NamedState) {
    let text = match &named.def.description {
        Some(text) => text.clone(),
        None => words::all_changed(&named.changed),
    };
    ui.muted_label(text);
}

/// The heading of a kind's group, with what it means
pub(super) fn group_title(kind: SwitchKind) -> (&'static str, &'static str) {
    match kind {
        SwitchKind::Board => ("Boards", "The linked boards, each attached or detached"),
        SwitchKind::Source => (
            "Sources",
            "The connectors and batteries that bring power, each present or absent",
        ),
        SwitchKind::Supply => (
            "Supplies",
            "The rails that something on the board switches, one switch for those that go together",
        ),
    }
}

/// Why a group has no switch
pub(super) fn none_of(kind: SwitchKind) -> &'static str {
    match kind {
        SwitchKind::Board => "No linked board",
        SwitchKind::Source => "No connector or battery that brings power",
        SwitchKind::Supply => "No supply that goes off by itself",
    }
}

/// A switch to turn, with its name and its position in a word
pub(super) fn toggle(
    ui: &mut Ui,
    project: &ProjectName,
    row: &Row,
    out: &mut Vec<Request>,
) -> Response {
    let response = turn(ui, project, row, &row.label, out);
    position(ui, row);
    response
}

/// The switch alone, with the text drawn beside it; a screen reader always hears its name
fn turn(
    ui: &mut Ui,
    project: &ProjectName,
    row: &Row,
    text: &str,
    out: &mut Vec<Request>,
) -> Response {
    let mut is_usual = !row.is_changed;
    let turned = if row.is_changed {
        words::usual(&row.key)
    } else {
        words::changed(&row.key)
    };
    let does = format!("Click: {turned}. The other switches stay.");
    if row.key.kind == SwitchKind::Board {
        draw::board_mark(ui, &row.item.item);
    }
    let response = ui.add(Switch::new(&mut is_usual, text).tooltip(does));
    response.widget_info(|| {
        WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), is_usual, &row.label)
    });
    if response.changed() {
        let change = StateChange::Toggle(row.key.clone());
        out.push(Request::State(project.clone(), change));
    }
    response
}

/// The position of a switch in a word, and whether it has an effect
fn position(ui: &mut Ui, row: &Row) {
    let position = if row.is_changed {
        row.key.kind.changed()
    } else {
        words::usual_position(row.key.kind)
    };
    ui.muted_label(position);
    if !row.taken_by.is_empty() {
        let by = words::all_changed(&row.taken_by);
        ui.badge(
            "no effect",
            Tone::Neutral,
            format!("{by}: that took its supply away already"),
        );
    }
}

/// The switches of a project in their groups, each with what it takes down
pub(super) fn switches(
    ui: &mut Ui,
    focus: &Focus,
    (of, text): (&ProjectStates, &str),
    out: &mut Vec<Request>,
) {
    for kind in SwitchKind::ALL {
        let (title, help) = group_title(kind);
        ui.section_header(title, help);
        let mut rows = of.of_kind(kind, text).peekable();
        if rows.peek().is_none() {
            let is_filtered = of.switches.iter().any(|r| r.key.kind == kind);
            ui.muted_label(match is_filtered {
                true => "None that the filter leaves",
                false => none_of(kind),
            });
        }
        for row in rows {
            ui.push_id(row.key.to_string(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    // An item with the switch's own name is its label, so the name shows once
                    if row.label == row.item.name {
                        turn(ui, &of.project, row, "", out);
                        draw::name(ui, focus, &row.item, &[], out);
                        position(ui, row);
                        return;
                    }
                    toggle(ui, &of.project, row, out);
                    if kind == SwitchKind::Supply {
                        ui.muted_label("by");
                    }
                    draw::name(ui, focus, &row.item, &[], out);
                });
                ui.indent("takes down", |ui| takes_down(ui, focus, row, out));
            });
        }
    }
}

fn takes_down(ui: &mut Ui, focus: &Focus, row: &Row, out: &mut Vec<Request>) {
    if [&row.boards, &row.rails, &row.unsure, &row.parts]
        .iter()
        .all(|items| items.is_empty())
    {
        ui.muted_label("Takes no rail down by itself");
        return;
    }
    items(ui, focus, ("Boards that go with it", &row.boards), out);
    items(ui, focus, ("Takes down", &row.rails), out);
    items(ui, focus, ("May take down", &row.unsure), out);
    folded(ui, focus, ("Parts without a supply", &row.parts), out);
}

/// Items after what they are; many of them fold
fn items(ui: &mut Ui, focus: &Focus, (what, items): (&str, &[Named]), out: &mut Vec<Request>) {
    if items.is_empty() {
        return;
    }
    if items.len() > NAMES_SHOWN_MAX {
        folded(ui, focus, (what, items), out);
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.muted_label(format!("{what}:"));
        draw::names(ui, focus, items.iter().map(|n| (n, &[][..])), out);
    });
}

fn folded(ui: &mut Ui, focus: &Focus, (what, items): (&str, &[Named]), out: &mut Vec<Request>) {
    if items.is_empty() {
        return;
    }
    CollapsingHeader::new(format!("{what}: {}", items.len()))
        .id_salt(what)
        .show(ui, |ui| {
            draw::names(ui, focus, items.iter().map(|n| (n, &[][..])), out);
        });
}

/// Every rail in the state now
pub(super) fn rails(
    ui: &mut Ui,
    focus: &Focus,
    (of, text): (&ProjectStates, &str),
    out: &mut Vec<Request>,
) {
    let detached = of
        .switches
        .iter()
        .filter(|r| r.key.kind == SwitchKind::Board);
    let detached: Vec<&str> = detached
        .filter(|r| r.is_changed)
        .flat_map(|r| {
            [r.label.as_str()]
                .into_iter()
                .chain(r.boards.iter().map(|b| b.name.as_str()))
        })
        .collect();
    if !detached.is_empty() {
        let boards = detached.join(", ");
        ui.muted_label(format!("Without the rails of what is detached: {boards}"));
    }
    if of.rails.is_empty() {
        ui.muted_label("No rail in this state");
        return;
    }
    let shown: Vec<&RailNow> = of.rails.iter().filter(|r| has(&r.net.name, text)).collect();
    if shown.is_empty() {
        ui.muted_label("None that the filter leaves");
        return;
    }
    let mut table = TableBuilder::new(ui)
        .edge_margin(crate::draw::TABLE_EDGE)
        .id_salt("rails now")
        .striped(true)
        .vscroll(false)
        .cell_layout(Layout::left_to_right(Align::Center));
    for (at, (.., width)) in COLUMNS.into_iter().enumerate() {
        table = table.column(if at + 1 == COLUMNS.len() {
            Column::remainder().at_least(width).clip(true)
        } else {
            Column::initial(width)
                .at_least(40.0)
                .clip(true)
                .resizable(true)
        });
    }
    table
        .header(ROW_HEIGHT, |mut header| {
            for (title, help, _) in COLUMNS {
                header.col(|ui| {
                    ui.muted_label(title).on_hover_text(help);
                });
            }
        })
        .body(|body| {
            body.rows(ROW_HEIGHT, shown.len(), |mut row| {
                let rail = shown[row.index()];
                row.col(|ui| {
                    draw::name(ui, focus, &rail.net, &[], out);
                });
                row.col(|ui| {
                    let name = format!("{} voltage", rail.net.name);
                    draw::volts(ui, &name, rail.volts, NO_VOLTAGE);
                });
                row.col(|ui| {
                    draw::supply(ui, Some(&rail.supply));
                });
                row.col(|ui| {
                    if let Some(why) = &rail.why {
                        ui.add(egui::Label::new(why).truncate());
                    }
                });
            });
        });
}
