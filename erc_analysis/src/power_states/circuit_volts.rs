//! The voltage that comes through a way of a part's circuit (NET-34): a closed contact passes it, a pass gate up to its
//! limit, and a diode gives an upper bound only.

use super::{Conducts, Graph, PowerState, PowerStates, Unsure};
use crate::conduction::inner::Kind;
use erc_model::NetId;

/// What arrives at the far end of an edge
#[derive(Clone, Debug, PartialEq)]
pub enum Carried {
    /// This voltage, without the drop of the current
    Volts(f64),
    /// No more than this
    AtMost(f64),
    /// The edge does not conduct from this end in the state
    Nothing,
    NotKnown(Unsure),
}

impl PowerStates {
    /// What an edge of a circuit ([`crate::conduction::Conduction::inner`]) passes on of `volts` at its net `from`;
    /// `None` for an edge that no circuit gave
    pub fn carried(
        &self,
        graph: Graph,
        edge: usize,
        state: &PowerState,
        (from, volts): (NetId, f64),
    ) -> Option<Carried> {
        let inner = graph.conduction.inner.edges.get(&edge)?;
        let own = graph.conduction.edges.get(edge)?;
        match self.conducts(graph, edge, state) {
            Conducts::No => return Some(Carried::Nothing),
            Conducts::NotKnown(why) => return Some(Carried::NotKnown(why)),
            Conducts::Yes => {}
        }
        let has_limit = !inner.passes_up_to.is_empty()
            || !inner.opens_above.is_empty()
            || inner.has_other_limit;
        Some(match inner.kind {
            Kind::Diode if own.a != from => Carried::Nothing,
            Kind::Diode => Carried::AtMost(volts),
            Kind::Clamp => Carried::NotKnown(Unsure::Rule(
                "it conducts only above its voltage".to_owned(),
            )),
            // Its limit is the supply at a pin, or a threshold: below it the whole voltage arrives
            Kind::Contact if has_limit => Carried::AtMost(volts),
            Kind::Contact | Kind::Resistor => Carried::Volts(volts),
        })
    }
}
