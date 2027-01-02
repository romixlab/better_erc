//! The edge of the board as lines, and how far it is from a place in a direction

use crate::outline::shape_points;
use draw_check::Segment;
use erc_model::layout::{Layout, Pt};
use erc_model::pt_mm;

/// The outline of a board with its cutouts
#[derive(Clone, Debug, PartialEq)]
pub struct Rim(Vec<Segment>);

impl Rim {
    /// `None` for a board without an outline
    pub fn of(layout: &Layout) -> Option<Rim> {
        let mut edges = Vec::new();
        for shape in layout.outline() {
            let (points, closed) = shape_points(&shape.geom);
            let mut line: Vec<Pt> = points.into_iter().map(|[x, y]| pt_mm(x, y)).collect();
            if closed {
                line.extend(line.first().copied());
            }
            edges.extend(line.windows(2).map(|two| Segment::new(two[0], two[1])));
        }
        (!edges.is_empty()).then_some(Rim(edges))
    }

    /// How far the board goes on from a place on it in the direction `way`, a vector of any length: to its edge or
    /// the nearest cutout, nm. `None` for a place off the board, and where the outline does not close around it.
    pub fn ahead(&self, from: Pt, way: (f64, f64)) -> Option<f64> {
        self.ahead_over(from, way, 0.0)
    }

    /// As [`Rim::ahead`], past the openings that the board goes on behind in less than `opening` nm: a slot between
    /// two circuits is no edge that a plug goes in over
    pub fn ahead_over(&self, from: Pt, way: (f64, f64), opening: f64) -> Option<f64> {
        let length = way.0.hypot(way.1);
        if length <= 0.0 {
            return None;
        }
        let way = (way.0 / length, way.1 / length);
        let mut front = self.met(from, way);
        let back = self.met(from, (-way.0, -way.1));
        let is_inside = front.len() % 2 == 1 && back.len() % 2 == 1;
        if !is_inside {
            return None;
        }
        front.sort_by(f64::total_cmp);
        // The board ends at the first, goes on at the second, and so on
        let mut ends = front.chunks(2);
        ends.find_map(|two| match two {
            [end, next] if next - end < opening => None,
            [end, ..] => Some(*end),
            [] => None,
        })
    }

    /// Where a line from a place along a unit vector meets the edge, nm from the place
    fn met(&self, from: Pt, way: (f64, f64)) -> Vec<f64> {
        let split = |p: Pt| {
            let (x, y) = ((p.x - from.x) as f64, (p.y - from.y) as f64);
            (x * way.0 + y * way.1, y * way.0 - x * way.1)
        };
        let met = self.0.iter().filter_map(|edge| {
            let ((along_a, off_a), (along_b, off_b)) = (split(edge.a), split(edge.b));
            ((off_a > 0.0) != (off_b > 0.0))
                .then(|| along_a + (along_b - along_a) * off_a / (off_a - off_b))
        });
        met.filter(|along| *along > 0.0).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::layout::{Geom, Layer, LayerRole, Shape};

    fn shape(geom: Geom) -> Shape {
        Shape {
            layer: Layer::new("outline", LayerRole::Outline),
            geom,
            width: 100_000,
            filled: false,
        }
    }

    #[test]
    fn the_edge_ahead() {
        let mut board = Layout::default();
        assert_eq!(Rim::of(&board), None);
        board.graphics = vec![
            shape(Geom::Rect(pt_mm(0.0, 0.0), pt_mm(60.0, 40.0))),
            shape(Geom::Rect(pt_mm(40.0, 10.0), pt_mm(45.0, 20.0))),
        ];
        let rim = Rim::of(&board).unwrap();
        let ahead = |x: f64, y: f64, way| Some(rim.ahead(pt_mm(x, y), way)? / 1e6);
        assert_eq!(ahead(10.0, 30.0, (1.0, 0.0)), Some(50.0));
        assert_eq!(ahead(10.0, 30.0, (0.0, 2.0)), Some(10.0));
        // A cutout ends the board; a place in it or outside is not on the board
        assert_eq!(ahead(10.0, 15.0, (1.0, 0.0)), Some(30.0));
        assert_eq!(ahead(42.0, 15.0, (1.0, 0.0)), None);
        let over = |opening: f64| {
            let way = (1.0, 0.0);
            Some(rim.ahead_over(pt_mm(10.0, 15.0), way, opening * 1e6)? / 1e6)
        };
        // The cutout is 5 mm wide that way
        assert_eq!(over(4.0), Some(30.0));
        assert_eq!(over(6.0), Some(50.0));
        assert_eq!(ahead(-5.0, 15.0, (1.0, 0.0)), None);
        // One side is missing: where the board ends that way is not known
        board.graphics = [
            (0.0, 0.0, 60.0, 0.0),
            (60.0, 0.0, 60.0, 40.0),
            (60.0, 40.0, 0.0, 40.0),
        ]
        .map(|(x, y, u, v)| shape(Geom::Line(pt_mm(x, y), pt_mm(u, v))))
        .to_vec();
        let open = Rim::of(&board).unwrap();
        assert_eq!(open.ahead(pt_mm(10.0, 30.0), (1.0, 0.0)), None);
    }
}
