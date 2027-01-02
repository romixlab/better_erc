//! Rows of break-off holes ("mouse bites"): small holes without copper in a straight line, where a tab holds the board
//! in its panel and is broken there. No board file says what they are, so they are known by their shape and place.

use super::copper::Copper;
use super::{NM_PER_MM, distance};
use crate::outline::shape_points;
use erc_model::layout::{Geom, Layout, Pt, Shape, pt_mm};

/// The widest hole of a perforation, mm; wider ones are pegs or screws
const HOLE_MAX_MM: f64 = 1.2;

/// The fewest holes in a row
const HOLES_MIN: usize = 3;

/// The widest pitch as a multiple of the diameter: farther apart, the tab would not break along the holes
const PITCH_MAX: f64 = 2.2;

/// How far a hole may be off its even place in the row, as a share of the pitch
const UNEVEN: f64 = 0.1;

/// How much two holes of a row may differ in diameter, nm
const ALIKE_NM: i64 = 10_000;

/// How far past its last hole a row may run before it meets the cut edge of the board, as a multiple of the pitch
const TO_EDGE: f64 = 2.0;

/// Holes of one row, in order
#[derive(Clone, Debug, PartialEq)]
pub struct Perforation {
    pub holes: Vec<Pt>,
    /// The diameter of the holes, nm
    pub diameter: i64,
}

impl Perforation {
    /// The strip that the holes lie in, to measure from
    pub fn strip(&self) -> Copper {
        Copper {
            points: self.holes.clone(),
            radius: self.diameter / 2,
            closed: false,
        }
    }
}

/// A round hole without copper
#[derive(Clone, Copy)]
struct Hole {
    at: Pt,
    diameter: i64,
}

/// The circle of an outline that is small enough for a hole of a perforation
fn small_circle(shape: &Shape) -> Option<Hole> {
    let Geom::Circle { center, radius } = shape.geom else {
        return None;
    };
    let diameter = 2 * radius;
    (diameter > 0 && diameter as f64 <= HOLE_MAX_MM * NM_PER_MM).then_some(Hole {
        at: center,
        diameter,
    })
}

/// The round holes without copper that are small enough: pads without plating, and circles of the outline
fn holes(layout: &Layout) -> Vec<Hole> {
    let pads = layout.pads.iter().filter_map(|p| {
        let drill = p.drill.filter(|d| d.x == d.y)?;
        let is_small = drill.x > 0 && drill.x as f64 <= HOLE_MAX_MM * NM_PER_MM;
        (p.kind == "np_thru_hole" && is_small).then_some(Hole {
            at: p.at,
            diameter: drill.x,
        })
    });
    let mut out: Vec<Hole> = pads
        .chain(layout.outline().filter_map(small_circle))
        .collect();
    out.sort_by_key(|h| h.at);
    out.dedup_by_key(|h| h.at);
    out
}

/// The rows of evenly spaced holes, each as the places of its holes in the list
fn rows(holes: &[Hole]) -> Vec<Vec<usize>> {
    let at = |from: Pt, pitch: f64, like: &Hole| {
        holes.iter().position(|h| {
            (h.diameter - like.diameter).abs() <= ALIKE_NM && distance(h.at, from) <= UNEVEN * pitch
        })
    };
    let mut out = Vec::new();
    for (i, a) in holes.iter().enumerate() {
        // The holes are sorted by place, so a row is found once, from its first hole on
        for (j, b) in holes.iter().enumerate().skip(i + 1) {
            let pitch = distance(a.at, b.at);
            if (a.diameter - b.diameter).abs() > ALIKE_NM
                || pitch > PITCH_MAX * a.diameter as f64
                || pitch <= a.diameter as f64
            {
                continue;
            }
            let beyond =
                |from: Pt, towards: Pt| Pt::new(2 * towards.x - from.x, 2 * towards.y - from.y);
            if at(beyond(b.at, a.at), pitch, a).is_some() {
                continue;
            }
            let mut row = vec![i, j];
            while let [.., before, last] = row[..]
                && let Some(next) = at(beyond(holes[before].at, holes[last].at), pitch, a)
                && !row.contains(&next)
            {
                row.push(next);
            }
            if row.len() >= HOLES_MIN {
                out.push(row);
            }
        }
    }
    out
}

