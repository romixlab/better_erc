//! A KiCad sheet file as a document.

use super::document::{Document, Refusal};
use super::operation::Operation;
use std::path::{Path, PathBuf};

/// A `.kicad_sch` file. No operation is supported so far, and each is refused with that reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KicadSheet {
    file: PathBuf,
}

impl KicadSheet {
    /// The document of a file; it is read when an operation is applied
    pub fn new(file: impl Into<PathBuf>) -> KicadSheet {
        KicadSheet { file: file.into() }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }
}

impl Document for KicadSheet {
    fn apply(&mut self, operation: &Operation) -> Result<Operation, Refusal> {
        Err(Refusal::Unsupported(match operation {
            Operation::Move { .. } => "moving items",
            Operation::MoveField { .. } => "moving a field",
            Operation::SetField { .. } => "writing a field",
            Operation::Add(_) => "adding items",
            Operation::Remove(_) | Operation::PutBack(_) => "deleting items",
            Operation::Batch(_) => "several changes at once",
        }))
    }
}
