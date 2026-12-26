//! The inside of a chip on the board (VIEW-64): each way between its pins with its condition, and whether it conducts in
//! the state shown.

use crate::workspace::ItemRef;
use crate::workspace::query::{Named, On, Selection};
use erc_analysis::conduction::Edge;
use erc_analysis::conduction::inner::{InnerEdge, When};
use erc_analysis::pins::{Same, same_pin};
use erc_analysis::power_states::{Conducts, Graph};
use erc_model::geometry::Dir;
use erc_model::part_circuit::PartCircuit;
use erc_model::{PartId, PinId, Subject};
use erc_parts::mpn::mpn_entries;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The circuit of a part, or of one of its pins
#[derive(Clone, Debug, PartialEq)]
pub struct CircuitFacts {
    /// The part file and the entry that hold it (`aos/aoz1375di.toml`, `AOZ1375DI`)
    pub file: String,
    pub entry: String,
    pub ways: Vec<WayFact>,
    /// What the reduction stopped at, with why
    pub stopped: Vec<String>,
    /// The order codes of the part, which the library finds the datasheet by
    pub order_codes: Vec<String>,
    /// What a picture of the whole circuit needs; `None` for a pin
    pub picture: Option<CircuitPicture>,
}

/// A part's circuit as a picture shows it in the chosen state
#[derive(Clone, Debug, PartialEq)]
pub struct CircuitPicture {
    pub circuit: Arc<PartCircuit>,
    /// The side of the symbol that each pin of the circuit is on, by its name in the circuit. A pin that the sheet does
    /// not draw is not in it.
    pub sides: BTreeMap<String, Dir>,
    /// The pins of the circuit that the part has, by their names in the circuit: one circuit may describe several
    /// packages
    pub pins: BTreeSet<String>,
    /// What each element does by its own condition, by its id in [`PartCircuit::flat`]: a switch may be open while a
    /// current passes through its body diode. Of an element that is not in it nothing is known.
    pub elements: BTreeMap<u64, WayState>,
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
    /// The elements on the way, from the first pin to the second, by their ids in [`PartCircuit::flat`]
    pub objects: Vec<u64>,
}

/// Whether a way conducts
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WayState {
    Closed,
    /// With what would have to hold for it to conduct (`EN is not high`)
    Open(String),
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

    /// The way `inner` between two pins of one part, in the chosen state. `None` when that state has no such way, as
    /// with its board taken off.
    pub fn way_inside(&self, pins: (&ItemRef, &ItemRef), inner: &InnerEdge) -> Option<WayFact> {
        let (selected, first) = self.find(pins.0)?;
        let (_, second) = self.find(pins.1)?;
        let on = selected.circuit(first.board())?;
        let own = |subject: Subject| match subject {
            Subject::Pin(board, pin) => on.circuit.pin(board, pin),
            _ => None,
        };
        let pins = (own(first)?, own(second)?);
        // The circuit of another state numbers its edges and pins in its own way, so neither the index nor the condition
        // can be compared. Pins have one way of each kind and direction.
        let conduction = &on.circuit.analyses.conduction;
        let mut edges = conduction.inner.edges.iter();
        edges.find_map(|(i, known)| {
            let edge = conduction.edges.get(*i)?;
            let is_it =
                edge.pins == pins && known.kind == inner.kind && known.elements == inner.elements;
            is_it.then(|| on.way(*i, edge, known))
        })
    }
}