/// The perforations of a board: rows of at least three small holes of one diameter, close together, that lie along a
/// cut edge, no farther from it than from each other, or run into one at both ends. A row farther inside is none.
/// Holes in a grid, such as those over a buzzer or a fan, are none.
pub fn perforations(layout: &Layout) -> Vec<Perforation> {
    let holes = holes(layout);
    let rows = rows(&holes);
    let is_in_grid = |row: &Vec<usize>| {
        let shared = |other: &&Vec<usize>| *other != row && other.iter().any(|h| row.contains(h));
        rows.iter().any(|other| shared(&other))
    };
    let edges: Vec<Copper> = layout
        .outline()
        .filter(|s| small_circle(s).is_none())
        .map(|s| {
            let (points, closed) = shape_points(&s.geom);
            let mut points: Vec<Pt> = points.into_iter().map(|[x, y]| pt_mm(x, y)).collect();
            if closed {
                points.extend(points.first().copied());
            }
            Copper {
                points,
                radius: 0,
                closed: false,
            }
        })
        .collect();
    let meets = |line: &Copper, reach: f64| {
        let mut near = edges.iter().filter_map(|e| e.nearest(line));
        near.any(|n| n.gap <= reach)
    };
    // From the last hole on, away from the one at the other end
    let runs_into = |end: Pt, from: Pt, pitch: f64| {
        let share = TO_EDGE * pitch / distance(from, end);
        let on = |from: i64, end: i64| end + ((end - from) as f64 * share).round() as i64;
        let way = vec![end, Pt::new(on(from.x, end.x), on(from.y, end.y))];
        meets(&Copper::line(way, 0), 0.0)
    };
    rows.iter()
        .filter(|row| !is_in_grid(row))
        .filter(|row| {
            let (first, last) = (holes[row[0]].at, holes[row[row.len() - 1]].at);
            let pitch = distance(first, last) / (row.len() - 1) as f64;
            let is_at_edge = |end: Pt, from: Pt| {
                meets(&Copper::point(end), pitch) || runs_into(end, from, pitch)
            };
            is_at_edge(first, last) && is_at_edge(last, first)
        })
        .map(|row| Perforation {
            holes: row.iter().map(|i| holes[*i].at).collect(),
            diameter: holes[row[0]].diameter,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::layout::LayerRole;

    fn outline(geom: Geom) -> Shape {
        Shape {
            layer: erc_model::layer::kicad::named(LayerRole::Outline),
            geom,
            width: 0,
            filled: false,
        }
    }

    /// A board of 30 by 20 mm with holes of 0.5 mm in its outline
    fn board(holes: &[(f64, f64)]) -> Layout {
        let mut layout = Layout::default();
        let edge = Geom::Rect(pt_mm(0.0, 0.0), pt_mm(30.0, 20.0));
        layout.graphics.push(outline(edge));
        layout.graphics.extend(holes.iter().map(|(x, y)| {
            outline(Geom::Circle {
                center: pt_mm(*x, *y),
                radius: 250_000,
            })
        }));
        layout
    }

    #[test]
    fn a_row_at_the_edge() {
        let holes = [(12.0, -0.2), (10.4, -0.2), (11.2, -0.2), (9.6, -0.2)];
        let found = perforations(&board(&holes));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].holes.len(), 4);
        assert_eq!(found[0].diameter, 500_000);
        let near = found[0].strip().nearest(&Copper::point(pt_mm(11.0, 2.8)));
        assert!((near.unwrap().gap - 2.75e6).abs() < 1.0);
    }

    #[test]
    fn a_tab_with_a_row_on_each_side() {
        let row = |y: f64| (0..5).map(move |i| (10.0 + 0.8 * f64::from(i), y));
        let holes: Vec<(f64, f64)> = row(0.0).chain(row(-2.0)).collect();
        // The second row is 2 mm outside the board, beside no edge of this one
        assert_eq!(perforations(&board(&holes)).len(), 1);
    }

    // A tab between two slots, its holes 1 mm inside the edge of the board: the row runs into the slots
    #[test]
    fn a_row_between_two_slots() {
        let mut layout = board(&[(10.0, 1.0), (10.8, 1.0), (11.6, 1.0)]);
        for (from, to) in [(4.0, 9.2), (12.4, 18.0)] {
            let slot = Geom::Rect(pt_mm(from, 0.5), pt_mm(to, 2.5));
            layout.graphics.push(outline(slot));
        }
        assert_eq!(perforations(&layout).len(), 1);
    }

    #[test]
    fn other_holes() {
        let none = |holes: &[(f64, f64)]| perforations(&board(holes)).is_empty();
        assert!(none(&[(10.0, 0.0), (10.8, 0.0)]), "two holes");
        assert!(none(&[(10.0, 10.0), (10.8, 10.0), (11.6, 10.0)]), "inside");
        assert!(none(&[(10.0, 0.5), (12.0, 0.5), (14.0, 0.5)]), "far apart");
        let vents = [(10.0, 1.2), (10.8, 1.2), (11.6, 1.2)];
        assert!(none(&vents), "along an edge and inside it");
        let grid: Vec<(f64, f64)> = (0..9)
            .map(|i| (10.0 + 0.8 * f64::from(i % 3), 0.8 * f64::from(i / 3)))
            .collect();
        assert!(none(&grid), "a grid");
    }
}
