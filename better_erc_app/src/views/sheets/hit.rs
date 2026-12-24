//! What the pointer is on: a finding's mark, else the smallest item of the sheet.

use super::marks::Mark;
use super::scene::SheetScene;
use super::shapes::{boxed, point};
use better_erc::edit::{Hit, HitTest, Target};
use better_erc::model::geometry::Rect;
use better_erc::model::layout::Pt;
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

impl HitTest for SheetHits<'_> {
    fn hit(&self, at: Pt, reach: i64) -> Option<Hit> {
        // Without the reach, and without its edge: a mark touches the pin or the wire it is about, which must stay free
        let mark = self.marks.iter().find(|m| m.rect.grown(-1).contains(at));
        let finding = mark.map(|m| Hit {
            target: Target::Finding,
            name: m.text.clone(),
            items: Arc::clone(&m.items),
            id: None,
            field: None,
            rect: m.rect,
        });
        finding.or_else(|| {
            let near = self.scene.index.near(point(at), reach as f64);
            let hit = self.scene.drawing.hit(near, at, reach)?;
            Some(Hit::from(&self.scene.drawing.items()[hit]))
        })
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
    use better_erc::analysis::scene::ItemKind;
    use better_erc::checks::Severity;

    #[test]
    fn a_place_on_a_part_hits_it_and_a_mark_on_it_hits_the_mark() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let items = scene.drawing.items();
        let is_body = |i: &&better_erc::workspace::query::SheetItem| {
            i.kind == ItemKind::Body && i.name == "R501"
        };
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
