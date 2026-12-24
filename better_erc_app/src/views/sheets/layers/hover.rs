//! What the pointer is on, in any view.

use super::{Overlay, Showing};
use crate::views::sheets::scene::SheetScene;
use better_erc::workspace::ItemRef;
use paint_list::Item;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct Hover;

impl Overlay for Hover {
    const NAME: &'static str = "hover";
    type Key = Arc<BTreeSet<ItemRef>>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(&on.focus.hover)
    }

    /// Nothing is lit so far.
    fn build(_key: &Self::Key, _scene: &SheetScene) -> Vec<Item> {
        Vec::new()
    }
}
