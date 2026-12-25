//! What a net and a pin on it have in common: the net in each state, and the levels between drivers and inputs.

use super::parts::{leads, long_list, row, source, volts_words};
use super::source::Source;
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::model::Fact;
use better_erc::workspace::query::{LineLevel, NetInState, Supply};
use better_erc::workspace::states::describe;
use egui::Ui;
use ve_theme::{Tone, UiExt};

/// The name of a state (`All on`, `sleep`), or its changed switches
fn state_name(state: &NetInState) -> String {
    let named = state.state.name.clone();
    named.unwrap_or_else(|| describe(&state.state.changed))
}

/// On or off and the voltage in every state of the project
pub(super) fn states(ui: &mut Ui, states: &[NetInState]) {
    if states.is_empty() {
        return;
    }
    let help =
        "Off, All on and every state the project file names. The States page compares all rails.";
    long_list("In each state", states.len(), help).show(ui, |ui| {
        for state in states {
            row(
                ui,
                1,
                |ui| {
                    ui.label(state_name(state));
                },
                |ui| in_state(ui, state),
            );
        }
    });
}

fn in_state(ui: &mut Ui, state: &NetInState) {
    match (&state.supply, state.volts) {
        (Some(Supply::On), Some(volts)) => {
            ui.label(volts_words(volts)).on_hover_text("On");
        }
        (Some(Supply::On), None) => {
            ui.label("on")
                .on_hover_text("On, but nothing states the voltage in this state");
        }
        (Some(Supply::Off { reason, .. }), _) => {
            ui.muted_label("off").on_hover_text(reason);
        }
        (Some(Supply::Unknown { reason, .. }), _) => {
            draw::text_or_dash(ui, None, &format!("berc cannot tell: {reason}"));
        }
        (None, _) => {
            draw::text_or_dash(ui, None, "Its boards are taken off, or no power reaches it");
        }
    }
}

/// A limit in volts with what states it, or why it is not known
fn limit(ui: &mut Ui, what: &str, limit: Option<&Fact<f64>>, why_none: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.muted_label(what);
        let text = limit.map(|fact| volts_words(fact.value));
        draw::text_or_dash(ui, text.as_deref(), why_none);
        if let Some(fact) = limit {
            source(ui, &Source::of(fact));
        }
    });
}

/// Whether the input takes the level it gets, in a word
fn verdict(ui: &mut Ui, level: &LineLevel) {
    if level
        .volts_max
        .as_ref()
        .is_some_and(|max| level.volts > max.value)
    {
        ui.badge(
            "too high",
            Tone::Crit,
            "Above the highest voltage the input may see",
        );
    } else if level
        .vih
        .as_ref()
        .is_some_and(|vih| level.volts < vih.value)
    {
        ui.badge("too low", Tone::Crit, "Below what the input takes as high");
    }
    let is_low_kept = match (level.low, &level.vil) {
        (Some(low), Some(vil)) => low <= vil.value,
        _ => true,
    };
    if !is_low_kept {
        let help = "At its full load the output's low level is above what the input takes as low";
        ui.badge("weak low", Tone::Warn, help);
    }
}

/// The high level that each driver gives each input
pub(super) fn levels(ui: &mut Ui, focus: &Focus, levels: &[LineLevel], out: &mut Vec<Request>) {
    if levels.is_empty() {
        return;
    }
    let help = "The level an input gets from an output or a pull-up without load, beside what the input asks for";
    long_list("Levels", levels.len(), help).show(ui, |ui| {
        for (i, level) in levels.iter().enumerate() {
            if i > 0 {
                ui.separator();
            }
            row(
                ui,
                1,
                |ui| {
                    draw::name(ui, focus, &level.receiver, &[], out);
                },
                |ui| {
                    ui.label(volts_words(level.volts))
                        .on_hover_text("The high level it gets without load");
                },
            );
            match &level.driver {
                Some(driver) => leads(ui, focus, "from", driver, out),
                None => {
                    for rail in &level.rails {
                        leads(ui, focus, "pulled up to", rail, out);
                    }
                }
            }
            verdict(ui, level);
            let why = "No part file or logic family states it: an entry in the part database would";
            limit(ui, "High from", level.vih.as_ref(), why);
            limit(ui, "At most", level.volts_max.as_ref(), why);
            if let Some(low) = level.low {
                ui.horizontal(|ui| {
                    ui.muted_label("Low, at the output's full load");
                    ui.label(volts_words(low));
                });
                limit(ui, "Low up to", level.vil.as_ref(), why);
            }
        }
    });
}
