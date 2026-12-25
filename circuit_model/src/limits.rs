//! What a library may hold: every reader and writer checks these.

/// Objects of one library, circuits and sheets included.
pub const OBJECTS_MAX: usize = 200_000;
/// Bytes of a name.
pub const NAME_BYTES_MAX: usize = 1024;
/// Bytes of a script, a remark or a document reference.
pub const TEXT_FIELD_BYTES_MAX: usize = 64 * 1024;
/// Levels of an expression.
pub const EXPR_DEPTH_MAX: usize = 64;
/// Operations, numbers and names of one expression.
pub const EXPR_NODES_MAX: usize = 10_000;
/// Entries of one list: corners of a waveform, inputs of a gate, points of a wire.
pub const LIST_MAX: usize = 10_000;
/// Bytes of a text form.
pub const TEXT_BYTES_MAX: usize = 64 * 1024 * 1024;
