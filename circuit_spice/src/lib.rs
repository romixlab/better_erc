//! Reads SPICE netlists as circuits, ngspice's syntax first.
//!
//! Every `.subckt` becomes a circuit, elements outside of one become a circuit named after the file. Names keep the
//! spelling of their first use, although SPICE does not tell upper from lower case. Netlists are foreign input: files
//! are read only through the caller's function and only below its folder, and [`limits`] bound size and nesting.

mod build;
mod controlled;
mod element;
mod function;
mod lines;
mod netlist;
mod token;

pub use build::{Imported, import};
pub use lines::{Error, Note};

/// What a netlist may take up.
pub mod limits {
    use exact_units::Bytes;

    /// One file.
    pub const FILE_MAX: Bytes<u32> = Bytes::new(16 << 20);
    /// All files together, each counted as often as it is included.
    pub const TOTAL_MAX: Bytes<u32> = Bytes::new(64 << 20);
    /// Files included, each as often as it is.
    pub const INCLUDES_MAX: usize = 256;
    /// Includes within includes.
    pub const INCLUDE_DEPTH_MAX: usize = 16;
    /// Subcircuits within subcircuits.
    pub const SUBCIRCUIT_DEPTH_MAX: usize = 16;
    /// One line with its continuations.
    pub const LINE_MAX: Bytes<u32> = Bytes::new(1 << 20);
    /// Inputs of one `POLY` source.
    pub const POLY_INPUTS_MAX: usize = 64;
    /// Parts of expressions that the functions of a netlist come to, all calls together.
    pub const FUNCTION_PARTS_MAX: usize = 1_000_000;
    /// Notes kept; the last one says how many there were.
    pub const NOTES_MAX: usize = 1000;
}
