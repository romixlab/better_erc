//! An egui widget that shows the layers of a [`paint_list`] with Vello, on the GPU device eframe already has.
//!
//! Call [`install`] once when the app starts. A [`Canvas`] keeps the camera between frames; [`Canvas::look`] moves it
//! by what the person did and gives a [`Sight`], which paints the layers and translates places. Each layer has a
//! texture of its own, drawn again only when the layer is another one or the view changed, so a small layer over a
//! large one costs only itself.

mod camera;
mod compositor;
mod meter;

pub use camera::{Canvas, PanWith, Sight};
pub use compositor::install;
pub use meter::{Drawn, drawn, last_sight};
pub use paint_list;
