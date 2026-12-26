//! Why a script gives no table.

use std::fmt;
use sw_script_engine::Fault;

/// Why a script gives no table
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError {
    /// It is not from a part file built into berc
    FromProject,
    /// The circuit gives it values
    Values,
    /// All its runs together take more steps than this
    Steps(u64),
    /// The pins it reads have more states than this
    States(usize),
    /// One run tells of more pairs of pins than this
    Output(usize),
    /// Its table has more answers than this
    Table(usize),
    /// What ended it: an error, or a limit of the engine on one value
    Ended(Fault),
    /// `reads` or `rest` gives something that is no answer, in words
    Answer(String),
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScriptError::FromProject => f.write_str(
                "its script is not run: it is in a file of the project, and only the scripts built into berc run",
            ),
            ScriptError::Values => {
                f.write_str("its script is not run: it gets values, which no script is given")
            }
            ScriptError::Steps(max) => {
                write!(f, "its script ended without an answer after {max} steps")
            }
            ScriptError::States(max) => {
                write!(f, "its script reads pins with more than {max} states")
            }
            ScriptError::Output(max) => {
                write!(f, "its script tells of more than {max} pairs of pins at once")
            }
            ScriptError::Table(max) => {
                write!(f, "the table of its script has more than {max} answers")
            }
            ScriptError::Ended(fault) => write!(f, "its script ended without an answer: {fault}"),
            ScriptError::Answer(what) => write!(f, "its script gives no answer: {what}"),
        }
    }
}

impl std::error::Error for ScriptError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ScriptError::Ended(fault) => Some(fault),
            _ => None,
        }
    }
}
