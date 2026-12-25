//! Editing a schematic (`VIEW-55`): what a tool does with the pointer, the typed operations it makes, and the undo
//! list. It names no UI toolkit, so that a test, an agent or a command line can do what the pointer does.
//!
//! 1. A view turns what the person does into [`Event`]s, with places on the sheet in nanometres.
//! 2. The [`Tool`] in use answers with [`Effect`]s, and has a [`Preview`] to draw.
//! 3. An [`Operation`] goes through [`History`] into a [`Document`], which answers with the inverse.
//!
//! Items are named by the UUID the file gives them ([`ItemId`]), selections by [`ItemRef`](crate::workspace::ItemRef).

mod document;
mod history;
mod hit;
mod kicad;
mod operation;
mod snap;
mod tool;
pub mod tools;

pub use document::{Document, Refusal};
pub use history::{History, STEPS_MAX};
pub use hit::{Hit, HitTest, Taking, Target};
pub use kicad::KicadSheet;
pub use operation::{Addition, Cutting, ItemId, Operation};
pub use snap::{Grid, NoSnaps, SnapKind, SnapPoint, SnapSource, snap};
pub use tool::{Again, Effect, Event, Key, Modifiers, Pointer, Preview, Surroundings, Tool};
