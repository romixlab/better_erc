//! The details of a pin.

use super::part::{NO_POWER, pin_volts, why_no_net};
use super::parts::{
    NO_NAME, NOT_WRITTEN, facts, gap, known, long_list, name_or_dash, source, stated_by, supply,
    text_from, title, volts_words,
};
use super::query::PinMore;
use super::signal;
use super::source::Source;
use crate::draw;
use crate::session::{Focus, Request};
use crate::views::role_name;
use better_erc::analysis::pins::{Drive, Pin, PinUse};
use better_erc::analysis::value::format_si;
use better_erc::model::part_data::{InnerPull, Level, PullSide, ResetState, WhenOpen};
use better_erc::model::{Fact, Unit};
use better_erc::workspace::query::{LogicLevels, OutputLevel, PartPin, PinFacts};
use egui::{Label, Ui};
use ve_theme::UiExt;
use ve_theme::props::FactsUi;

const NO_LIMIT: &str =
    "No part file states it: an entry for the part in the part database with this figure would";
/// What an input has to take for a 5 V signal
const FIVE_VOLTS: f64 = 5.0;

pub(crate) fn show(
    ui: &mut Ui,
    focus: &Focus,
    pin: &PartPin,
    more: &PinMore,
    out: &mut Vec<Request>,
) {
    let part = &more.part;
    title(ui, &format!("{}.{}", part.name, pin.number), "pin", "");
    facts(ui, |f| {
        f.row("Part", |ui| {
            draw::name(ui, focus, part, &[], out);
        });
        f.row("Name", |ui| {
            draw::text_or_dash(ui, pin.name.as_deref(), NO_NAME);
        });
        f.row("Function", |ui| {
            let why = "The schematic picks no alternate function";
            match &pin.stated {
                Some(stated) => {
                    let from = Source::of(stated);
                    text_from(ui, Some(&stated.value.words()), why, Some(&from));
                }
                None => {
                    draw::text_or_dash(ui, pin.alt.as_deref(), why);
                }
            }
        });
        f.row("Type", |ui| {
            draw::text_or_dash(ui, pin.etype.map(|t| t.name()), NOT_WRITTEN);
        });
        f.row("Net", |ui| {
            name_or_dash(ui, focus, pin.net.as_ref(), why_no_net(pin), out);
        });
        f.row("Voltage", |ui| {
            ui.vertical(|ui| {
                pin_volts(ui, pin, more.volts.as_ref());
                if let Some(volts) = &more.volts {
                    stated_by(ui, focus, volts, out);
                }
            })
        });
        f.row("Supply", |ui| {
            supply(ui, focus, pin.supply.as_ref(), NO_POWER, out)
        });
    });
    let Some(known) = &more.facts else {
        ui.muted_label("Its board is taken off in the state now: All on shows its limits.");
        return;
    };
    gap(ui);
    limits(ui, focus, known, out);
    signal::states(ui, &known.states);
    functions(ui, known, pin);
    signal::levels(ui, focus, &known.levels, out);
}

/// Whether a pin takes or gives a signal, so that levels and limits say something of it
fn is_signal(model: &Pin) -> bool {
    let use_of = model.what.as_ref().map(|fact| fact.value);
    let is_power = matches!(
        use_of,
        Some(PinUse::Supply | PinUse::Ground | PinUse::PowerOutput | PinUse::ExposedPad)
    );
    use_of.is_some() && !is_power
}

