//! The spatial index: which boxes are at a place.

use kurbo::{Point, Rect};
use rstar::primitives::{GeomWithData, Rectangle};
use rstar::{AABB, RTree};

type Entry = GeomWithData<Rectangle<[f64; 2]>, usize>;

/// Finds boxes by place: for what to draw, what is under the pointer, what to snap to
#[derive(Clone, Debug, Default)]
pub struct Index {
    tree: RTree<Entry>,
}

impl Index {
    /// An index over boxes, each found again by its position in `boxes`
    pub fn new(boxes: impl IntoIterator<Item = Rect>) -> Index {
        let entries = boxes.into_iter().enumerate().map(|(i, r)| entry(i, r));
        Index {
            tree: RTree::bulk_load(entries.collect()),
        }
    }

    /// Adds a box under a number of the caller's choice
    pub fn insert(&mut self, number: usize, r: Rect) {
        self.tree.insert(entry(number, r));
    }

    /// Removes the box with this number, given as it was added; whether it was there
    pub fn remove(&mut self, number: usize, r: Rect) -> bool {
        self.tree.remove(&entry(number, r)).is_some()
    }

    /// The boxes that touch `r`, lowest number first
    pub fn touching(&self, r: Rect) -> Vec<usize> {
        let found = self.tree.locate_in_envelope_intersecting(envelope(r));
        let mut found: Vec<usize> = found.map(|e| e.data).collect();
        found.sort_unstable();
        found
    }

    /// The boxes no farther than `reach` from a point on either axis, lowest number first
    pub fn near(&self, at: Point, reach: f64) -> Vec<usize> {
        self.touching(Rect::from_center_size(at, (2.0 * reach, 2.0 * reach)))
    }
}

fn entry(number: usize, r: Rect) -> Entry {
    let r = r.abs();
    GeomWithData::new(Rectangle::from_corners([r.x0, r.y0], [r.x1, r.y1]), number)
}

fn envelope(r: Rect) -> AABB<[f64; 2]> {
    AABB::from_corners([r.x0, r.y0], [r.x1, r.y1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_are_found_by_place_in_their_order() {
        let boxes = (0..100).map(|i| {
            let x = f64::from(i) * 10.0;
            Rect::new(x, 0.0, x + 8.0, 8.0)
        });
        let mut index = Index::new(boxes);
        assert_eq!(
            index.touching(Rect::new(25.0, 2.0, 51.0, 3.0)),
            [2, 3, 4, 5]
        );
        assert_eq!(index.near(Point::new(9.0, 4.0), 0.5), [] as [usize; 0]);
        assert_eq!(index.near(Point::new(9.0, 4.0), 1.0), [0, 1]);

        let moved = Rect::new(20.0, 0.0, 28.0, 8.0);
        assert!(index.remove(2, moved));
        assert!(!index.remove(2, moved));
        index.insert(2, Rect::new(9.0, 4.0, 9.0, 4.0));
        assert_eq!(index.near(Point::new(9.0, 4.0), 0.0), [2]);
    }
}
