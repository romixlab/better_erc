//! What the parts query does not tell of a pin.

use super::Statement;
use better_erc::workspace::query::{Named, PinFacts};

/// What the parts query does not tell of a pin
#[derive(Debug)]
pub(crate) struct PinMore {
    pub part: Named,
    /// The statement berc goes by for the voltage of its net
    pub volts: Option<Statement>,
    /// `None` for a pin whose board is taken off in the state shown
    pub facts: Option<PinFacts>,
}
