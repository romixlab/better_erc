//! The details of a pin.

use super::part::{NO_POWER, pin_volts, why_no_net};
use super::parts::{
    NO_NAME, NOT_WRITTEN, facts, name_or_dash, stated_by, supply, text_from, title,
};
use super::query::Statement;
use super::source::Source;
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::workspace::query::{Named, PartPin};
use egui::Ui;

pub(crate) fn show(
    ui: &mut Ui,
    focus: &Focus,
    pin: &PartPin,
    part: &Named,
    volts: Option<&Statement>,
    out: &mut Vec<Request>,
) {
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
                pin_volts(ui, pin, volts);
                if let Some(volts) = volts {
                    stated_by(ui, focus, volts, out);
                }
            })
        });
        f.row("Supply", |ui| {
            supply(ui, focus, pin.supply.as_ref(), NO_POWER, out)
        });
    });
}