/// What the pin takes and gives, each with what states it
fn limits(ui: &mut Ui, focus: &Focus, known_of: &PinFacts, out: &mut Vec<Request>) {
    let Some(model) = &known_of.model else {
        ui.muted_label(
            "The checked variant leaves the part out: nothing is held against its limits.",
        );
        return;
    };
    let supply = known_of.supply.as_ref();
    let volts = supply.and_then(|s| s.volts);
    let logic = known_of.logic.as_ref();
    let family = logic.and_then(|l| l.as_ref().ok());
    let has_signal = is_signal(model);
    let use_of = model.what.as_ref().map(|fact| fact.value);
    let has_limits = has_signal || matches!(use_of, Some(PinUse::Supply | PinUse::PowerOutput));
    let is_known = supply.is_some()
        || model.drive.is_some()
        || [&model.operating_max, &model.abs_max]
            .iter()
            .any(|l| l.is_some())
        || [&model.current_max, &model.sink_current, &model.leakage]
            .iter()
            .any(|l| l.is_some())
        || [
            model.pull.is_some(),
            model.reset.is_some(),
            model.fail_safe.is_some(),
        ]
        .contains(&true)
        || model.when_open.is_some();
    // A ground or a resistor's end has none, and there is nothing to find out
    if !has_limits && !is_known {
        return;
    }
    ui.section_header("Limits and levels", "What the pin does, takes and gives");
    facts(ui, |f| {
        if let Some(supply) = supply {
            f.row("Levels go by", |ui| {
                ui.vertical(|ui| {
                    draw::name(ui, focus, &supply.net, &[], out);
                    let text = supply.volts.map(volts_words);
                    draw::text_or_dash(ui, text.as_deref(), "Nothing states the rail's voltage");
                });
            });
        }
        if has_signal || model.drive.is_some() {
            let why = "Neither the symbol nor a part file says how it drives";
            known(
                f,
                "Drives",
                model.drive.as_ref(),
                |d| drive(*d).to_owned(),
                why,
            );
        }
        levels(f, model, (volts, logic, has_signal));
        let is_shown = |fact: &Option<Fact<Level>>| has_limits || fact.is_some();
        for (name, limit) in [
            ("Works up to", &model.operating_max),
            ("Absolute maximum", &model.abs_max),
        ] {
            if is_shown(limit) {
                known(f, name, limit.as_ref(), |l| level(*l, volts), NO_LIMIT);
            }
        }
        if has_signal {
            let highest = model.highest_volts(volts);
            let tolerance = |max: &f64| match *max >= FIVE_VOLTS {
                true => "yes".to_owned(),
                false => format!("no, up to {}", volts_words(*max)),
            };
            known(f, "Takes 5 V", highest.as_ref(), tolerance, NO_LIMIT);
        }
        let amps = |amps: &f64| format_si(*amps, Unit::Ampere);
        for (name, current) in [
            ("Output current", &model.current_max),
            ("Sinks at 0.4 V", &model.sink_current),
            ("Leakage", &model.leakage),
        ] {
            if current.is_some() {
                known(f, name, current.as_ref(), amps, NO_LIMIT);
            }
        }
        if let Some(family) = family.filter(|_| {
            model
                .drive
                .as_ref()
                .is_some_and(|d| d.value != Drive::Input)
        }) {
            outputs(f, family);
        }
        behaviour(f, model, has_signal);
        if !known_of.at_reset.is_empty() {
            let roles: Vec<&str> = known_of.at_reset.iter().map(|r| role_name(*r)).collect();
            let help = "What the chip uses the pin for from reset on, by the vendor's data";
            f.fact("Role at reset", roles.join(", "), help);
        }
    });
}

/// The input thresholds, by the part file or else the logic family
fn levels(
    f: &mut FactsUi<'_>,
    model: &Pin,
    (volts, logic, has_signal): (Option<f64>, Option<&Result<LogicLevels, String>>, bool),
) {
    let is_output = model.drive.as_ref().is_some_and(|d| {
        matches!(
            d.value,
            Drive::PushPull | Drive::OpenDrain | Drive::OpenSource
        )
    });
    let family = logic.and_then(|l| l.as_ref().ok());
    let why = match logic {
        Some(Err(why)) => why.as_str(),
        _ => NO_LIMIT,
    };
    for (name, own, of_family) in [
        ("High from", &model.vih, family.and_then(|l| l.vih)),
        ("Low up to", &model.vil, family.and_then(|l| l.vil)),
    ] {
        match (own, family.zip(of_family)) {
            (None, Some((family, limit))) if !is_output => {
                f.row(name, |ui| {
                    ui.vertical(|ui| {
                        ui.label(volts_words(limit));
                        ui.muted_label(format!("of {}", family.family))
                            .on_hover_text(&family.doc);
                    });
                });
            }
            (own, _) if own.is_some() || (has_signal && !is_output) => {
                known(f, name, own.as_ref(), |l| level(*l, volts), why);
            }
            _ => {}
        }
    }
}

/// The levels a logic output keeps, by load
fn outputs(f: &mut FactsUi<'_>, family: &LogicLevels) {
    for (name, rows, word) in [
        ("High output", &family.voh, "at least"),
        ("Low output", &family.vol, "at most"),
    ] {
        f.row(name, |ui| {
            if rows.is_empty() {
                let why = format!("The signal level database gives none for {}", family.family);
                draw::text_or_dash(ui, None, &why);
                return;
            }
            ui.vertical(|ui| {
                for OutputLevel { volts, amps } in rows {
                    let load = amps.map_or_else(String::new, |a| {
                        format!(" with {}", format_si(a, Unit::Ampere))
                    });
                    ui.label(format!("{word} {}{load}", volts_words(*volts)));
                }
                ui.muted_label(format!("of {}", family.family))
                    .on_hover_text(&family.doc);
            });
        });
    }
}

/// What the pin does by itself: its pull, open, at reset and with the part off
fn behaviour(f: &mut FactsUi<'_>, model: &Pin, has_signal: bool) {
    if has_signal || model.pull.is_some() {
        let why = "No part file and no known part states a pull inside";
        known(f, "Pull inside", model.pull.as_ref(), pull, why);
    }
    if has_signal || model.reset.is_some() {
        let why = "No part file states what it does until the firmware sets it";
        known(
            f,
            "At reset",
            model.reset.as_ref(),
            |r| reset(*r).to_owned(),
            why,
        );
    }
    if has_signal || model.fail_safe.is_some() {
        let words = |safe: &bool| match safe {
            true => "yes: it takes a signal while the part is off".to_owned(),
            false => "no: a signal feeds the part while it is off".to_owned(),
        };
        known(f, "Fail-safe", model.fail_safe.as_ref(), words, NO_LIMIT);
    }
    if model.when_open.is_some() {
        let words = |open: &WhenOpen| match open {
            WhenOpen::Allowed => "may stay open".to_owned(),
            WhenOpen::Forbidden => "must not stay open".to_owned(),
            WhenOpen::Required => "must stay open".to_owned(),
        };
        known(f, "Unconnected", model.when_open.as_ref(), words, NO_LIMIT);
    }
}

