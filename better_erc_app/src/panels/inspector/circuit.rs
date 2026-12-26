//! The "Circuit" section of a chip and of a pin (VIEW-64): the ways inside it, each with its condition and whether it
//! conducts now.

use super::parts::long_list;
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::workspace::query::{CircuitFacts, NoCircuit, WayFact, WayState};
use egui::{Label, Ui};
use ve_theme::{Tone, UiExt};

const HELP: &str = "The ways between the pins inside the chip, as its part file describes them";

/// The section; `None` for a part that is no chip shows nothing
pub(super) fn section(
    ui: &mut Ui,
    focus: &Focus,
    known: Option<&Result<CircuitFacts, NoCircuit>>,
    out: &mut Vec<Request>,
) {
    let Some(known) = known else { return };
    let circuit = match known {
        Ok(circuit) => circuit,
        Err(why) => {
            ui.section_header("Circuit", HELP);
            ui.add(Label::new(without(why)).wrap());
            return;
        }
    };
    let count = circuit.ways.len() + circuit.stopped.len();
    long_list("Circuit", count, HELP).show(ui, |ui| {
        for way in &circuit.ways {
            show_way(ui, focus, way, out);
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

/// Why there is no circuit, and what would hold it
fn without(why: &NoCircuit) -> String {
    match why {
        NoCircuit::Entry { file, entry } => {
            format!("Not described: [part.circuit] of {entry} in {file} would hold it.")
        }
        NoCircuit::NoEntry => {
            "Not described: no part file has an entry for the part, and an entry's [part.circuit] would hold it."
                .to_owned()
        }
        NoCircuit::OtherPins { file, entry } => {
            format!("The circuit of {entry} in {file} names no pin of this symbol.")
        }
    }
}

fn show_way(ui: &mut Ui, focus: &Focus, way: &WayFact, out: &mut Vec<Request>) {
    ui.horizontal_wrapped(|ui| {
        draw::name(ui, focus, &way.pins.0, &[], out);
        draw::name(ui, focus, &way.pins.1, &[], out);
        match &way.conducts {
            WayState::Closed => ui.badge("conducts", Tone::Neutral, "In the state shown"),
            WayState::Open => ui.badge("open", Tone::Neutral, "In the state shown"),
            WayState::NotKnown(why) => ui.badge("not known", Tone::Neutral, why.as_str()),
        };
    });
    let from = match way.is_from_figure {
        true => format!("{}, a block diagram: an estimate", way.doc),
        false => way.doc.clone(),
    };
    ui.add(Label::new(&way.text).wrap()).on_hover_text(from);
}
