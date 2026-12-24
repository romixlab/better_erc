//! A layer: items in the order they are drawn, found by place.

use crate::index::Index;
use crate::item::{Item, union};
use kurbo::Rect;

/// Items from the back to the front, in world units.
///
/// A layer does not change once it is built. What changes often (what the pointer is on, a preview) goes in a layer of
/// its own, so that the large one is neither built nor drawn again.
#[derive(Clone, Debug, Default)]
pub struct Layer {
    items: Vec<Item>,
    index: Index,
}

impl Layer {
    pub fn new(items: Vec<Item>) -> Layer {
        Layer {
            index: Index::new(items.iter().map(Item::bounds)),
            items,
        }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The box around all items
    pub fn bounds(&self) -> Rect {
        union(self.items.iter().map(Item::bounds))
    }

    /// The items that touch a box, from the back to the front
    pub fn touching(&self, r: Rect) -> impl Iterator<Item = &Item> {
        let found = self.index.touching(r).into_iter();
        found.filter_map(|i| self.items.get(i))
    }
}
