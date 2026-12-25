//! The text form: TOML with the short forms of the part files, written the same way every time.
//!
//! [`write`] gives a library as text and [`read`] reads it back. Pins and nodes that a circuit only uses are not listed,
//! an object's id is written only where it does not follow from the object, and a clamp is written as one rather than as
//! the zener diode it is. Comments at a heading are kept.

mod read;
mod toml;
mod write;

pub(crate) use toml::number;

pub(crate) use write::line;

pub use read::read;
pub use write::write;

use crate::circuit::{Library, ModelError};
use crate::expr::ExprError;
use std::fmt;

/// Why a text is not a library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextError {
    /// The line, from 1; 0 for the text as a whole.
    pub line: usize,
    pub message: String,
    /// The error it comes from.
    cause: Option<Cause>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Cause {
    Expr(ExprError),
    Model(ModelError),
}

impl TextError {
    fn new(line: usize, message: impl Into<String>) -> TextError {
        TextError {
            line,
            message: message.into(),
            cause: None,
        }
    }
}

impl From<ModelError> for TextError {
    fn from(e: ModelError) -> TextError {
        TextError {
            line: 0,
            message: e.to_string(),
            cause: Some(Cause::Model(e)),
        }
    }
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "line {}: ", self.line)?;
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for TextError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.cause {
            Some(Cause::Expr(e)) => Some(e),
            Some(Cause::Model(e)) => Some(e),
            None => None,
        }
    }
}

/// A library read from text, and what was passed over.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub library: Library,
    /// Comments that stand elsewhere than at a heading, or keys of a part that are not its circuit.
    pub notes: Vec<String>,
}
