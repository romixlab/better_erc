//! The scripts of circuits (NET-35): what a `scripted` part says of its pins, as a table of answers for every state of
//! the pins that it reads. The part files are read once, so a script runs then and never in an analysis. It gets no
//! files, no network and no clock, and [`Limits`] bound what it takes.

use circuit_model::kinds::Scripted;
use erc_model::part_circuit::ScriptTable;
use std::fmt;

/// What a script may take
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most operations of all its runs together
    pub steps_max: u64,
    /// The most memory of the process that runs it, bytes
    pub memory_max: usize,
    /// The most pins it reads: each has four states, and every combination is a run
    pub pins_max: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            steps_max: 1_000_000,
            memory_max: 64 << 20,
            pins_max: 6,
        }
    }
}

/// Why a script gives no table
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError {
    /// This build has no engine for scripts
    NoEngine,
    /// It reads more pins than [`Limits::pins_max`]
    TooManyPins(usize),
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScriptError::NoEngine => {
                f.write_str("its script is not run: this build has no engine for scripts")
            }
            ScriptError::TooManyPins(n) => {
                write!(f, "its script reads {n} pins, which are too many states")
            }
        }
    }
}

impl std::error::Error for ScriptError {}

/// The answers of a script.
///
/// # Errors
///
/// Why there are none; the reduction names it as the place where it stopped.
pub fn table(scripted: &Scripted, limits: &Limits) -> Result<ScriptTable, ScriptError> {
    if scripted.pins.len() > limits.pins_max {
        return Err(ScriptError::TooManyPins(scripted.pins.len()));
    }
    Err(ScriptError::NoEngine)
}

#[cfg(test)]
mod tests {
    use super::*;
    use circuit_model::id::Ref;

    #[test]
    fn a_script_without_an_engine_is_refused_and_never_guessed() {
        let mut scripted = Scripted {
            pins: vec![("EN".to_owned(), Ref::Name("EN".to_owned()))],
            script: "fn rest(pin) { #{} }".to_owned(),
            values: Vec::new(),
        };
        let limits = Limits::default();
        assert_eq!(table(&scripted, &limits), Err(ScriptError::NoEngine));
        scripted.pins = vec![scripted.pins[0].clone(); limits.pins_max + 1];
        assert_eq!(
            table(&scripted, &limits),
            Err(ScriptError::TooManyPins(limits.pins_max + 1))
        );
    }
}
