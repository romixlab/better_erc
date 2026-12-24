//! What operations are applied to.

use super::operation::{ItemId, Operation};
use std::fmt;
use std::path::PathBuf;

/// A sheet file that can be changed
pub trait Document {
    /// Does an operation and gives the one that takes it back: applied next, it leaves the document as it was before.
    /// A refused operation has changed nothing, also when a part of a [`Operation::Batch`] could have been done.
    fn apply(&mut self, operation: &Operation) -> Result<Operation, Refusal>;
}

/// Why an operation was not done
#[derive(Debug)]
pub enum Refusal {
    /// The document has no such item
    NoItem(ItemId),
    /// Several items have this UUID, so the one to change is not known
    SharedId(ItemId),
    /// There is an item with the UUID of an addition
    TakenId(ItemId),
    /// The symbol has no such field
    NoField { symbol: ItemId, field: String },
    /// The document cannot do this kind of operation
    Unsupported(&'static str),
    /// KiCad has the file open and would overwrite the change
    Locked {
        file: PathBuf,
        /// Who has it open, when the lock says
        owner: Option<String>,
    },
    /// The file is not as it was last read or written here
    Changed { file: PathBuf },
    /// The file could not be read or written
    Io {
        file: PathBuf,
        error: std::io::Error,
    },
    /// The file could not be edited
    Edit {
        file: PathBuf,
        error: erc_kicad::fields::PlaceError,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoItem(id) => write!(f, "no item {id}"),
            Refusal::SharedId(id) => {
                write!(f, "several items have the UUID {id}: give each its own")
            }
            Refusal::TakenId(id) => write!(f, "there is an item {id} already"),
            Refusal::NoField { symbol, field } => write!(f, "symbol {symbol} has no field {field}"),
            Refusal::Unsupported(what) => write!(f, "{what} is not supported in this file"),
            Refusal::Locked { file, owner } => {
                let by = owner.as_ref().map(|o| format!(" by {o}"));
                let by = by.unwrap_or_default();
                write!(
                    f,
                    "{} is open in KiCad{by}: close it there first",
                    file.display()
                )
            }
            Refusal::Changed { file } => write!(
                f,
                "{} was changed by another program: try again when it has been read again",
                file.display()
            ),
            Refusal::Io { file, error } => write!(f, "{}: {error}", file.display()),
            Refusal::Edit { file, error } => write!(f, "{}: {error}", file.display()),
        }
    }
}

impl std::error::Error for Refusal {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Refusal::Io { error, .. } => Some(error),
            Refusal::Edit { error, .. } => Some(error),
            _ => None,
        }
    }
}
