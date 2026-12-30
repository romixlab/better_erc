//! The details of a sheet, of the pins of its symbol, and of a title block.

use super::parts::{facts, gap, long_list, name_or_dash, title};
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::workspace::query::{Named, PageFacts, SheetFacts, SheetPinFacts};
use egui::{Label, Ui};
use ve_theme::props::FactsUi;

const CARRIES_BUS: &str = "It carries a bus: a click on the pin itself lists the nets in it";
const NOT_FILLED: &str = "The title block leaves it empty";

pub(super) fn show(ui: &mut Ui, focus: &Focus, sheet: &SheetFacts, out: &mut Vec<Request>) {
    title(
        ui,
        (&sheet.sheet.name, Some(&sheet.sheet.item)),
        "sheet",
        "",
    );
    facts(ui, |f| {
        f.fact("File", &sheet.file, "Relative to the project directory");
        f.fact(
            "Path",
            &sheet.path,
            "As KiCad shows it, and the start of its nets' names",
        );
        f.row("In", |ui| {
            name_or_dash(
                ui,
                focus,
                sheet.parent.as_ref(),
                "It is the root sheet",
                out,
            );
        });
        match &sheet.page {
            Some(own) => page(f, own),
            None => f.row("Page", |ui| {
                draw::text_or_dash(ui, None, "The source has no drawings");
            }),
        }
    });
    gap(ui);
    if !sheet.pins.is_empty() {
        let help = "The pins of its symbol, with the nets on both sides";
        long_list("Sheet pins", sheet.pins.len(), help).show(ui, |ui| {
            for pin in &sheet.pins {
                ui.label(&pin.name);
                facts(ui, |f| sides(f, focus, pin, out));
            }
        });
    }
    for (name, items, help) in [
        ("Sheets in it", &sheet.children, "The sheets one level down"),
        (
            "Same file",
            &sheet.same_file,
            "The other places of its sheet file: a change is in all of them",
        ),
        ("Parts", &sheet.parts, "The parts with a unit on it"),
    ] {
        named_list(ui, focus, (name, help), items, out);
    }
}

/// A list of items to click, over as many lines as they take; nothing for none
pub(super) fn named_list(
    ui: &mut Ui,
    focus: &Focus,
    (name, help): (&str, &str),
    items: &[Named],
    out: &mut Vec<Request>,
) {
    if items.is_empty() {
        return;
    }
    long_list(name, items.len(), help).show(ui, |ui| {
        draw::names(ui, focus, items.iter().map(|item| (item, &[][..])), out);
    });
}

/// The net outside and inside of a sheet pin
pub(super) fn sides(
    f: &mut FactsUi<'_>,
    focus: &Focus,
    pin: &SheetPinFacts,
    out: &mut Vec<Request>,
) {
    if let Some(shape) = &pin.shape {
        f.fact(
            "Direction",
            shape.replace('_', " "),
            "As the sheet pin has it",
        );
    }
    f.row("Net outside", |ui| {
        let why = match pin.is_bus {
            true => CARRIES_BUS,
            false => "Nothing is connected to the pin on the sheet that shows it",
        };
        name_or_dash(ui, focus, pin.outside.as_ref(), why, out);
    });
    f.row("Net inside", |ui| match &pin.inside {
        Ok(net) => {
            let why = match pin.is_bus {
                true => CARRIES_BUS,
                false => "Nothing is connected to the hierarchical label",
            };
            name_or_dash(ui, focus, net.as_ref(), why, out);
        }
        Err(why) => {
            ui.add(Label::new(why).wrap());
        }
    });
}

/// The page and the title block
pub(super) fn page(f: &mut FactsUi<'_>, page: &PageFacts) {
    f.row("Page", |ui| {
        let number = Some(page.number.as_str()).filter(|n| !n.is_empty());
        let text = number.map(|n| format!("{n} of {}", page.count));
        draw::text_or_dash(ui, text.as_deref(), "The sheet has no page number");
    });
    f.fact("Paper", &page.paper, "The size of the sheet");
    let block = &page.title_block;
    for (name, text) in [
        ("Title", &block.title),
        ("Date", &block.date),
        ("Revision", &block.rev),
        ("Company", &block.company),
    ] {
        f.row(name, |ui| {
            let text = Some(text.as_str()).filter(|t| !t.is_empty());
            draw::text_or_dash(ui, text, NOT_FILLED);
        });
    }
    for (number, text) in block.comments.iter().filter(|(_, text)| !text.is_empty()) {
        f.row(format!("Comment {number}"), |ui| {
            ui.add(Label::new(text).wrap());
        });
    }
}
