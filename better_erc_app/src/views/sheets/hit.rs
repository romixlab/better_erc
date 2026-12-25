//! What the pointer is on: a finding's mark, then the items under it, the smallest first; and what a frame takes.

use super::marks::Mark;
use super::scene::SheetScene;
use super::shapes::{boxed, point};
use better_erc::analysis::scene::ItemKind;
use better_erc::edit::{Hit, HitTest, Taking, Target};
use better_erc::model::geometry::{Rect, Segment};
use better_erc::model::layout::Pt;
use better_erc::workspace::query::{Pick, SheetItem};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The items of a sheet and the marks on it
#[derive(Clone, Copy, Debug)]
pub(super) struct SheetHits<'a> {
    pub(super) scene: &'a SheetScene,
    pub(super) marks: &'a [Mark],
}

impl SheetHits<'_> {
    /// The boxes of the items at a point, without the reach of the pointer
    pub(super) fn under(&self, at: Pt) -> Vec<Rect> {
        let items = self.scene.drawing.items();
        let near = self.scene.index.near(point(at), 0.0).into_iter();
        let under = near.map(|i| &items[i]).filter(|i| i.touches(at, 0));
        under.map(|i| i.rect).collect()
    }
}

impl SheetHits<'_> {
    /// The mark at a point. Without the reach, and without its edge: a mark touches the pin or the wire it is about, which
    /// must stay free.
    fn finding(&self, at: Pt) -> Option<Hit> {
        let mark = self.marks.iter().find(|m| m.rect.grown(-1).contains(at))?;
        Some(Hit {
            target: Target::Finding,
            name: mark.text.clone(),
            items: Arc::clone(&mark.items),
            id: None,
            field: None,
            rect: mark.rect,
        })
    }

    /// Whether a frame takes an item, by its line or its box
    fn takes((frame, taking): (Rect, Taking), item: &SheetItem) -> bool {
        let is_crossed = |line: &Segment| crosses(*line, frame);
        match (taking, item.line) {
            (Taking::Whole, _) => frame.contains(item.rect.min) && frame.contains(item.rect.max),
            (Taking::Touched, Some(line)) => is_crossed(&line),
            (Taking::Touched, None) if !item.outline.is_empty() => {
                item.outline.iter().any(is_crossed)
            }
            // The index gave only what touches the frame
            (Taking::Touched, None) => true,
        }
    }
}

/// Whether a line has a point in a box
fn crosses(line: Segment, frame: Rect) -> bool {
    let (a, b) = (point(line.a), point(line.b));
    let frame = boxed(frame);
    let by = b - a;
    // The part of the line, from 0 to 1, that is between the sides on each axis
    let mut part = (0.0_f64, 1.0_f64);
    let axes = [
        (a.x, by.x, frame.x0, frame.x1),
        (a.y, by.y, frame.y0, frame.y1),
    ];
    for (from, by, low, high) in axes {
        if by == 0.0 {
            if from < low || from > high {
                return false;
            }
            continue;
        }
        let ends = ((low - from) / by, (high - from) / by);
        part.0 = part.0.max(ends.0.min(ends.1));
        part.1 = part.1.min(ends.0.max(ends.1));
    }
    part.0 <= part.1
}

