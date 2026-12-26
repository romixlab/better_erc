//! What the parts query does not tell of a pin.

use super::Statement;
use better_erc::workspace::query::{CircuitFacts, Named, NoCircuit, PinFacts};

/// What the parts query does not tell of a pin
#[derive(Debug)]
pub(crate) struct PinMore {
    pub part: Named,
    /// The statement berc goes by for the voltage of its net
    pub volts: Option<Statement>,
    /// `None` for a pin whose board is taken off in the state shown
    pub facts: Option<PinFacts>,
    /// The ways inside its part that it is an end of
    pub circuit: Option<Result<CircuitFacts, NoCircuit>>,
}
