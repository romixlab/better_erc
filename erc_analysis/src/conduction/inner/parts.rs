//! Nested parts put in place: a circuit that uses another one becomes one circuit.

use super::{ElementRef, Stop};
use circuit_model::id::Ref;
use circuit_model::kinds::Body;
use erc_model::part_circuit::PartCircuit;

/// The circuit with its nested parts in place, and those that are not. None is: each stops the reduction where it is.
pub(super) fn in_place(circuit: &PartCircuit) -> (PartCircuit, Vec<Stop>) {
    let stops = circuit.flat().objects.iter().filter_map(|object| {
        let Body::Part(part) = &object.body else {
            return None;
        };
        let what = if part.circuit.is_empty() {
            &part.part
        } else {
            &part.circuit
        };
        Some(Stop {
            element: ElementRef::of(object),
            why: format!("what is inside {what} is not followed"),
            nodes: part.pins.iter().filter_map(|(_, r)| Ref::id(r)).collect(),
        })
    });
    let stops = stops.collect();
    (circuit.clone(), stops)
}
