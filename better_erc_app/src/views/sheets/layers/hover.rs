//! What the pointer is on, in any view.

use super::{Look, Overlay, Showing, lit_box, lit_lines};
use crate::views::sheets::scene::SheetScene;
use better_erc::analysis::scene::ItemKind;
use better_erc::model::geometry::Rect;
use better_erc::model::layout::Pt;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{Room, SheetItem};
use paint_list::Item;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct Hover;

/// The width of the outline, pixels: thinner than that of the selection
const PX: f64 = 1.5;

/// How much thicker the line around the one clicked is than around the rest of its net, pixels
const ITSELF: f64 = 2.0;

/// A thin line and no wash: weaker than the selection
fn look(scene: &SheetScene) -> Look {
    Look {
        colour: scene.inks.hovered,
        px: PX,
        wash: 0.0,
    }
}

impl Overlay for Hover {
    const NAME: &'static str = "hover";
    type Key = Arc<BTreeSet<ItemRef>>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(&on.focus.hover)
    }

    fn build(hovered: &Self::Key, scene: &SheetScene) -> Vec<Item> {
        outlines(hovered, scene, look(scene))
    }
}

/// The outlines of the items of a sheet that stand for one of `refs`.
///
/// - A part is lit at its body: a box around each of its texts would hide them. Without a body it is lit at the room of
///   its pins, and at its texts.
/// - A pin is lit with its name and its number in one box.
/// - A field that is itself one of `refs` is lit too, and in a wash the segment or the label of a net that is one has a
///   thicker line than the rest of the net.
pub(super) fn outlines(refs: &BTreeSet<ItemRef>, scene: &SheetScene, look: Look) -> Vec<Item> {
    if refs.is_empty() {
        return Vec::new();
    }
    let drawing = &scene.drawing;
    let items = drawing.items().iter();
    let meant: Vec<&SheetItem> = items.filter(|i| i.is_one_of(refs)).collect();
    let shapes = meant.iter().filter(|i| !is_text_of_symbol(i.kind));
    let with_shape: BTreeSet<&ItemRef> = shapes.flat_map(|i| i.items.iter()).collect();
    let is_itself = |i: &SheetItem| i.drawn.as_ref().is_some_and(|d| refs.contains(&d.item));
    let is_lit = |i: &&SheetItem| {
        is_itself(i)
            || !is_text_of_symbol(i.kind)
            || !i.items.iter().any(|r| with_shape.contains(r))
    };
    let of_room = |r: &&Room| {
        let items = &drawing.items()[r.field].items;
        items.iter().any(|i| refs.contains(i))
    };
    let rooms = drawing.rooms().iter().filter(of_room);
    let mut out: Vec<Item> = rooms.flat_map(|r| lit_box(r.rect, look)).collect();
    for item in meant.iter().copied().filter(is_lit) {
        let look = match is_itself(item) && !item.items.is_empty() && look.wash > 0.0 {
            true => Look {
                px: look.px + ITSELF,
                ..look
            },
            false => look,
        };
        out.extend(match (item.kind, item.line) {
            (ItemKind::Pin, _) => lit_box(with_texts(item, &meant), look),
            (_, Some(line)) => lit_lines(&[line], look),
            (_, None) if !item.outline.is_empty() => lit_lines(&item.outline, look),
            (_, None) => lit_box(item.rect, look),
        });
    }
    out
}

/// The box around a pin with its name and its number, which are among `items`
fn with_texts(pin: &SheetItem, items: &[&SheetItem]) -> Rect {
    let is_text = |i: &&&SheetItem| {
        let is_of_pin = matches!(i.kind, ItemKind::PinName | ItemKind::PinNumber);
        is_of_pin && (i.symbol, i.pin) == (pin.symbol, pin.pin)
    };
    let texts = items.iter().filter(is_text).map(|i| i.rect);
    texts.fold(pin.rect, |a, b| {
        let min = Pt::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y));
        let max = Pt::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y));
        Rect::of(min, max)
    })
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
        outlines(&refs, scene, look(scene)).len()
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
        let none = outlines(&BTreeSet::new(), &scene, look(&scene));
        assert!(none.is_empty());
    }
}
