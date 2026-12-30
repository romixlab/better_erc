//! The details of a part.

use super::circuit;
use super::drawn::web_link;
use super::parts::{
    NO_NAME, NOT_WRITTEN, facts, gap, list, long_list, name_or_dash, row, said_by, source, supply,
    text_from, title, volts_words,
};
use super::query::{PartMore, Statement};
use super::source::Source;
use crate::draw;
use crate::session::{Focus, Request};
use crate::views::sheet;
use better_erc::lookup::NetPower;
use better_erc::workspace::query::{Named, PartDetail, PartFacts, PartPin, Rating};
use egui::{Label, Ui};
use ve_theme::props::FactsUi;
use ve_theme::{ActionButton, Tone, UiExt};

const NO_RAIL: &str = "berc knows of no rail that supplies it";
pub(super) const NO_POWER: &str = "On ground, or on a net no power reaches";

pub(crate) fn show(
    ui: &mut Ui,
    focus: &Focus,
    part: &PartDetail,
    more: &PartMore,
    out: &mut Vec<Request>,
) {
    let row = &part.row;
    title(ui, (&row.part.name, Some(&row.part.item)), "part", "");
    if !row.fitted {
        let help = "The checked variant leaves it out";
        ui.badge("not fitted", Tone::Neutral, help);
    }
    let from = |field: &str| more.fields.iter().find(|f| f.name == field);
    facts(ui, |f| {
        f.row("Class", |ui| {
            draw::part_type(ui, row.kind);
            let why = "berc does not know what it is";
            text_from(ui, row.class.as_deref(), why, more.class_from.as_ref());
        });
        f.row("Value", |ui| {
            let source = from("Value").map(|f| &f.source);
            text_from(ui, row.value.as_deref(), NOT_WRITTEN, source);
        });
        f.row("Order code", |ui| order_codes(ui, more));
        f.row("Footprint", |ui| {
            let source = from("Footprint").map(|f| &f.source);
            text_from(ui, row.footprint.as_deref(), NOT_WRITTEN, source);
        });
        f.row("Symbol", |ui| {
            draw::text_or_dash(ui, Some(&part.symbol), NOT_WRITTEN);
        });
        f.row("Sheet", |ui| sheet(ui, &row.sheet));
        f.row("Supply", |ui| {
            supply(ui, focus, row.supply.as_ref(), NO_RAIL, out)
        });
        f.row("Rails", |ui| {
            if row.rails.is_empty() {
                draw::text_or_dash(ui, None, NO_RAIL);
            }
            ui.vertical(|ui| {
                for rail in &row.rails {
                    draw::name(ui, focus, rail, &[], out);
                }
            });
        });
        f.row("Datasheet", |ui| datasheet(ui, more, out));
        if let Some(known) = &more.facts {
            f.row("Part data", |ui| {
                let why = "It has no entry for the part: one would give its limits and levels";
                draw::text_or_dash(ui, known.entry.as_deref(), why);
            });
            roles(f, focus, known, out);
        }
    });
    gap(ui);
    match &more.facts {
        Some(known) => {
            ratings(ui, known);
            units(ui, focus, known, out);
        }
        None => {
            ui.muted_label("Its board is taken off in the state now: All on shows its ratings.");
        }
    }
    circuit::section(ui, (focus, &part.row.part.item), more.circuit.as_ref(), out);
    long_list("Pins", part.pins.len(), "The part's pins and their nets").show(ui, |ui| {
        for pin in &part.pins {
            part_pin(ui, focus, pin, more.volts.get(&pin.item), out);
        }
    });
}

/// Every field of the part as it is written
pub(crate) fn fields(ui: &mut Ui, more: &PartMore) {
    let help = "Every field of the symbol, as the checked variant has it";
    list("Fields", more.fields.len(), help)
        .default_open(false)
        .show(ui, |ui| {
            facts(ui, |f| {
                for field in &more.fields {
                    let from = format!("{}\n{}", field.source.words, field.source.detail);
                    match field.value.is_empty() {
                        true => f.row(&field.name, |ui| {
                            draw::text_or_dash(ui, None, "The field is empty");
                        }),
                        false => {
                            f.fact(&field.name, &field.value, from);
                        }
                    }
                }
            });
        });
}

