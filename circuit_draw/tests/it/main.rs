//! Drawings of whole circuits: what always holds of a layout, where things stand in small ones, and golden pictures.

mod golden;
mod places;
mod rules;

use circuit_draw::{Layout, Look, Sides, layout};
use circuit_model::id::ObjectId;
use circuit_model::text;
use erc_model::part_circuit::PartCircuit;
use erc_parts::db::{ProjectParts, entries_of};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The circuit of a built-in part
fn builtin(name: &str) -> Arc<PartCircuit> {
    let entry = entries_of(&ProjectParts::new(), &[name]).pop().flatten();
    let entry = entry.unwrap_or_else(|| panic!("no built-in entry for {name}"));
    entry.data.circuit.expect("an entry with a circuit")
}

/// The circuit of a part named `X` from what follows its name in the text form
fn circuit(text: &str) -> PartCircuit {
    let text = format!("[[part]]\nname = \"X\"\n{text}");
    let library = text::read(&text)
        .expect("a circuit in the text form")
        .library;
    let circuit = library.circuits.into_iter().next().expect("one circuit");
    PartCircuit::new(circuit, BTreeMap::new()).expect("repeats that can be written out")
}

/// Each repeat drawn once where that is possible, for all pins
fn folded(circuit: &PartCircuit, sides: &Sides) -> Layout {
    let sides = sides.clone();
    let look = Look {
        sides,
        ..Look::default()
    };
    layout(circuit, &look)
}

/// Every channel of the repeats in `open`
fn opened(circuit: &PartCircuit, sides: &Sides, open: &BTreeSet<ObjectId>) -> Layout {
    let look = Look {
        sides: sides.clone(),
        open: open.clone(),
        ..Look::default()
    };
    layout(circuit, &look)
}
