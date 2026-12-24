//! What the tool in use is about to do.

use super::{Overlay, Showing};
use crate::views::sheets::scene::SheetScene;
use better_erc::edit::Preview;
use paint_list::Item;

pub(super) struct ToolPreview;

impl Overlay for ToolPreview {
    const NAME: &'static str = "preview";
    type Key = Preview;

    fn key(on: &Showing<'_>) -> Self::Key {
        on.preview.clone()
    }

    /// Nothing is drawn so far.
    fn build(_key: &Self::Key, _scene: &SheetScene) -> Vec<Item> {
        Vec::new()
    }
}