/// Opens the datasheet, only on a click: from the library by the order codes, or at the address the part gives
fn datasheet(ui: &mut Ui, more: &PartMore, out: &mut Vec<Request>) {
    let codes: Vec<String> = more.order_codes.iter().map(|c| c.code.clone()).collect();
    let why = "No field of the part names an order code, which the library finds the datasheet by";
    let help = format!(
        "Opens the document of {} in the mx3 library",
        codes.join(", ")
    );
    ui.vertical(|ui| {
        let open = ActionButton::new("Open document", help);
        if ui.add(open.disabled_because(codes.is_empty().then_some(why))).clicked() {
            out.push(Request::OpenDatasheet(codes));
        }
        let field = more.fields.iter().find(|f| f.name == "Datasheet");
        let text = field.map(|f| f.value.trim()).filter(|text| !matches!(*text, "" | "~"));
        match text {
            Some(text) if is_web(text) => web_link(ui, text),
            Some(text) => {
                ui.add(Label::new(text).wrap()).on_hover_text(
                    "The Datasheet field. It is no http or https address, so it does not open from here.",
                );
            }
            None => {
                ui.muted_label("The Datasheet field is empty");
            }
        }
    });
}

/// Whether a text is one http or https address and nothing else
fn is_web(text: &str) -> bool {
    let has_scheme = ["http://", "https://"]
        .iter()
        .any(|s| text.strip_prefix(s).is_some_and(|rest| !rest.is_empty()));
    has_scheme && !text.contains(char::is_whitespace)
}

/// What a passive is for
fn roles(f: &mut FactsUi<'_>, focus: &Focus, known: &PartFacts, out: &mut Vec<Request>) {
    if !known.has_roles && known.roles.is_empty() {
        return;
    }
    f.row("Role", |ui| {
        if known.roles.is_empty() {
            draw::text_or_dash(ui, None, "berc finds no role for it in the circuit");
        }
        ui.vertical(|ui| {
            for role in &known.roles {
                text_from(
                    ui,
                    Some(&role.role.value),
                    "",
                    Some(&Source::of(&role.role)),
                );
                if !role.serves.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.muted_label("for");
                        for served in &role.serves {
                            draw::name(ui, focus, served, &[], out);
                        }
                    });
                }
            }
        });
    });
}

/// The ratings of the part, each next to what the board puts on it
fn ratings(ui: &mut Ui, known: &PartFacts) {
    if known.ratings.is_empty() {
        let why = match &known.entry {
            Some(_) => {
                "The part database has no rating of the whole part. Its pins have the limits it states."
            }
            None => {
                "Its ratings are not known: the part database and the parts snapshot have no entry for it. An order code they know would give them."
            }
        };
        ui.add(Label::new(why).wrap());
        return;
    }
    let help = "What the part is made for, with what states it, next to what the board puts on it";
    long_list("Ratings", known.ratings.len(), help).show(ui, |ui| {
        facts(ui, |f| {
            for rating in &known.ratings {
                f.row(&rating.name, |ui| {
                    ui.vertical(|ui| one_rating(ui, rating));
                });
            }
        });
    });
}

fn one_rating(ui: &mut Ui, rating: &Rating) {
    match &rating.value {
        Ok(fact) => {
            let label = ui.add(Label::new(&fact.value).wrap());
            if !rating.help.is_empty() {
                label.on_hover_text(&rating.help);
            }
            source(ui, &Source::of(fact));
        }
        Err(why) => {
            draw::text_or_dash(ui, None, why);
        }
    }
    for other in &rating.conflicts {
        ui.horizontal_wrapped(|ui| {
            ui.badge("but", Tone::Warn, "Another source says otherwise");
            ui.label(&other.value);
            source(ui, &Source::of(other));
        });
    }
    match &rating.on_board {
        Some(Ok(on_board)) => {
            ui.horizontal_wrapped(|ui| {
                ui.muted_label("on the board");
                ui.label(&on_board.text).on_hover_text(&on_board.how);
                if on_board.is_outside {
                    ui.badge(
                        "outside",
                        Tone::Crit,
                        "The board puts more on it than its rating",
                    );
                }
            });
        }
        Some(Err(why)) => {
            ui.horizontal(|ui| {
                ui.muted_label("on the board");
                draw::text_or_dash(ui, None, why);
            });
        }
        None => {}
    }
}

