//! The circuit inside a chip as a picture (VIEW-63): [`layout`] places the elements between the pins, [`picture`] draws
//! them. Neither knows a board: what an element does in the state shown comes as an [`ElementState`].

mod layout;
mod picture;

pub use layout::{Layout, PinPlace, Placed, Side, Sides, layout};
pub use picture::{Colours, ElementState, picture};
