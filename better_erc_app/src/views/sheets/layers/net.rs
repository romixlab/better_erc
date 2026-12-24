//! The wires, labels and pins of the selected nets.

use super::{Overlay, Showing};
use crate::views::sheets::scene::SheetScene;
use better_erc::workspace::ItemRef;
use paint_list::Item;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct SelectedNet;

impl Overlay for SelectedNet {
    const NAME: &'static str = "net";
    type Key = Arc<BTreeSet<ItemRef>>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(&on.focus.selection)
    }

    /// No net is lit so far.
    fn build(_key: &Self::Key, _scene: &SheetScene) -> Vec<Item> {
        Vec::new()
    }
}
