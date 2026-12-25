//! The lines of a sheet's graphics, and where its title block is.

use erc_model::Pt;
use erc_model::geometry::{DrawnGraphic, Rect, Segment, SheetGeometry};
use std::f64::consts::TAU;

/// How many straight lines stand for a full circle and for a curve
const LINES: usize = 32;

/// The lines a graphic is drawn along, those of a curve close to it
pub(super) fn of(graphic: &DrawnGraphic) -> Vec<Segment> {
    let points: Vec<Pt> = match (graphic.kind.as_str(), graphic.points.as_slice()) {
        ("rectangle", _) => {
            let (a, b) = (graphic.bbox.min, graphic.bbox.max);
            vec![a, Pt::new(b.x, a.y), b, Pt::new(a.x, b.y), a]
        }
        ("circle", _) => {
            let (a, b) = (graphic.bbox.min, graphic.bbox.max);
            let middle = ((a.x + b.x) as f64 / 2.0, (a.y + b.y) as f64 / 2.0);
            along(middle, (b.x - a.x) as f64 / 2.0, (0.0, TAU))
        }
        ("arc", &[a, b, c]) => arc(a, b, c),
        ("bezier", &[a, b, c, d]) => {
            let at = |i: usize| {
                let t = i as f64 / LINES as f64;
                let u = 1.0 - t;
                let parts = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                let sum = |of: fn(Pt) -> i64| {
                    let of = [a, b, c, d].map(|p| of(p) as f64);
                    of.iter().zip(parts).map(|(v, part)| v * part).sum::<f64>()
                };
                Pt::new(sum(|p| p.x).round() as i64, sum(|p| p.y).round() as i64)
            };
            (0..=LINES).map(at).collect()
        }
        (_, points) => points.to_vec(),
    };
    points
        .windows(2)
        .map(|p| Segment::new(p[0], p[1]))
        .collect()
}

/// Points on a circle from an angle on, over a turn
fn along((x, y): (f64, f64), radius: f64, (from, turn): (f64, f64)) -> Vec<Pt> {
    let at = |i: usize| {
        let (sin, cos) = (from + turn * i as f64 / LINES as f64).sin_cos();
        let (x, y) = (x + radius * cos, y + radius * sin);
        Pt::new(x.round() as i64, y.round() as i64)
    };
    (0..=LINES).map(at).collect()
}

/// The arc from `a` through `b` to `c`; straight lines when they lie on one
fn arc(a: Pt, b: Pt, c: Pt) -> Vec<Pt> {
    // From `a`, so that the squares stay small
    let from_a = |p: Pt| ((p.x - a.x) as f64, (p.y - a.y) as f64);
    let ((bx, by), (cx, cy)) = (from_a(b), from_a(c));
    let d = 2.0 * (bx * cy - by * cx);
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    if d.abs() < 1e-6 * (b2 + c2) {
        return vec![a, b, c];
    }
    let (x, y) = ((cy * b2 - by * c2) / d, (bx * c2 - cx * b2) / d);
    let angle = |(px, py): (f64, f64)| (py - y).atan2(px - x);
    let start = angle((0.0, 0.0));
    let turn = |to: f64| (to - start).rem_euclid(TAU);
    let (middle, end) = (turn(angle((bx, by))), turn(angle((cx, cy))));
    // The other way round when the middle does not come before the end
    let sweep = if middle <= end { end } else { end - TAU };
    let centre = (a.x as f64 + x, a.y as f64 + y);
    along(centre, x.hypot(y), (start, sweep))
}

/// The margin between the paper and its frame, the width of the title block and the height of its lines, nanometres,
/// as the app draws them
const MARGIN: i64 = 10_000_000;
const BLOCK: i64 = 108_000_000;
const BLOCK_LINE: i64 = 5_000_000;

/// The box of the title block: as high as the lines that say something, the last of which names the sheet
pub(super) fn title_block(g: &SheetGeometry) -> Rect {
    let block = &g.title_block;
    let comments = block.comments.iter().filter(|(_, text)| !text.is_empty());
    let has_date = !block.date.is_empty() || !block.rev.is_empty();
    let own = [!block.company.is_empty(), !block.title.is_empty(), has_date];
    let lines = comments.count() + own.iter().filter(|has| **has).count() + 1;
    let (width, height) = g.paper_size;
    let corner = Pt::new(width - MARGIN, height - MARGIN);
    let top = corner.y - BLOCK_LINE * lines as i64;
    Rect::of(Pt::new(corner.x - BLOCK, top), corner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arc_goes_through_its_points_on_the_side_of_the_middle_one() {
        const R: i64 = 1_000_000;
        for y in [R, -R] {
            let ends = [Pt::new(R, 0), Pt::new(0, y), Pt::new(-R, 0)];
            let points = arc(ends[0], ends[1], ends[2]);
            assert_eq!((points[0], points[LINES]), (ends[0], ends[2]));
            assert_eq!(points[LINES / 2], ends[1]);
        }
        let line = [Pt::new(0, 0), Pt::new(5, 0), Pt::new(9, 0)];
        assert_eq!(arc(line[0], line[1], line[2]), line);
    }
}
