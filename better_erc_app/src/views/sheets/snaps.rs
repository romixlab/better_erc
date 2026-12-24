//! The places of a sheet a tool can snap to.

use super::scene::SheetScene;
use better_erc::edit::{SnapPoint, SnapSource};
use better_erc::model::layout::Pt;

/// The pins, labels and wires of a sheet. None of them is found so far, so a tool snaps to the grid.
#[derive(Clone, Copy, Debug)]
pub(super) struct SheetSnaps<'a> {
    #[expect(dead_code, reason = "what the places are found in")]
    pub(super) scene: &'a SheetScene,
}

impl SnapSource for SheetSnaps<'_> {
    fn near(&self, _at: Pt, _reach: i64) -> Vec<SnapPoint> {
        Vec::new()
    }
}
