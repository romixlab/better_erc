//! The drawing sheet template of a project (`VIEW-58`, a `.kicad_wks`): where it comes from ([`source`]), what its
//! file says ([`parse`]), KiCad's own when a project names none ([`built_in`]), and the template on one page
//! ([`lay`]).
//!
//! The path and the file are not to be trusted: both come with a project. Every size that grows from them has a limit
//! here, a file is only read when it is a regular one, and a template that cannot be read gives a reason and the
//! built-in sheet, never a failed import.

mod built_in;
mod embedded;
mod layout;
mod parse;
mod source;

pub use built_in::sheet as built_in;
pub use layout::{SheetPage, lay, title_block};
pub use parse::{WksError, read};

pub(crate) use embedded::EmbeddedSheet;
pub(crate) use source::find;

/// The largest `.kicad_wks`, on disk or decoded from a schematic
pub const SHEET_BYTES_MAX: usize = 16 << 20;
/// The most items a template may have
pub const ITEMS_MAX: usize = 4_096;
/// How often one item is repeated at most; KiCad's editor allows 100
pub const REPEATS_MAX: u32 = 100;
/// The most items a template gives on one page, repeats included
pub const LAID_ITEMS_MAX: usize = 20_000;
/// The largest PNG file of one picture
pub const PNG_BYTES_MAX: usize = 4 << 20;
/// The most characters of a text once its variables are filled in
pub const TEXT_CHARS_MAX: usize = 4_096;
/// The most points of all outlines of one polygon
pub const POINTS_MAX: usize = 100_000;
