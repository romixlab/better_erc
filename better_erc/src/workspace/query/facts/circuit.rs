//! The inside of a chip on the board (VIEW-64): each way between its pins with its condition, and whether it conducts in
//! the state shown.

use crate::workspace::ItemRef;
use crate::workspace::query::{Named, On, Selection};
use erc_analysis::power_states::{Conducts, Graph};
use erc_model::{PartId, PinId, Subject};

/// The circuit of a part, or of one of its pins
#[derive(Clone, Debug, PartialEq)]
pub struct CircuitFacts {
    /// The part file and the entry that hold it (`aos/aoz1375di.toml`, `AOZ1375DI`)
    pub file: String,
    pub entry: String,
    pub ways: Vec<WayFact>,
    /// What the reduction stopped at, with why
    pub stopped: Vec<String>,
}

/// One way between two pins
#[derive(Clone, Debug, PartialEq)]
pub struct WayFact {
    /// A diode conducts from the first to the second
    pub pins: (Named, Named),
    /// `switch, 278 mΩ, closed while VPWR has its supply`
    pub text: String,
    /// Whether it conducts in the chosen state
    pub conducts: WayState,
    /// The page that states it
    pub doc: String,
    /// Only a block diagram shows it
    pub is_from_figure: bool,
}

/// Whether a way conducts
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WayState {
    Closed,
    Open,
    /// With the reason
    NotKnown(String),
}

/// Why a part shows no circuit
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoCircuit {
    /// This entry of a part file has none
    Entry { file: String, entry: String },
    /// No part file has an entry for it
    NoEntry,
    /// The entry's circuit names no pin of the symbol
    OtherPins { file: String, entry: String },
}

impl Selection {
    /// The circuit of the part `item` names, or for a pin the ways and stops at that pin; the outer `None` when `item` is
    /// neither on a selected board
    pub fn circuit_facts(&self, item: &ItemRef) -> Option<Result<CircuitFacts, NoCircuit>> {
        let (selected, subject) = self.find(item)?;
        let on = selected.circuit(subject.board())?;
        let (part, pin) = match subject {
            Subject::Part(board, own) => (on.circuit.part(board, own)?, None),
            Subject::Pin(board, own) => {
                let pin = on.circuit.pin(board, own)?;
                (on.circuit.on().pin(pin).part, Some(pin))
            }
            _ => return None,
        };
        Some(on.circuit_of(part, pin))
    }
}

impl On<'_> {
    fn circuit_of(&self, part: PartId, pin: Option<PinId>) -> Result<CircuitFacts, NoCircuit> {
        let analyses = &self.circuit.analyses;
        let entry = analyses.part_data.get(part).ok_or(NoCircuit::NoEntry)?;
        let (file, name) = (entry.file.clone(), entry.entry.clone());
        let conduction = &analyses.conduction;
        if entry.data.circuit.is_none() {
            return Err(NoCircuit::Entry { file, entry: name });
        }
        if !conduction.inner.parts.contains(&part) {
            return Err(NoCircuit::OtherPins { file, entry: name });
        }
        let board = self.circuit.on();
        let net = |pin: PinId| board.pin(pin).net;
        // Pins on one net share a way, which one of them stands for
        let is_shown = |pins: &[PinId]| {
            pin.is_none_or(|own| {
                pins.iter()
                    .any(|p| *p == own || (net(own).is_some() && net(*p) == net(own)))
            })
        };
        let states = &analyses.power_states;
        let graph = Graph {
            board,
            power: &analyses.power,
            conduction,
        };
        let label = |pin: PinId| match board.pin(pin).name.as_str() {
            "" | "~" => board.pin(pin).number.clone(),
            name => name.to_owned(),
        };
        let edges = conduction.inner.edges.iter();
        let ways = edges.filter_map(|(i, inner)| {
            let edge = conduction.edges.get(*i)?;
            if edge.part != part || !is_shown(&[edge.pins.0, edge.pins.1]) {
                return None;
            }
            let conducts = match states.conducts(graph, *i, &self.levels.power) {
                Conducts::Yes => WayState::Closed,
                Conducts::No => WayState::Open,
                Conducts::NotKnown(why) => WayState::NotKnown(why.text(board)),
            };
            let mut docs: Vec<&str> = inner.elements.iter().map(|e| e.doc.as_str()).collect();
            docs.dedup();
            Some(WayFact {
                pins: (self.pin(edge.pins.0), self.pin(edge.pins.1)),
                text: inner.words(&label),
                conducts,
                doc: docs.join(", "),
                is_from_figure: inner.is_from_figure(),
            })
        });
        let stopped = conduction.inner.stopped.iter();
        let stopped = stopped.filter(|s| s.part == part && is_shown(&s.pins));
        Ok(CircuitFacts {
            file,
            entry: name,
            ways: ways.collect(),
            stopped: stopped
                .map(|s| format!("{}: {}", s.element.name, s.why))
                .collect(),
        })
    }
}
