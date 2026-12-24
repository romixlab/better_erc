//! Brings what another page selected into view.

use super::scene::SheetScene;
use crate::session::Focus;
use egui::Vec2;
use paint_canvas::Canvas;

/// Remembers which selection the canvas has already gone to
#[derive(Debug, Default)]
pub(super) struct Reveal;

impl Reveal {
    /// Moves the canvas to the selected items of the sheet when the selection was made elsewhere. `size` is the
    /// canvas's on the screen. It stays where it is so far.
    pub(super) fn follow(
        &mut self,
        _canvas: &mut Canvas,
        _size: Vec2,
        (_scene, _focus): (&SheetScene, &Focus),
    ) {
    }

    /// The selection was made on this sheet: there is no need to go to it
    pub(super) fn is_own(&mut self) {}
}
