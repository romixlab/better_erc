//! What the parts query does not tell of a part: its order codes and where its fields come from.

use super::{Place, Statement};
use crate::panels::inspector::source::Source;
use better_erc::model::Subject;
use better_erc::parts::mpn::mpn_entries;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{CircuitFacts, NoCircuit, PartFacts};
use std::collections::BTreeMap;

/// What the parts query does not tell of a part
#[derive(Debug, Default)]
pub(crate) struct PartMore {
    pub class_from: Option<Source>,
    pub order_codes: Vec<OrderCode>,
    pub fields: Vec<FieldFact>,
    /// The statement berc goes by for the net of each pin that has one
    pub volts: BTreeMap<ItemRef, Statement>,
    /// `None` for a part whose board is taken off in the state shown
    pub facts: Option<PartFacts>,
    /// The inside of a chip, or why it is not known; `None` for any other part
    pub circuit: Option<Result<CircuitFacts, NoCircuit>>,
}

#[derive(Debug)]
pub(crate) struct OrderCode {
    pub code: String,
    pub maker: Option<String>,
    pub source: Option<Source>,
}

#[derive(Debug)]
pub(crate) struct FieldFact {
    pub name: String,
    pub value: String,
    pub source: Source,
}

impl Place<'_> {
    pub(super) fn part_more(&self, subject: Subject) -> Option<PartMore> {
        let Subject::Part(on, own) = subject else {
            return None;
        };
        let id = self.circuit.part(on, own)?;
        let view = self.circuit.view();
        let board = self.circuit.on();
        let source = |field: &str| view.field_fact(id, field).map(Source::of);
        let codes = mpn_entries(view, id).into_iter().map(|entry| OrderCode {
            code: entry.mpn.to_owned(),
            maker: entry.maker.map(|(_, name)| name.to_owned()),
            source: source(entry.field),
        });
        let fields = board.part(id).fields.iter().filter_map(|field| {
            let fact = view.field_fact(id, &field.name)?;
            Some(FieldFact {
                name: field.name.clone(),
                value: fact.value.clone(),
                source: Source::of(fact),
            })
        });
        let volts = board.part(id).pins.iter().filter_map(|pin| {
            let item = self.item(Subject::Pin(self.circuit.board, *pin))?;
            Some((item, self.used(board.pin(*pin).net?)?))
        });
        Some(PartMore {
            class_from: Some(Source::of(self.circuit.analyses.classes.fact(id))),
            order_codes: codes.collect(),
            fields: fields.collect(),
            volts: volts.collect(),
            facts: None,
            circuit: None,
        })
    }
}
