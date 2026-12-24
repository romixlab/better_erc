//! The marks of the findings.

use super::{Overlay, Showing};
use crate::views::sheets::marks::Mark;
use crate::views::sheets::scene::SheetScene;
use paint_list::Item;
use std::sync::Arc;

pub(super) struct Findings;

impl Overlay for Findings {
    const NAME: &'static str = "findings";
    type Key = Arc<[Mark]>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(on.marks)
    }

    /// No mark is drawn so far.
    fn build(_key: &Self::Key, _scene: &SheetScene) -> Vec<Item> {
        Vec::new()
    }
}
