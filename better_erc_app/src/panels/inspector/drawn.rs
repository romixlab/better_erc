//! The details of a drawn thing: a segment of a wire, a label, a bus, a text.

use super::parts::{facts, gap, list, long_list, title};
use super::query::Clicked;
use super::sheet::{self, named_list};
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::model::LabelKind;
use better_erc::workspace::DrawnKind;
use better_erc::workspace::query::{BusFacts, DrawnFacts, LabelFacts, LineFacts, Named};
use egui::{Label, Ui};
use ve_theme::props::FactsUi;
use ve_theme::{ActionButton, UiExt};

/// One that stands for nothing else
pub(super) fn show(ui: &mut Ui, focus: &Focus, drawn: &Clicked, out: &mut Vec<Request>) {
    title(ui, (drawn.detail.kind.title(), None), "drawn item", "");
    details(ui, focus, drawn, out);
}

/// Those that were clicked to select the item above them
pub(super) fn clicked(ui: &mut Ui, focus: &Focus, drawn: &[Clicked], out: &mut Vec<Request>) {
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
fn drawn_title(drawn: &Clicked) -> String {
    match &drawn.detail.field {
        Some(field) => format!("{} {field}", drawn.detail.kind.title()),
        None => drawn.detail.kind.title().to_owned(),
    }
}

fn details(ui: &mut Ui, focus: &Focus, clicked: &Clicked, out: &mut Vec<Request>) {
    let Clicked {
        detail: drawn,
        facts: known,
    } = clicked;
    let is_note = matches!(
        drawn.kind,
        DrawnKind::Text | DrawnKind::TextBox | DrawnKind::Cell
    );
    if is_note && !drawn.text.is_empty() {
        // The whole text over its lines, to select and copy
        ve_basics::copyable(ui, |ui| ui.add(Label::new(&drawn.text).wrap()));
    }
    facts(ui, |f| {
        if !is_note && !drawn.text.is_empty() {
            f.fact("Text", &drawn.text, "As the sheet shows it");
        }
        if let Some(label) = &known.label {
            label_facts(f, label);
        }
        if let Some(line) = &known.line {
            line_facts(f, line);
        }
        if let Some((net, members)) = &drawn.net {
            f.row("Net", |ui| {
                draw::name(ui, focus, net, members, out);
            });
        }
        if let Some(pin) = &known.sheet_pin {
            sheet::sides(f, focus, pin, out);
        }
        if drawn.kind == DrawnKind::NoConnect {
            f.row("Pin", |ui| match &known.no_connect {
                Some(pin) => {
                    draw::name(ui, focus, pin, &[], out);
                }
                None => {
                    let why = "It is on no pin: a flag beside a pin does nothing";
                    draw::text_or_dash(ui, None, why);
                }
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
        if let Some(page) = &known.page {
            sheet::page(f, page);
        }
    });
    if let Some(bus) = &known.bus {
        bus_facts(ui, focus, bus, out);
    }
    if let Some(label) = &known.label {
        places(ui, focus, label, out);
    }
    named(ui, focus, known, out);
}

/// The items a text names, and the addresses in it
fn named(ui: &mut Ui, focus: &Focus, known: &DrawnFacts, out: &mut Vec<Request>) {
    let help = "The parts, pins and nets of this board that the text names";
    named_list(ui, focus, ("Names", help), &known.mentions, out);
    for link in &known.links {
        web_link(ui, link);
    }
}

/// A web address that opens in the browser on a click; it is http or https
pub(super) fn web_link(ui: &mut Ui, address: &str) {
    let help = format!("Opens {address} in the browser");
    if ui.add(ActionButton::new(address, help)).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(address));
    }
}

fn kind_words(kind: LabelKind) -> &'static str {
    match kind {
        LabelKind::Local => "local, for its sheet",
        LabelKind::Global => "global, for every sheet",
        LabelKind::Hierarchical => "hierarchical, to the pin of its sheet's symbol",
        LabelKind::SheetPin => "sheet pin, to the hierarchical label inside",
        LabelKind::Power => "power symbol, for every sheet",
        LabelKind::LocalPower => "local power symbol, for its sheet",
        LabelKind::Directive => "directive",
    }
}

fn label_facts(f: &mut FactsUi<'_>, label: &LabelFacts) {
    f.fact("Kind", kind_words(label.kind), "How far the name reaches");
    // A sheet pin says its direction with its two sides
    if let Some(shape) = label
        .shape
        .as_ref()
        .filter(|_| label.kind != LabelKind::SheetPin)
    {
        f.fact(
            "Direction",
            shape.replace('_', " "),
            "The shape of its flag",
        );
    }
    if label.is_dangling {
        f.row("Attached", |ui| {
            ui.badge(
                "to nothing",
                ve_theme::Tone::Warn,
                "No wire or pin is at its point",
            );
        });
    }
}

/// The other labels of the same name
fn places(ui: &mut Ui, focus: &Focus, label: &LabelFacts, out: &mut Vec<Request>) {
    if label.places.is_empty() {
        ui.muted_label("No other label has this name.");
        return;
    }
    let help = "The other labels, power symbols and sheet pins of this name; a click selects one on its sheet";
    long_list("Same name", label.places.len(), help).show(ui, |ui| {
        for place in &label.places {
            ui.horizontal_wrapped(|ui| {
                let on = &place.sheet;
                // The label itself where it is drawn, else its sheet
                let item = place.drawn.clone().unwrap_or_else(|| on.item.clone());
                let name = on.name.clone();
                draw::name(ui, focus, &Named { item, name }, &[], out);
                ui.muted_label(place.kind.name().replace('_', " "));
                if let Some(net) = &place.other_net {
                    ui.muted_label("another net:");
                    draw::name(ui, focus, net, &[], out);
                }
            });
        }
    });
}

/// `12.7 mm`
fn millimetres(nanometres: f64) -> String {
    let text = format!("{:.3}", nanometres / 1e6);
    format!("{} mm", text.trim_end_matches('0').trim_end_matches('.'))
}

fn line_facts(f: &mut FactsUi<'_>, line: &LineFacts) {
    if let Some(length) = line.length {
        f.fact(
            "Length",
            millimetres(length),
            "Of this segment, from end to end",
        );
    }
    if let Some((width, height)) = line.size {
        f.fact("Shape", &line.shape, "It means nothing electrical");
        let size = format!(
            "{} x {}",
            millimetres(width as f64),
            millimetres(height as f64)
        );
        f.fact("Size", size, "Width and height");
    }
    let stroke = &line.stroke;
    let mut own: Vec<String> = Vec::new();
    if stroke.width > 0 {
        own.push(millimetres(stroke.width as f64));
    }
    if !matches!(stroke.style.as_str(), "" | "default") {
        own.push(stroke.style.replace('_', " "));
    }
    own.extend(
        stroke
            .colour
            .map(|c| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)),
    );
    let style = match own.is_empty() {
        true => "of the theme".to_owned(),
        false => own.join(", "),
    };
    f.fact(
        "Line",
        style,
        "Its own width, style and colour, else those of the theme",
    );
    if let Some(c) = line.fill {
        let text = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
        f.fact("Fill", text, "The colour inside");
    }
}

