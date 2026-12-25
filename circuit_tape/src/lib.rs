//! Circuits in a `ww_tape` file.
//!
//! The file is a tape with one keyed track, `circuit/objects`. Every circuit, sheet and object is one key, so
//! [`update`] appends only what an edit changed and [`open_at`] gives the circuits of any edit before. The values are
//! the types of [`records`], whose description lies in the file.
//!
//! All functions take and give the bytes of a whole file; none touches a file system.

mod convert;
mod file;
mod key;
mod order;
pub mod records;
mod shown;
mod types;

pub use convert::Mismatch;
pub use file::{Error, FILE_BYTES_MAX, Opened, create, is_tape, open, open_at, update};
pub use key::Key;
pub use types::Conflict;
