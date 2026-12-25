//! What a library may hold: every reader and writer checks these.

use exact_units::Bytes;

/// Objects of one library, circuits and sheets included.
pub const OBJECTS_MAX: usize = 200_000;
/// A name.
pub const NAME_MAX: Bytes<u32> = Bytes::new(1024);
/// A script, a remark or a document reference.
pub const TEXT_FIELD_MAX: Bytes<u32> = Bytes::new(64 * 1024);
/// Levels of an expression.
pub const EXPR_DEPTH_MAX: usize = 64;
/// Operations, numbers and names of one expression.
pub const EXPR_NODES_MAX: usize = 10_000;
/// Entries of one list: corners of a waveform, inputs of a gate, points of a wire.
pub const LIST_MAX: usize = 10_000;
/// A text form.
pub const TEXT_MAX: Bytes<u32> = Bytes::new(64 * 1024 * 1024);
