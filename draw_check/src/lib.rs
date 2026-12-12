//! Drawing geometry and layout checks, independent of any drawing format.
//!
//! Points, boxes, segments and shapes on integer coordinates, y down, in whatever unit the caller draws in
//! ([`Pt`], [`Rect`], [`Segment`], [`Shape`]). A [`Text`] gets its box from a font's [`FontMetrics`]; KiCad's stroke
//! font ([`Newstroke`]) is one.
//!
//! Feature `serde`: `Serialize` and `Deserialize` on the geometry and text types.

mod geom;
mod newstroke;
mod shape;
mod text;

pub use geom::{Pt, Rect, Segment};
pub use newstroke::Newstroke;
pub use shape::{Shape, separation_under};
pub use text::{FontMetrics, HAlign, Style, Text, VAlign, extent, text_rect};
