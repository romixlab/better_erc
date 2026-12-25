//! Draws the layers of a [`paint_list`] with Vello: on the GPU for the screen, on the CPU for pictures and tests.
//!
//! Both renderers sit behind [`Backend`], so that another one can take the place of either.

use paint_list::{Color, Layer, View};

#[cfg(feature = "cpu")]
mod cpu;
#[cfg(feature = "gpu")]
mod gpu;
#[cfg(any(feature = "cpu", feature = "gpu"))]
mod pictures;
#[cfg(any(feature = "cpu", feature = "gpu"))]
mod sink;

#[cfg(feature = "cpu")]
pub use cpu::{Cpu, Pixels};
#[cfg(feature = "gpu")]
pub use gpu::{Gpu, TARGET_FORMAT, Target};

/// Draws layers into a target of its kind
pub trait Backend {
    /// What it draws into
    type Target<'a>;

    /// Draws what the view shows of the layers, the first at the back, over the background
    fn draw(
        &mut self,
        view: &View,
        background: Color,
        layers: &[&Layer],
        target: Self::Target<'_>,
    ) -> Result<(), DrawError>;
}

/// A renderer refused the picture
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawError(pub String);

impl std::fmt::Display for DrawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the picture was not drawn: {}", self.0)
    }
}

impl std::error::Error for DrawError {}