impl On<'_> {
    fn circuit_of(&self, part: PartId, pin: Option<PinId>) -> Result<CircuitFacts, NoCircuit> {
        let analyses = &self.circuit.analyses;
        let entry = analyses.part_data.get(part).ok_or(NoCircuit::NoEntry)?;
        let (file, name) = (entry.file.clone(), entry.entry.clone());
        let conduction = &analyses.conduction;
        let Some(circuit) = &entry.data.circuit else {
            return Err(NoCircuit::Entry { file, entry: name });
        };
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
        let edges = conduction.inner.edges.iter();
        let ways: Vec<WayFact> = edges
            .filter_map(|(i, inner)| {
                let edge = conduction.edges.get(*i)?;
                let is_own = edge.part == part && is_shown(&[edge.pins.0, edge.pins.1]);
                is_own.then(|| self.way(*i, edge, inner))
            })
            .collect();
        let picture = pin.is_none().then(|| CircuitPicture {
            circuit: Arc::clone(circuit),
            sides: self.sides(part, circuit),
            pins: conduction
                .inner
                .found
                .get(&part)
                .cloned()
                .unwrap_or_default(),
            elements: self.elements(part),
        });
        let stopped = conduction.inner.stopped.iter();
        let stopped = stopped.filter(|s| s.part == part && is_shown(&s.pins));
        Ok(CircuitFacts {
            file,
            entry: name,
            ways,
            stopped: stopped
                .map(|s| format!("{}: {}", s.element.name, s.why))
                .collect(),
            order_codes: mpn_entries(self.circuit.view(), part)
                .iter()
                .map(|own| own.mpn.to_owned())
                .collect(),
            picture,
        })
    }

    /// One way: the edge at `index` of the conduction graph, with what the circuit says of it
    fn way(&self, index: usize, edge: &Edge, inner: &InnerEdge) -> WayFact {
        let conducts =
            self.circuit
                .analyses
                .power_states
                .conducts(self.graph(), index, &self.levels.power);
        let mut docs: Vec<&str> = Vec::new();
        for element in &inner.elements {
            if !element.doc.is_empty() && !docs.contains(&element.doc.as_str()) {
                docs.push(&element.doc);
            }
        }
        WayFact {
            pins: (self.pin(edge.pins.0), self.pin(edge.pins.1)),
            text: inner.words(&|pin| self.pin_label(pin)),
            conducts: self.way_state(conducts, &inner.when),
            doc: docs.join(", "),
            is_from_figure: inner.is_from_figure(),
            objects: inner.elements.iter().map(|e| e.object).collect(),
        }
    }

    fn way_state(&self, conducts: Conducts, when: &When) -> WayState {
        match conducts {
            Conducts::Yes => WayState::Closed,
            Conducts::No => WayState::Open(self.why_open(when)),
            Conducts::NotKnown(why) => WayState::NotKnown(why.text(self.circuit.on())),
        }
    }

    /// What each element of a part's circuit does by its own condition. A way does not tell it: several contacts in a
    /// row, ways side by side and a contact with its body diode are one way or share one.
    fn elements(&self, part: PartId) -> BTreeMap<u64, WayState> {
        let analyses = &self.circuit.analyses;
        let own = analyses.conduction.inner.conditions.get(&part);
        let states = own.into_iter().flatten().map(|(id, when)| {
            let holds = analyses
                .power_states
                .holds(self.graph(), when, &self.levels.power);
            (*id, self.way_state(holds, when))
        });
        states.collect()
    }

    fn graph(&self) -> Graph<'_> {
        let analyses = &self.circuit.analyses;
        Graph {
            board: self.circuit.on(),
            power: &analyses.power,
            conduction: &analyses.conduction,
        }
    }

    /// A pin as its symbol names it, or by its number
    fn pin_label(&self, pin: PinId) -> String {
        let pin = self.circuit.on().pin(pin);
        match pin.name.as_str() {
            "" | "~" => pin.number.clone(),
            name => name.to_owned(),
        }
    }

    /// What keeps a way open whose condition does not hold: of terms that must all hold, those that do not
    fn why_open(&self, when: &When) -> String {
        let states = &self.circuit.analyses.power_states;
        let fails =
            |term: &&When| states.holds(self.graph(), term, &self.levels.power) == Conducts::No;
        let list = |terms: Vec<&When>| {
            let mut out: Vec<String> = Vec::new();
            for why in terms.into_iter().map(|term| self.why_open(term)) {
                if !out.contains(&why) {
                    out.push(why);
                }
            }
            out.join(" and ")
        };
        match when {
            When::High(pin) => format!("{} is not high", self.pin_label(*pin)),
            When::Low(pin) => format!("{} is not low", self.pin_label(*pin)),
            When::Powered(pin) => format!("{} has no supply", self.pin_label(*pin)),
            When::Unpowered(pin) => format!("{} has its supply", self.pin_label(*pin)),
            When::Joined(pins) => {
                let names: Vec<String> = pins.iter().map(|p| self.pin_label(*p)).collect();
                format!("{} are not joined", names.join(" and "))
            }
            When::Any(terms) if terms.is_empty() => "nothing closes it".to_owned(),
            When::All(terms) => list(terms.iter().filter(fails).collect()),
            When::Any(terms) => list(terms.iter().collect()),
            When::Always | When::NotKnown(_) => "its condition does not hold".to_owned(),
        }
    }

    /// The side of the drawn symbol that each pin of the circuit is on
    fn sides(&self, part: PartId, circuit: &PartCircuit) -> BTreeMap<String, Dir> {
        let origin = self.circuit.origin(Subject::Part(self.circuit.board, part));
        let Subject::Part(board, own) = origin else {
            unreachable!("a part comes from a part");
        };
        let board = self.selected.snapshot.design.board(board);
        let Some(geometry) = &board.geometry else {
            return BTreeMap::new();
        };
        let part = board.part(own);
        let symbols = geometry.sheets_with(part).flat_map(|sheet| &sheet.symbols);
        let own = symbols.filter(|s| part.units.iter().any(|unit| unit.uuid == s.uuid));
        let drawn: Vec<_> = own.flat_map(|symbol| &symbol.pins).collect();
        let side = |name: &str, number: &str| {
            let by_number = || {
                let mut pins = drawn.iter();
                pins.find(|p| !number.is_empty() && p.numbers().iter().any(|n| n == number))
            };
            let by_name = |wanted| {
                let mut pins = drawn.iter();
                pins.find(|p| same_pin(name, &p.name) == Some(wanted))
            };
            by_number()
                .or_else(|| by_name(Same::Exact))
                .or_else(|| by_name(Same::Function))
        };
        let pins = circuit.flat().pins();
        pins.filter_map(|(object, pin)| {
            let found = side(&object.name, &pin.number)?;
            Some((object.name.clone(), found.outward))
        })
        .collect()
    }
}
