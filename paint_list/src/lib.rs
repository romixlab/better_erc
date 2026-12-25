//! A display list for drawings: layers of paths, texts, pictures, clips and shared fragments in world units.
//!
//! A [`Layer`] is built once and drawn at any pan and zoom: [`Layer::encode`] sends what a [`View`] shows to a
//! [`Sink`], which a renderer implements. The list names no renderer, no GPU library and no UI toolkit.

mod encode;
mod index;
mod item;
mod layer;
mod picture;
mod text;

pub use encode::{GlyphRun, HINTED_BELOW, Sink, View};
pub use index::Index;
pub use item::{Fragment, Item, Level, Op, Stroke};
pub use kurbo;
pub use layer::Layer;
pub use peniko::{Color, Fill, FontData, WeakBlob};
pub use picture::{PICTURE_SIDE_MAX, Picture, PictureLevel};
pub use text::{Align, Glyph, NoFont, Run, Setting, TextBlock, Typesetter};