/// The units of a part of several, each with its sheet
fn units(ui: &mut Ui, focus: &Focus, known: &PartFacts, out: &mut Vec<Request>) {
    if known.units.len() < 2 {
        return;
    }
    let help = "The units of the part and the sheet each is on";
    long_list("Units", known.units.len(), help).show(ui, |ui| {
        for (unit, sheet) in &known.units {
            ui.horizontal(|ui| {
                ui.label(format!("Unit {unit} on"));
                draw::name(ui, focus, sheet, &[], out);
            });
        }
    });
}

fn order_codes(ui: &mut Ui, more: &PartMore) {
    if more.order_codes.is_empty() {
        draw::text_or_dash(ui, None, "No field of the part names one");
    }
    ui.vertical(|ui| {
        for code in &more.order_codes {
            draw::text_or_dash(ui, Some(&code.code), NOT_WRITTEN);
            if let Some(maker) = &code.maker {
                ui.muted_label(maker).on_hover_text("Its maker");
            }
            if let Some(from) = &code.source {
                source(ui, from);
            }
        }
    });
}

/// `3 SDA (I2C1_SDA)` over the net, with the supply over the voltage
fn part_pin(
    ui: &mut Ui,
    focus: &Focus,
    pin: &PartPin,
    volts: Option<&Statement>,
    out: &mut Vec<Request>,
) {
    let number = Named {
        item: pin.item.clone(),
        name: pin.number.clone(),
    };
    row(
        ui,
        2,
        |ui| {
            ui.horizontal(|ui| {
                draw::name(ui, focus, &number, &[], out);
                let function = match &pin.stated {
                    Some(stated) => Some(stated.value.words()),
                    None => pin.alt.clone(),
                };
                let name = match (&pin.name, &function) {
                    (Some(name), Some(alt)) if name != alt => Some(format!("{name} as {alt}")),
                    (name, function) => function.clone().or_else(|| name.clone()),
                };
                draw::text_or_dash(ui, name.as_deref(), NO_NAME);
                if let Some(stated) = &pin.stated {
                    source(ui, &Source::of(stated));
                }
            });
            name_or_dash(ui, focus, pin.net.as_ref(), why_no_net(pin), out);
        },
        |ui| {
            if pin.supply.is_some() {
                draw::supply(ui, pin.supply.as_ref());
            } else {
                draw::text_or_dash(ui, None, NO_POWER);
            }
            pin_volts(ui, pin, volts);
        },
    );
}

pub(super) fn pin_volts(ui: &mut Ui, pin: &PartPin, volts: Option<&Statement>) {
    match (volts, pin.power) {
        (_, Some(NetPower::Ground)) => {
            ui.label("0 V").on_hover_text("Ground");
        }
        (Some(volts), Some(NetPower::Rail { .. })) => {
            ui.label(volts_words(volts.span.nominal))
                .on_hover_text(said_by(volts));
        }
        (_, Some(NetPower::Rail { .. })) => {
            draw::text_or_dash(ui, None, "Nothing states the rail's voltage");
        }
        _ => {
            draw::text_or_dash(ui, None, "A signal has no nominal voltage");
        }
    }
}

pub(super) fn why_no_net(pin: &PartPin) -> &'static str {
    match pin.no_connect {
        true => "Marked as not connected",
        false => "On no net",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_open() {
        assert!(is_web("https://example.com/a.pdf"));
        assert!(is_web("http://example.com"));
        for text in [
            "file:///etc/passwd",
            "https://",
            "javascript:x",
            "see https://a.b",
            "a.pdf",
        ] {
            assert!(!is_web(text), "{text}");
        }
    }
}