/// The nets of a bus
fn bus_facts(ui: &mut Ui, focus: &Focus, bus: &BusFacts, out: &mut Vec<Request>) {
    if bus.names.is_empty() {
        let why =
            "Its nets are not known: no label on it names them. A label such as D[0..7] would.";
        ui.add(Label::new(why).wrap());
        return;
    }
    facts(ui, |f| {
        f.fact(
            "Bus",
            bus.names.join(", "),
            "The labels and sheet pins on it",
        );
        for (alias, members) in &bus.aliases {
            f.fact(alias, members.join(" "), "What the bus alias stands for");
        }
    });
    let help = "The nets the bus carries";
    long_list("Nets in the bus", bus.members.len(), help).show(ui, |ui| {
        for member in &bus.members {
            ui.horizontal_wrapped(|ui| match &member.net {
                Some(net) => {
                    draw::name(ui, focus, net, &[], out);
                    if net.name != member.name {
                        ui.muted_label(format!("as {}", member.name));
                    }
                }
                None => {
                    ui.label(&member.name);
                    ui.muted_label("no net of this name").on_hover_text(
                        "No label here or in a sheet its pins lead to takes this line out",
                    );
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_is_in_millimetres() {
        assert_eq!(millimetres(12_700_000.0), "12.7 mm");
        assert_eq!(millimetres(10_000_000.0), "10 mm");
    }
}
