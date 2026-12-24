//! What the pointer is on, in any view.

use super::{Overlay, Showing, lit};
use crate::views::sheets::scene::SheetScene;
use better_erc::analysis::scene::ItemKind;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::SheetItem;
use egui::Color32;
use paint_list::Item;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct Hover;

/// The width of the outline, pixels: thinner than that of the selection
const PX: f64 = 1.5;

impl Overlay for Hover {
    const NAME: &'static str = "hover";
    type Key = Arc<BTreeSet<ItemRef>>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(&on.focus.hover)
    }

    fn build(hovered: &Self::Key, scene: &SheetScene) -> Vec<Item> {
        outlines(hovered, scene, (PX, scene.inks.hovered))
    }
}

/// The outlines of the items of a sheet that stand for one of `refs`, at least `px` pixels wide.
///
/// A part is lit at its body and a pin at its stub: a box around each of their texts would hide them. The texts are
/// lit where the symbol has nothing else.
pub(super) fn outlines(
    refs: &BTreeSet<ItemRef>,
    scene: &SheetScene,
    (px, colour): (f64, Color32),
) -> Vec<Item> {
    if refs.is_empty() {
        return Vec::new();
    }
    let items = scene.drawing.items().iter();
    let meant: Vec<&SheetItem> = items
        .filter(|i| i.items.iter().any(|r| refs.contains(r)))
        .collect();
    let shapes = meant.iter().filter(|i| !is_text_of_symbol(i.kind));
    let with_shape: BTreeSet<&ItemRef> = shapes.flat_map(|i| i.items.iter()).collect();
    let is_lit = |i: &&SheetItem| {
        !is_text_of_symbol(i.kind) || !i.items.iter().any(|r| with_shape.contains(r))
    };
    let lit_items = meant.into_iter().filter(is_lit);
    lit_items.map(|i| lit(i, px, colour)).collect()
}

/// Whether it is a text that belongs to a symbol or a sheet symbol
fn is_text_of_symbol(kind: ItemKind) -> bool {
    matches!(
        kind,
        ItemKind::Field | ItemKind::PinName | ItemKind::PinNumber | ItemKind::SheetField
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{PARTS, scene};

    /// How many outlines the first item of a kind has
    fn outlined(scene: &SheetScene, kind: ItemKind) -> usize {
        let mut items = scene.drawing.items().iter();
        let item = items.find(|i| i.kind == kind && !i.items.is_empty());
        let refs = item.unwrap().items.iter().cloned().collect();
        outlines(&refs, scene, (PX, scene.inks.hovered)).len()
    }

    #[test]
    fn a_part_is_lit_once_and_its_texts_are_not() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        assert_eq!(outlined(&scene, ItemKind::Body), 1);
        assert_eq!(outlined(&scene, ItemKind::Field), 1);
    }

    #[test]
    fn a_net_is_lit_at_its_label_and_its_wires() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        assert!(outlined(&scene, ItemKind::Label) > 1);
    }

    #[test]
    fn nothing_under_the_pointer_lights_nothing() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let none = outlines(&BTreeSet::new(), &scene, (PX, scene.inks.hovered));
        assert!(none.is_empty());
    }
}
