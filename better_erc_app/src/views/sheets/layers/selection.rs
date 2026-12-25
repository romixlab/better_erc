//! What is selected, in any view.

use super::{Look, Overlay, Showing};
use crate::views::sheets::scene::SheetScene;
use better_erc::workspace::ItemRef;
use paint_list::Item;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct Selection;

/// The width of the outline, pixels
const PX: f64 = 3.0;
/// How much of the colour lies over a selected item
const WASH: f32 = 0.25;

impl Overlay for Selection {
    const NAME: &'static str = "selection";
    type Key = Arc<BTreeSet<ItemRef>>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(&on.focus.selection)
    }

    fn build(selected: &Self::Key, scene: &SheetScene) -> Vec<Item> {
        let look = Look {
            colour: scene.inks.selected,
            px: PX,
            wash: WASH,
        };
        super::hover::outlines(selected, scene, look)
    }
}
