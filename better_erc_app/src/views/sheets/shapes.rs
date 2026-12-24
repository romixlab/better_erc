//! The shapes of a sheet as paths: boxes, flags, arcs and curves, in nanometres.

use better_erc::model::geometry::{Dir, Rect, Stroke};
use better_erc::model::layout::Pt;
use paint_list::kurbo::{self, Arc, BezPath, Circle, CubicBez, Point, Shape, Vec2};
use std::f64::consts::TAU;

/// The line width of KiCad's default settings, nanometres
pub(super) const LINE: i64 = 152_400;
/// How far a curve may be from the exact one, nanometres
const TOLERANCE: f64 = 100.0;

pub(super) fn point(p: Pt) -> Point {
    Point::new(p.x as f64, p.y as f64)
}

pub(super) fn boxed(r: Rect) -> kurbo::Rect {
    kurbo::Rect::from_points(point(r.min), point(r.max))
}

/// The place on the sheet, on a whole nanometre
pub(super) fn place(p: Point) -> Pt {
    Pt::new(p.x.round() as i64, p.y.round() as i64)
}

/// A solid line `width` nanometres wide, 0 for the default
pub(super) fn solid(width: i64) -> paint_list::Stroke {
    paint_list::Stroke::new(if width > 0 { width } else { LINE } as f64)
}

/// A line in the width and the style a file gives it: `dash`, `dot`, `dash_dot`, or solid
pub(super) fn styled(stroke: &Stroke) -> paint_list::Stroke {
    let line = solid(stroke.width);
    match stroke.style.as_str() {
        "dash" => line.dashed([8.0, 4.0]),
        "dot" => line.dashed([1.0, 3.0]),
        "dash_dot" => line.dashed([8.0, 3.0, 1.0, 3.0]),
        "dash_dot_dot" => line.dashed([8.0, 3.0, 1.0, 3.0, 1.0, 3.0]),
        _ => line,
    }
}

/// Straight lines from point to point
pub(super) fn polyline(points: &[Pt]) -> BezPath {
    let mut path = BezPath::new();
    let mut points = points.iter().map(|p| point(*p));
    if let Some(first) = points.next() {
        path.move_to(first);
    }
    points.for_each(|p| path.line_to(p));
    path
}

/// The shape of a graphic item by the kind a file calls it
pub(super) fn graphic(kind: &str, points: &[Pt], bbox: Rect) -> BezPath {
    match (kind, points) {
        ("rectangle", _) => boxed(bbox).to_path(TOLERANCE),
        ("circle", _) => {
            let r = boxed(bbox);
            Circle::new(r.center(), r.width() / 2.0).to_path(TOLERANCE)
        }
        ("arc", &[a, b, c]) => arc(a, b, c),
        ("bezier", &[a, b, c, d]) => {
            CubicBez::new(point(a), point(b), point(c), point(d)).to_path(TOLERANCE)
        }
        _ => polyline(points),
    }
}

/// The arc from `a` through `b` to `c`; straight lines when they lie on one
fn arc(a: Pt, b: Pt, c: Pt) -> BezPath {
    let ends = [point(a), point(b), point(c)];
    let Some(centre) = centre(ends) else {
        return polyline(&[a, b, c]);
    };
    let [start, middle, end] = ends.map(|p| (p - centre).atan2());
    let turn = |to: f64| (to - start).rem_euclid(TAU);
    // The other way round when the middle does not come before the end
    let sweep = match turn(middle) <= turn(end) {
        true => turn(end),
        false => turn(end) - TAU,
    };
    let radius = ends[0].distance(centre);
    Arc::new(centre, Vec2::splat(radius), start, sweep, 0.0).to_path(TOLERANCE)
}

/// The centre of the circle through three points; `None` when they lie on a line
fn centre([a, b, c]: [Point; 3]) -> Option<Point> {
    // From `a`, so that the squares stay small
    let (b, c) = (b - a, c - a);
    let d = 2.0 * b.cross(c);
    let (b2, c2) = (b.hypot2(), c.hypot2());
    if d.abs() < 1e-6 * (b2 + c2) {
        return None;
    }
    Some(a + Vec2::new(c.y * b2 - b.y * c2, b.x * c2 - c.x * b2) / d)
}

/// The outline of a label's flag, from the connection point `at` along `runs`: pointed where the signal goes.
/// `length` is that of the whole flag, `half` half its height.
pub(super) fn flag(at: Pt, runs: Dir, (length, half): (i64, i64), shape: &str) -> BezPath {
    let (dx, dy) = runs.step();
    // Along the text, then to its side
    let corner = |along: i64, side: i64| {
        Pt::new(at.x + dx * along - dy * side, at.y + dy * along + dx * side)
    };
    let (is_in, is_out) = match shape {
        "input" => (true, false),
        "output" => (false, true),
        "bidirectional" | "tri_state" => (true, true),
        _ => (false, false),
    };
    let tip = half.min(length / 2);
    let near = if is_in { tip } else { 0 };
    let far = if is_out { length - tip } else { length };
    let mut path = polyline(&[
        corner(0, 0),
        corner(near, -half),
        corner(far, -half),
        corner(length, 0),
        corner(far, half),
        corner(near, half),
    ]);
    path.close_path();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: i64 = 1_000_000;

    #[test]
    fn an_arc_goes_through_its_middle() {
        for y in [R, -R] {
            let path = arc(Pt::new(R, 0), Pt::new(0, y), Pt::new(-R, 0));
            let bounds = path.bounding_box();
            let far = if y > 0 { bounds.y1 } else { bounds.y0 };
            assert!((far - y as f64).abs() < 200.0, "{bounds:?}");
            assert!((bounds.height() - R as f64).abs() < 200.0, "{bounds:?}");
        }
    }

    #[test]
    fn an_arc_of_points_on_a_line_is_the_line() {
        let [a, b, c] = [0, 5, 10].map(|v| Pt::new(v, v));
        assert_eq!(arc(a, b, c), polyline(&[a, b, c]));
    }

    #[test]
    fn a_flag_points_where_the_signal_goes() {
        let xs = |shape| {
            let path = flag(Pt::new(0, 0), Dir::Right, (100, 10), shape);
            let ends = path.elements().iter().filter_map(|e| e.end_point());
            ends.map(|p| p.x as i64).collect::<Vec<_>>()
        };
        assert_eq!(xs("input"), [0, 10, 100, 100, 100, 10]);
        assert_eq!(xs("output"), [0, 0, 90, 100, 90, 0]);
        assert_eq!(xs("passive"), [0, 0, 100, 100, 100, 0]);
    }
}