fn drive(drive: Drive) -> &'static str {
    match drive {
        Drive::Input => "never, an input",
        Drive::PushPull => "both ways, push-pull",
        Drive::OpenDrain => "low only, open drain",
        Drive::OpenSource => "high only, open source",
        Drive::Tristate => "both ways or not at all, tri-state",
        Drive::Bidirectional => "as input or output",
    }
}

/// A level in volts, with the share of the supply it is; the share alone where the supply is not known
fn level(level: Level, supply: Option<f64>) -> String {
    let rule = match level {
        Level::Volts(volts) => return volts_words(volts),
        Level::OfSupply(share) => {
            let share = (share * 1000.0).round() / 1000.0;
            format!("{share} x supply")
        }
        Level::AboveSupply(above) if above < 0.0 => {
            format!("supply - {}", volts_words(-above))
        }
        Level::AboveSupply(above) => format!("supply + {}", volts_words(above)),
    };
    match level.volts(supply) {
        Some(volts) => format!("{} ({rule})", volts_words(volts)),
        None => rule,
    }
}

fn pull(pull: &InnerPull) -> String {
    let side = match pull.side {
        PullSide::Up => "up",
        PullSide::Down => "down",
    };
    let ohms = |ohms: f64| format_si(ohms, Unit::Ohm);
    let figure = pull.ohms.as_ref();
    let size = figure.and_then(|r| match (r.min, r.typ, r.max) {
        (_, Some(typ), _) => Some(ohms(typ)),
        (Some(min), None, Some(max)) if min != max => {
            Some(format!("{} to {}", ohms(min), ohms(max)))
        }
        (Some(one), None, _) | (None, None, Some(one)) => Some(ohms(one)),
        (None, None, None) => None,
    });
    size.map_or_else(|| side.to_owned(), |size| format!("{side}, {size}"))
}

fn reset(state: ResetState) -> &'static str {
    match state {
        ResetState::HighZ => "high impedance",
        ResetState::Low => "low",
        ResetState::High => "high",
        ResetState::PullUp => "pulled up",
        ResetState::PullDown => "pulled down",
        ResetState::Analog => "analog",
    }
}

/// What an MCU's pin can do, by the vendor's data
fn functions(ui: &mut Ui, known: &PinFacts, pin: &PartPin) {
    let Some(mcu) = &known.mcu else {
        if known.is_of_mcu && known.model.as_ref().is_some_and(is_signal) {
            ui.add(Label::new("berc has no vendor's data of what this pin can do: only STM32 parts with a full part number have it, for their GPIOs.").wrap());
        }
        return;
    };
    let in_use: Option<String> = match &pin.stated {
        Some(stated) => Some(stated.value.words()),
        None => pin.alt.clone(),
    };
    let help = "The peripherals the pin can be connected to, by the vendor's data; the one in use is marked";
    let title = format!("{} can be", mcu.gpio);
    long_list(&title, mcu.signals.len(), help).show(ui, |ui| {
        for signal in &mcu.signals {
            let name = format!("{}_{}", signal.peripheral, signal.signal);
            super::parts::row(
                ui,
                1,
                |ui| {
                    let is_used = in_use.as_deref().is_some_and(|used| used.contains(&name));
                    ui.horizontal(|ui| {
                        ui.label(&name);
                        if is_used {
                            ui.badge(
                                "in use",
                                ve_theme::Tone::Good,
                                "The function the schematic states",
                            );
                        }
                    });
                },
                |ui| match signal.af {
                    Some(af) => {
                        ui.muted_label(format!("AF{af}"))
                            .on_hover_text("The alternate function number");
                    }
                    None => {
                        ui.muted_label("additional")
                            .on_hover_text("An analog or additional function: it has no number");
                    }
                },
            );
        }
    });
    if let Some(stated) = &pin.stated {
        source(ui, &Source::of(stated));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_says_the_volts_and_the_rule() {
        let share = Level::OfSupply(0.7);
        assert_eq!(level(share, Some(3.3)), "2.31 V (0.7 x supply)");
        assert_eq!(level(share, None), "0.7 x supply");
        let above = Level::AboveSupply(0.3);
        assert_eq!(level(above, Some(3.3)), "3.6 V (supply + 0.3 V)");
        assert_eq!(level(Level::Volts(5.5), None), "5.5 V");
    }
}
