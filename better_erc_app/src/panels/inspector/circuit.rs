//! The "Circuit" section of a chip and of a pin (VIEW-64): the picture of the chip, and the ways inside it, each with its
//! condition, its page and whether it conducts now.

use super::parts::long_list;
use crate::draw;
use crate::session::{Focus, Request};
use crate::views::circuit::picture::{self, Place};
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{CircuitFacts, NoCircuit, WayFact, WayState};
use egui::{Label, Ui};
use ve_theme::{ActionButton, Tone, UiExt};

const HELP: &str = "What is inside the chip, as its part file describes it";
const WAYS_HELP: &str = "The ways between the pins inside the chip, each with its condition";

const OPEN_HELP: &str =
    "Shows the circuit in a tile of its own, which follows the selected chip and the state shown";

/// The section of `item`; `None` for a part that is no chip shows nothing
pub(super) fn section(
    ui: &mut Ui,
    (focus, item): (&Focus, &ItemRef),
    known: Option<&Result<CircuitFacts, NoCircuit>>,
    out: &mut Vec<Request>,
) {
    let Some(known) = known else { return };
    let circuit = match known {
        Ok(circuit) => circuit,
        Err(why) => {
            let (says, would_hold) = without(why);
            ui.muted_label(says).on_hover_text(would_hold);
            return;
        }
    };
    // Not in the list: a chip with many channels has so many ways that their list starts folded
    if let Some(of) = &circuit.picture {
        ui.section_header("Circuit", HELP);
        picture::show(ui, &circuit.entry, of, Place::Panel, |ui| {
            let button = ActionButton::new("Open large", OPEN_HELP);
            if ui.add(button).clicked() {
                out.push(Request::OpenCircuit(item.clone()));
            }
        });
    }
    let count = circuit.ways.len() + circuit.stopped.len();
    long_list("Ways inside", count, WAYS_HELP).show(ui, |ui| {
        for way in &circuit.ways {
            show_way(ui, focus, way, &circuit.order_codes, out);
        }
        for stop in &circuit.stopped {
            ui.add(Label::new(format!("Not known: {stop}")).wrap())
                .on_hover_text(
                    "What this element joins is not followed, so nothing is concluded from it.",
                );
        }
        ui.muted_label(format!("From {} in {}", circuit.entry, circuit.file));
    });
}

/// That there is no circuit, for who reads a board, and for the hover text which file would hold it
fn without(why: &NoCircuit) -> (&'static str, String) {
    const NOT_KNOWN: &str = "The circuit inside is not known.";
    match why {
        NoCircuit::Entry { file, entry } => (
            NOT_KNOWN,
            format!("[part.circuit] of {entry} in {file} would hold it."),
        ),
        NoCircuit::NoEntry => (
            NOT_KNOWN,
            "No part file has an entry for this part. An entry with a [part.circuit] would hold it."
                .to_owned(),
        ),
        NoCircuit::OtherPins { file, entry } => (
            "The circuit inside is not known: the described one has other pins.",
            format!("[part.circuit] of {entry} in {file} names no pin of the symbol."),
        ),
    }
}

fn show_way(
    ui: &mut Ui,
    focus: &Focus,
    way: &WayFact,
    order_codes: &[String],
    out: &mut Vec<Request>,
) {
    const NOW: &str = "In the state shown";
    ui.horizontal_wrapped(|ui| {
        draw::name(ui, focus, &way.pins.0, &[], out);
        draw::name(ui, focus, &way.pins.1, &[], out);
        match &way.conducts {
            WayState::Closed => ui.badge("conducts", Tone::Neutral, NOW),
            WayState::Open(_) => ui.badge("open", Tone::Neutral, NOW),
            WayState::NotKnown(_) => ui.badge("not known", Tone::Neutral, NOW),
        };
    });
    ui.add(Label::new(&way.text).wrap());
    match &way.conducts {
        WayState::Closed => {}
        WayState::Open(why) => {
            ui.muted_label(format!("Open now: {why}"));
        }
        WayState::NotKnown(why) => {
            ui.muted_label(format!("Not known: {why}"));
        }
    }
    page(ui, way, order_codes, out);
}

/// The page that states a way. A click opens the datasheet from the library, which finds it by the order codes.
fn page(ui: &mut Ui, way: &WayFact, order_codes: &[String], out: &mut Vec<Request>) {
    if !way.doc.is_empty() {
        if order_codes.is_empty() {
            ui.muted_label(way.doc.as_str()).on_hover_text(
                "No field of the part names an order code, which the library finds the datasheet by.",
            );
        } else {
            let codes = order_codes.join(", ");
            let help = format!("Opens the document of {codes} in the mx3 library");
            if ui.link(way.doc.as_str()).on_hover_text(help).clicked() {
                out.push(Request::OpenDatasheet(order_codes.to_vec()));
            }
        }
    }
    if way.is_from_figure {
        ui.muted_label("Only a block diagram shows it: an estimate");
    }
}
