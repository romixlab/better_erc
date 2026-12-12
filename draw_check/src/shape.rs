//! Drawn shapes and how far apart two of them are

use crate::geom::{Pt, Rect, Segment};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// One drawn primitive, on the centreline of its stroke
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Shape {
    /// A rectangle, or the control box of a bezier, inside included
    Box(Rect),
    /// A circle, inside included
    Disc { centre: Pt, radius: i64 },
    /// A segment of an open polyline or a piece of an arc
    Line { a: Pt, b: Pt },
    /// A closed or filled polyline, inside included
    Area { points: Vec<Pt> },
}

/// A piece of a shape's outline: a segment and how far the shape reaches from it (a disc's radius)
type Edge = (Segment, f64);

impl Shape {
    /// The box the shape fills
    pub fn bbox(&self) -> Rect {
        match self {
            Shape::Box(r) => *r,
            Shape::Disc { centre, radius } => Rect::of(*centre, *centre).grown(*radius),
            Shape::Line { a, b } => Rect::of(*a, *b),
            Shape::Area { points } => Rect::around(points.iter().copied()).unwrap_or_default(),
        }
    }

    /// The shape with each point moved by `f`, a rotation, mirror or shift
    pub fn map(&self, f: impl Fn(Pt) -> Pt) -> Shape {
        match self {
            Shape::Box(r) => Shape::Box(Rect::of(f(r.min), f(r.max))),
            Shape::Disc { centre, radius } => Shape::Disc {
                centre: f(*centre),
                radius: *radius,
            },
            Shape::Line { a, b } => Shape::Line { a: f(*a), b: f(*b) },
            Shape::Area { points } => Shape::Area {
                points: points.iter().map(|p| f(*p)).collect(),
            },
        }
    }

    /// How far apart the two shapes are: negative when they share area, 0 when they only touch. Two boxes are
    /// measured as [`Rect::separation`] does, everything else by the straight distance between the drawn outlines.
    pub fn separation(&self, o: &Shape) -> i64 {
        if let (Shape::Box(a), Shape::Box(b)) = (self, o) {
            return a.separation(*b);
        }
        let mut gap = f64::INFINITY;
        let mut crossed = false;
        for (p, ra) in self.edges() {
            for (s, rb) in o.edges() {
                crossed |= p.crosses(s);
                gap = gap.min(p.distance(s) - ra - rb);
            }
        }
        // One inside the other, outlines apart or touching: a vertex or an edge's middle of one is inside the other
        let probes = |sh: &Shape| {
            let edges = sh.edges();
            let mids = edges
                .iter()
                .map(|(e, _)| Pt::new((e.a.x + e.b.x) / 2, (e.a.y + e.b.y) / 2));
            edges
                .iter()
                .map(|(e, _)| e.a)
                .chain(mids)
                .collect::<Vec<_>>()
        };
        let inside = probes(o).into_iter().any(|p| self.covers(p))
            || probes(self).into_iter().any(|p| o.covers(p));
        if crossed || inside {
            gap = gap.min(-1.0);
        }
        gap.floor() as i64
    }

    fn edges(&self) -> Vec<Edge> {
        match self {
            Shape::Box(r) => {
                let c = [
                    r.min,
                    Pt::new(r.max.x, r.min.y),
                    r.max,
                    Pt::new(r.min.x, r.max.y),
                ];
                (0..4)
                    .map(|i| (Segment::new(c[i], c[(i + 1) % 4]), 0.0))
                    .collect()
            }
            Shape::Disc { centre, radius } => {
                vec![(Segment::new(*centre, *centre), *radius as f64)]
            }
            Shape::Line { a, b } => vec![(Segment::new(*a, *b), 0.0)],
            Shape::Area { points } => {
                let n = points.len();
                (0..n)
                    .map(|i| (Segment::new(points[i], points[(i + 1) % n]), 0.0))
                    .collect()
            }
        }
    }

    /// Whether `p` is strictly inside the area the shape fills; a disc and a line answer through their edges
    fn covers(&self, p: Pt) -> bool {
        match self {
            Shape::Box(r) => r.min.x < p.x && p.x < r.max.x && r.min.y < p.y && p.y < r.max.y,
            Shape::Area { points, .. } => in_polygon(points, p),
            Shape::Disc { .. } | Shape::Line { .. } => false,
        }
    }
}

/// Whether `p` is inside the polygon, by the even-odd rule
fn in_polygon(points: &[Pt], p: Pt) -> bool {
    let n = points.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x as f64 + (p.y - a.y) as f64 * (b.x - a.x) as f64 / (b.y - a.y) as f64;
            if (p.x as f64) < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// How far apart two items drawn as several shapes each are, when it is under `limit`: the closest pair of shapes,
/// negative when they share area. Shape boxes at `limit` or beyond are not measured: a shape is never farther from
/// another than its box is.
pub fn separation_under(a: &[Shape], b: &[Shape], limit: i64) -> Option<i64> {
    let mut best = i64::MAX;
    for x in a {
        let bx = x.bbox();
        for y in b {
            if bx.separation(y.bbox()) < best.min(limit) {
                best = best.min(x.separation(y));
            }
        }
    }
    (best < limit).then_some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (i64, i64), b: (i64, i64)) -> Shape {
        Shape::Line {
            a: Pt::new(a.0, a.1),
            b: Pt::new(b.0, b.1),
        }
    }

    #[test]
    fn shapes_are_measured_by_their_outlines() {
        let square = Shape::Box(Rect::of(Pt::new(0, 0), Pt::new(10, 10)));
        // Through the box, inside it, beside it by 5
        assert!(square.separation(&line((-5, 5), (15, 5))) < 0);
        assert!(square.separation(&line((2, 2), (8, 8))) < 0);
        assert_eq!(square.separation(&line((15, 0), (15, 10))), 5);
        // The diagonal of a box that a box-only test would call overlapping
        assert_eq!(
            line((0, 0), (10, 10)).separation(&line((10, 0), (20, 10))),
            7
        );
        let disc = Shape::Disc {
            centre: Pt::new(30, 5),
            radius: 5,
        };
        assert_eq!(square.separation(&disc), 15);
        let triangle = Shape::Area {
            points: vec![Pt::new(-20, -20), Pt::new(40, -20), Pt::new(10, 40)],
        };
        assert!(triangle.separation(&square) < 0);
    }

    #[test]
    fn several_shapes_by_their_closest_pair() {
        let a = [line((0, 0), (0, 10)), line((5, 0), (5, 10))];
        let b = [line((8, 0), (8, 10))];
        assert_eq!(separation_under(&a, &b, 10), Some(3));
        assert_eq!(separation_under(&a, &b, 3), None);
        assert_eq!(separation_under(&a, &[], 10), None);
    }
}
