//! The circuit inside a chip as a picture (VIEW-63): [`layout`] places the elements between the pins, [`picture`] draws
//! them and [`words`] writes their names and values. None of them knows a board: what an element does in the state
//! shown comes as an [`ElementState`].

mod layout;
mod picture;
mod words;

pub use layout::{
    Fold, Layout, PinPlace, Placed, Rail, Remains, Side, Sides, Symbol, Text, TextRole, Wire,
    layout, layout_open,
};
pub use picture::{Colours, ElementState, picture};
pub use words::words;
