//! What is selected, in any view.

use super::{Overlay, Showing};
use crate::views::sheets::scene::SheetScene;
use better_erc::workspace::ItemRef;
use paint_list::Item;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct Selection;

/// The width of the outline, pixels
const PX: f64 = 2.0;

impl Overlay for Selection {
    const NAME: &'static str = "selection";
    type Key = Arc<BTreeSet<ItemRef>>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(&on.focus.selection)
    }

    fn build(selected: &Self::Key, scene: &SheetScene) -> Vec<Item> {
        super::hover::outlines(selected, scene, (PX, scene.inks.selected))
    }
}