impl HitTest for SheetHits<'_> {
    fn hit(&self, at: Pt, reach: i64) -> Option<Hit> {
        self.pile(at, reach).into_iter().next()
    }

    fn pile(&self, at: Pt, reach: i64) -> Vec<Hit> {
        let near = self.scene.index.near(point(at), reach as f64);
        let pile = self.scene.drawing.pile(near, at, reach).into_iter();
        let items = self.scene.drawing.items();
        let items = pile.map(|pick| match pick {
            Pick::Item(i) => Hit::from(&items[i]),
            Pick::PartOf(field) => Hit {
                target: Target::Part,
                items: Arc::clone(&items[field].items),
                field: None,
                ..Hit::from(&items[field])
            },
        });
        self.finding(at).into_iter().chain(items).collect()
    }

    fn framed(&self, frame: Rect, taking: Taking) -> Vec<Hit> {
        let drawing = &self.scene.drawing;
        let near = self.scene.index.touching(boxed(frame)).into_iter();
        let near = near.map(|i| &drawing.items()[i]);
        let mut taken: Vec<&SheetItem> = near
            .filter(|i| i.is_selectable() && Self::takes((frame, taking), i))
            .collect();
        // A text beside a symbol that is not whole in the frame does not stand for it, unless texts are all it has
        let items = drawing.items().iter();
        let with_shape: BTreeSet<&str> = items
            .filter(|i| matches!(i.kind, ItemKind::Body | ItemKind::Sheet))
            .map(|i| i.uuid.as_str())
            .collect();
        // Nor does it add to one that is taken
        let shapes = taken
            .iter()
            .filter(|i| matches!(i.kind, ItemKind::Body | ItemKind::Sheet));
        let shapes: BTreeSet<&str> = shapes.map(|i| i.uuid.as_str()).collect();
        let is_beside = |i: &SheetItem| {
            matches!(i.kind, ItemKind::Field | ItemKind::SheetField)
                && with_shape.contains(i.uuid.as_str())
                && (taking == Taking::Whole || shapes.contains(i.uuid.as_str()))
        };
        taken.retain(|i| !is_beside(i));
        let is_symbol = |i: &&SheetItem| {
            matches!(
                i.kind,
                ItemKind::Body | ItemKind::Field | ItemKind::Sheet | ItemKind::SheetField
            )
        };
        let symbols = taken.iter().copied().filter(is_symbol);
        let symbols: BTreeSet<&str> = symbols.map(|i| i.uuid.as_str()).collect();
        let is_text_of_pin =
            |i: &SheetItem| matches!(i.kind, ItemKind::PinName | ItemKind::PinNumber);
        taken.retain(|i| match i.kind {
            ItemKind::Pin | ItemKind::PinName | ItemKind::PinNumber | ItemKind::SheetPin => {
                let is_own = symbols.contains(i.uuid.as_str());
                !is_own && !(taking == Taking::Whole && is_text_of_pin(i))
            }
            _ => true,
        });
        taken.into_iter().map(Hit::from).collect()
    }

    fn inside(&self, frame: Rect) -> Vec<Hit> {
        let items = self.scene.drawing.items();
        let touching = self.scene.index.touching(boxed(frame)).into_iter();
        let inside = touching.map(|i| &items[i]).filter(|i| {
            let r = i.rect;
            frame.contains(r.min) && frame.contains(r.max)
        });
        inside.map(Hit::from).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{PARTS, scene};
    use better_erc::checks::Severity;

    #[test]
    fn a_place_on_a_part_hits_it_and_a_mark_on_it_hits_the_mark() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let items = scene.drawing.items();
        let is_body = |i: &&SheetItem| i.kind == ItemKind::Body && i.name == "R501";
        let rect = items.iter().find(is_body).unwrap().rect;
        let at = Pt::new((rect.min.x + rect.max.x) / 2, (rect.min.y + rect.max.y) / 2);
        let on = |marks| SheetHits {
            scene: &scene,
            marks,
        };
        let hit = on(&[]).hit(at, 0).unwrap();
        assert_eq!((hit.target, hit.name.as_str()), (Target::Part, "R501"));
        assert!(hit.id.is_some());

        let mark = Mark {
            severity: Severity::Error,
            text: "too hot".into(),
            items: Arc::clone(&hit.items),
            rect,
        };
        let hit = on(std::slice::from_ref(&mark)).hit(at, 0).unwrap();
        assert_eq!(
            (hit.target, hit.name.as_str()),
            (Target::Finding, "too hot")
        );
        let beside = Pt::new(rect.max.x, at.y);
        let hit = on(std::slice::from_ref(&mark)).hit(beside, 1_000_000);
        assert_ne!(hit.unwrap().target, Target::Finding, "it only touches");
    }

    #[test]
    fn a_frame_takes_what_lies_whole_in_it() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let on = SheetHits {
            scene: &scene,
            marks: &[],
        };
        let part = scene
            .drawing
            .items()
            .iter()
            .find(|i| i.kind == ItemKind::Body);
        let rect = part.unwrap().rect;
        let names =
            |frame| -> Vec<String> { on.inside(frame).into_iter().map(|h| h.name).collect() };
        assert!(names(rect).contains(&part.unwrap().name));
        assert!(!names(rect.grown(-1)).contains(&part.unwrap().name));
    }
}
