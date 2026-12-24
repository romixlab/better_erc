//! What is selected, in any view.

use super::{Overlay, Showing, lit};
use crate::views::sheets::scene::SheetScene;
use better_erc::analysis::scene::ItemKind;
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
        if selected.is_empty() {
            return Vec::new();
        }
        let items = scene.drawing.items().iter();
        // A part is lit at its body and a pin at its stub: a box around each of their texts would hide them
        let is_lit = |kind| {
            !matches!(
                kind,
                ItemKind::Field | ItemKind::PinName | ItemKind::PinNumber | ItemKind::SheetField
            )
        };
        let lit_items =
            items.filter(|i| is_lit(i.kind) && i.items.iter().any(|r| selected.contains(r)));
        lit_items.map(|i| lit(i, PX, scene.inks.selected)).collect()
    }
}
