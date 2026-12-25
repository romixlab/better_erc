//! The details of a drawn thing: a segment of a wire, a label, a text.

use super::parts::{facts, gap, list, title};
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::workspace::query::DrawnDetail;
use egui::Ui;

/// One that stands for nothing else
pub(super) fn show(ui: &mut Ui, focus: &Focus, drawn: &DrawnDetail, out: &mut Vec<Request>) {
    title(ui, drawn.kind.title(), "drawn item", "");
    details(ui, focus, drawn, out);
}

/// Those that were clicked to select the item above them
pub(super) fn clicked(ui: &mut Ui, focus: &Focus, drawn: &[DrawnDetail], out: &mut Vec<Request>) {
    if drawn.is_empty() {
        return;
    }
    gap(ui);
    let help = "What was clicked on the sheet to select it";
    list("Clicked on the sheet", drawn.len(), help).show(ui, |ui| {
        for (i, one) in drawn.iter().enumerate() {
            ui.push_id(i, |ui| {
                ui.label(drawn_title(one));
                details(ui, focus, one, out);
            });
        }
    });
}

/// `field Value`, `wire`
fn drawn_title(drawn: &DrawnDetail) -> String {
    match &drawn.field {
        Some(field) => format!("{} {field}", drawn.kind.title()),
        None => drawn.kind.title().to_owned(),
    }
}

fn details(ui: &mut Ui, focus: &Focus, drawn: &DrawnDetail, out: &mut Vec<Request>) {
    facts(ui, |f| {
        if !drawn.text.is_empty() {
            f.fact("Text", &drawn.text, "As the sheet shows it");
        }
        if let Some((net, members)) = &drawn.net {
            f.row("Net", |ui| {
                draw::name(ui, focus, net, members, out);
            });
        }
        if let Some(of) = &drawn.of {
            f.row("Belongs to", |ui| {
                draw::name(ui, focus, of, &[], out);
            });
        }
        f.row("Sheet", |ui| {
            draw::name(ui, focus, &drawn.sheet, &[], out);
        });
    });
}
