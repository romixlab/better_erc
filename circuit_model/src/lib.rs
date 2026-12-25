//! Schematics as typed data.
//!
//! A [`Library`] holds [`Circuit`]s. A circuit holds [`Object`]s: pins, nodes, parameters, wires, labels and devices
//! with named terminals. A terminal joins a node, never another device. Positions are optional, so a circuit without a
//! drawing is complete.
//!
//! What this version cannot read is kept: an object of an unknown kind as [`Body::Unknown`], and fields it does not
//! know as [`Object::unread`]. [`text`] reads and writes the text form, [`meaning`] compares two circuits without
//! regard to names of inner nodes, order and drawing.

pub mod circuit;
pub mod drawing;
pub mod expr;
pub mod id;
pub mod kinds;
pub mod limits;
pub mod meaning;
mod number;
pub mod text;
pub mod value;

pub use circuit::{Builder, Circuit, Library, ModelError, Object, Sheet, Unread};
pub use drawing::*;
pub use exact_units::Unit;
pub use expr::{Binary, Expr, Unary};
pub use id::{ObjectId, Ref, ScopeId};
pub use kinds::*;
pub use value::*;
