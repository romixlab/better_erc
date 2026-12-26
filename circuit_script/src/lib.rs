//! The scripts of circuits (NET-35): what a `scripted` part says of its pins, as a table of answers for every state of
//! the pins that it reads. The part files are read once, so a script runs then and never in an analysis. It gets no
//! files, no network and no clock, and [`Limits`] bound what it takes.
//!
//! A script has two functions:
//!
//! ```rhai
//! // The pins that decide: a "level" is high or low, a "supply" is powered or unpowered
//! fn reads() { #{ EN: "level", VCC: "supply" } }
//! // What is between two pins in one state of them: "closed", "open" or "unknown"
//! fn rest(pin) {
//!     if pin.VCC == "unpowered" { return #{ A: #{ B: "unknown" } }; }
//!     #{ A: #{ B: if pin.EN == "high" { "closed" } else { "open" } } }
//! }
//! ```
//!
//! No script is asked about a level that nobody knows: the reduction works that out from the answers for both levels.

mod error;
mod run;

pub use error::ScriptError;

use circuit_model::kinds::Scripted;
use erc_model::part_circuit::{PinState, ScriptAnswer, ScriptRow, ScriptTable};
use run::{Answer, Run};
use std::collections::BTreeSet;

/// The most steps of all runs of one script together
pub const STEPS_MAX: u64 = 1_000_000;
/// The most states of the pins it reads: each is a run. Eight pins have so many
pub const STATES_MAX: usize = 256;
/// The most pairs of pins that one run tells of
pub const OUTPUT_PAIRS_MAX: usize = 128;
/// The most answers of a table: its states times its pairs
pub const TABLE_ANSWERS_MAX: usize = 8192;

/// Who vouches for a script
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// It is in a part file built into this program
    BuiltIn,
    /// It is in a file of the project, or anywhere else
    Project,
}

/// What a script may take
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// [`STEPS_MAX`]
    pub steps_max: u64,
    /// [`STATES_MAX`]
    pub states_max: usize,
    /// [`OUTPUT_PAIRS_MAX`]
    pub output_pairs_max: usize,
    /// [`TABLE_ANSWERS_MAX`]
    pub table_answers_max: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            steps_max: STEPS_MAX,
            states_max: STATES_MAX,
            output_pairs_max: OUTPUT_PAIRS_MAX,
            table_answers_max: TABLE_ANSWERS_MAX,
        }
    }
}

/// The answers of a script. A pair that it tells of in some states only is [`ScriptAnswer::Unknown`] in the others.
///
/// # Errors
///
/// Why there are none; the reduction names it as the place where it stopped.
pub fn table(
    origin: Origin,
    scripted: &Scripted,
    limits: &Limits,
) -> Result<ScriptTable, ScriptError> {
    if origin == Origin::Project {
        return Err(ScriptError::FromProject);
    }
    if !scripted.values.is_empty() {
        return Err(ScriptError::Values);
    }
    let run = Run::new(scripted, limits)?;
    let pins = run.reads()?;
    let states = states(pins.iter().map(|(_, states)| *states), limits)?;
    let names: Vec<String> = pins.into_iter().map(|(name, _)| name).collect();
    let answers: Vec<Answer> = states
        .iter()
        .map(|states| run.rest(&names, states))
        .collect::<Result<_, _>>()?;
    let pairs: BTreeSet<&(String, String)> = answers.iter().flat_map(Answer::keys).collect();
    if states.len().saturating_mul(pairs.len()) > limits.table_answers_max {
        return Err(ScriptError::Table(limits.table_answers_max));
    }
    let row = |(states, answer): (Vec<PinState>, &Answer)| ScriptRow {
        states,
        answers: pairs
            .iter()
            .map(|pair| answer.get(*pair).copied())
            .map(|said| said.unwrap_or(ScriptAnswer::Unknown))
            .collect(),
    };
    Ok(ScriptTable {
        rows: states.into_iter().zip(&answers).map(row).collect(),
        pairs: pairs.into_iter().cloned().collect(),
        pins: names,
    })
}

/// Every combination of the two states of each pin
fn states(
    pins: impl Iterator<Item = [PinState; 2]>,
    limits: &Limits,
) -> Result<Vec<Vec<PinState>>, ScriptError> {
    let mut all = vec![Vec::new()];
    for of_pin in pins {
        if all.len().saturating_mul(2) > limits.states_max {
            return Err(ScriptError::States(limits.states_max));
        }
        all = all
            .into_iter()
            .flat_map(|states: Vec<PinState>| {
                of_pin.map(|state| states.iter().copied().chain([state]).collect())
            })
            .collect();
    }
    Ok(all)
}

#[cfg(test)]
mod tests;
