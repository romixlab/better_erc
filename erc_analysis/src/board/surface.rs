//! The way along the surface of a board between two pieces of copper: straight where nothing is cut out between them,
//! else round the corners of the cutouts and of the holes without plating

use super::{distance, holds};
use crate::outline::{pad_hole, shape_points};
use draw_check::{Rect, Segment};
use erc_model::layout::{Layout, Pt};
use erc_model::pt_mm;
use std::collections::BTreeSet;

/// The rounding of a place on a slanted edge, nm
const ROUNDING_NM: f64 = 1_500.0;

/// A line closer to the direction of an edge than this cosine from its normal runs along the edge
const ALONG_COSINE_MAX: f64 = 1e-3;

/// How many corners a way is looked for among, at most
const CORNERS_MAX: usize = 400;

/// The edges of a board, its cutouts and its holes without plating
#[derive(Clone, Debug, Default)]
pub struct Surface {
    /// Every edge, curves as short straight pieces
    edges: Vec<Segment>,
    /// How many of them, from the first, belong to the outline and the cutouts
    drawn: usize,
    /// The holes without plating
    holes: Vec<Vec<Pt>>,
    /// The ends of all edges, each once
    corners: Vec<Pt>,
}

/// A piece of copper that a way starts or ends at
pub struct End<'e> {
    pub bbox: Rect,
    /// How far a place is from the copper, nm, and the point of the copper that is nearest to it
    pub nearest: &'e dyn Fn(Pt) -> Option<(f64, Pt)>,
}

/// A way over the surface
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// From copper to copper, nm
    pub length: f64,
    /// The corners it turns at
    pub corners: Vec<Pt>,
}

/// What the search for a way round the cutouts comes to
#[derive(Clone, Debug, PartialEq)]
pub enum Round {
    /// This way is short enough
    Way(Way),
    /// No way is
    Far,
    /// No short way was found, and not all corners were looked at
    Unknown,
}

/// A corner that a way may turn at
struct Corner {
    at: Pt,
    /// From the one and from the other end, nm, with the point there
    ends: [(f64, Pt); 2],
    /// The shortest way to it that was found
    length: f64,
    before: Option<usize>,
    done: bool,
}

/// The pieces between points, and back to the first when they close
fn joined(points: &[Pt], closed: bool) -> Vec<Segment> {
    let mut out: Vec<Segment> = points
        .windows(2)
        .map(|p| Segment::new(p[0], p[1]))
        .collect();
    if let (true, Some(first), Some(last)) = (closed, points.first(), points.last()) {
        out.push(Segment::new(*last, *first));
    }
    out
}

/// Where `edge` meets `line`, as shares of its length; both ends of an edge that lies along it
fn meets(line: Segment, edge: Segment) -> Vec<f64> {
    let (dx, dy) = ((line.b.x - line.a.x) as f64, (line.b.y - line.a.y) as f64);
    let (ex, ey) = ((edge.b.x - edge.a.x) as f64, (edge.b.y - edge.a.y) as f64);
    let (length, other) = (dx.hypot(dy), ex.hypot(ey));
    if length == 0.0 || other == 0.0 {
        return Vec::new();
    }
    let from_start = |p: Pt| ((p.x - line.a.x) as f64, (p.y - line.a.y) as f64);
    let (ax, ay) = from_start(edge.a);
    let turn = dx * ey - dy * ex;
    if turn.abs() < 1e-6 * length * other {
        let aside = (ax * dy - ay * dx).abs() / length;
        if aside > ROUNDING_NM {
            return Vec::new();
        }
        let along = |p: Pt| {
            let (x, y) = from_start(p);
            (x * dx + y * dy) / (length * length)
        };
        return [along(edge.a), along(edge.b)]
            .into_iter()
            .filter(|t| (0.0..=1.0).contains(t))
            .collect();
    }
    // A few nanometres past the ends, so that a line through a corner does not slip between its two edges
    let slack = |of: f64| 2.0 * length * other / turn.abs() / of;
    let on_line = (ax * ey - ay * ex) / turn;
    let on_edge = (ax * dy - ay * dx) / turn;
    let within = |share: f64, slack: f64| (-slack..=1.0 + slack).contains(&share);
    if within(on_line, slack(length)) && within(on_edge, slack(other)) {
        vec![on_line.clamp(0.0, 1.0)]
    } else {
        Vec::new()
    }
}

impl Surface {
    /// The surface of a board: its outline and cutouts, those that footprints bring included, and its holes without
    /// plating
    pub fn of(layout: &Layout) -> Surface {
        let place = |p: [f64; 2]| pt_mm(p[0], p[1]);
        let mut edges: Vec<Segment> = Vec::new();
        for shape in layout.outline() {
            let (points, closed) = shape_points(&shape.geom);
            let points: Vec<Pt> = points.into_iter().map(place).collect();
            edges.extend(joined(&points, closed));
        }
        let drawn = edges.len();
        let bare = layout.pads.iter().filter(|p| p.kind == "np_thru_hole");
        let holes: Vec<Vec<Pt>> = bare
            .filter_map(|p| Some(pad_hole(p)?.into_iter().map(place).collect()))
            .collect();
        edges.extend(holes.iter().flat_map(|h| joined(h, true)));
        let places: BTreeSet<(i64, i64)> = edges
            .iter()
            .flat_map(|e| [e.a, e.b])
            .map(|p| (p.x, p.y))
            .collect();
        Surface {
            corners: places.into_iter().map(|(x, y)| Pt::new(x, y)).collect(),
            edges,
            drawn,
            holes,
        }
    }

    /// Whether there is board at a place: on an edge, or inside the outline and in no cutout or hole
    fn has(&self, at: Pt) -> bool {
        if self.edges.iter().any(|e| e.distance_to(at) <= ROUNDING_NM) {
            return true;
        }
        let right = self.edges[..self.drawn].iter().filter(|e| {
            (e.a.y > at.y) != (e.b.y > at.y) && {
                let along = (at.y - e.a.y) as f64 / (e.b.y - e.a.y) as f64;
                (at.x as f64) < e.a.x as f64 + along * (e.b.x - e.a.x) as f64
            }
        });
        right.count() % 2 == 1 && !self.holes.iter().any(|h| holds(h, at))
    }

    /// Whether an opening is narrower than `slot` nm where a line along the unit vector `way` enters it: measured
    /// straight across from the edge there, whatever the angle of the line
    fn is_narrow(&self, at: Pt, way: (f64, f64), slot: f64) -> bool {
        let here = self
            .edges
            .iter()
            .filter(|e| e.distance_to(at) <= ROUNDING_NM);
        here.filter_map(|e| {
            let (x, y) = ((e.b.x - e.a.x) as f64, (e.b.y - e.a.y) as f64);
            let length = x.hypot(y);
            let normal = (y / length, -x / length);
            let towards = normal.0 * way.0 + normal.1 * way.1;
            let far = slot * towards.signum();
            let end = |from: i64, share: f64| from + (share * far).round() as i64;
            (length > 0.0 && towards.abs() > ALONG_COSINE_MAX)
                .then(|| Segment::new(at, Pt::new(end(at.x, normal.0), end(at.y, normal.1))))
        })
        .any(|across| {
            let around = across.bbox().grown(ROUNDING_NM as i64);
            let near = self.edges.iter().filter(|e| e.bbox().touches(around));
            near.flat_map(|e| meets(across, *e)).any(|share| {
                let width = share * slot;
                width > ROUNDING_NM && width < slot - ROUNDING_NM
            })
        })
    }

    /// Whether the straight line between two places on the board stays on it. An opening narrower than `slot` nm
    /// counts as closed, and so does a wider one that the line crosses in less than that.
    pub fn open(&self, from: Pt, to: Pt, slot: f64) -> bool {
        let line = Segment::new(from, to);
        let length = distance(from, to);
        let around = line.bbox();
        let mut stops: Vec<f64> = self
            .edges
            .iter()
            .filter(|e| e.bbox().grown(ROUNDING_NM as i64).touches(around))
            .flat_map(|e| meets(line, *e))
            .collect();
        if stops.is_empty() {
            return true;
        }
        stops.extend([0.0, 1.0]);
        stops.sort_by(f64::total_cmp);
        let at = |share: f64| {
            let along = |a: i64, b: i64| a + ((b - a) as f64 * share).round() as i64;
            Pt::new(along(from.x, to.x), along(from.y, to.y))
        };
        // The stretches off the board, as shares of the line
        let mut off: Vec<[f64; 2]> = Vec::new();
        let mut is_off = false;
        for two in stops.windows(2) {
            if (two[1] - two[0]) * length <= ROUNDING_NM {
                continue;
            }
            if self.has(at(two[0].midpoint(two[1]))) {
                is_off = false;
                continue;
            }
            match off.last_mut().filter(|_| is_off) {
                Some(stretch) => stretch[1] = two[1],
                None => off.push([two[0], two[1]]),
            }
            is_off = true;
        }
        let way = (
            (to.x - from.x) as f64 / length,
            (to.y - from.y) as f64 / length,
        );
        !off.into_iter().any(|[start, end]| {
            (end - start) * length + ROUNDING_NM >= slot
                && !self.is_narrow(at(start), way, slot)
                && !self.is_narrow(at(end), (-way.0, -way.1), slot)
        })
    }

    /// The shortest way from one piece of copper to another that turns at a corner of a cutout, when it is shorter
    /// than `within` nm. Openings count as closed as [`Surface::open`] says. Of very many corners only those nearest
    /// to both ends are looked at. The way is one that is there: a still shorter one may be missed where the nearest
    /// point of the copper cannot be reached straight from a corner.
    pub fn way(&self, ends: [&End; 2], slot: f64, within: f64) -> Round {
        let mut corners = self.corners(ends, within);
        let is_cut = corners.len() > CORNERS_MAX;
        if is_cut {
            let least = |c: &Corner| c.ends[0].0 + c.ends[1].0;
            corners.sort_by(|a, b| least(a).total_cmp(&least(b)));
            corners.truncate(CORNERS_MAX);
        }
        for c in &mut corners {
            let (gap, from) = c.ends[0];
            if self.open(from, c.at, slot) {
                c.length = gap;
            }
        }
        let mut best = within;
        let mut last = None;
        loop {
            let open = corners.iter().enumerate().filter(|(_, c)| !c.done);
            let next = open.min_by(|(_, a), (_, b)| a.length.total_cmp(&b.length));
            let Some((i, _)) = next.filter(|(_, c)| c.length < best) else {
                break;
            };
            corners[i].done = true;
            let (at, length) = (corners[i].at, corners[i].length);
            let (rest, to) = corners[i].ends[1];
            if length + rest < best && self.open(at, to, slot) {
                best = length + rest;
                last = Some(i);
            }
            for c in corners.iter_mut().filter(|c| !c.done) {
                let reached = length + distance(at, c.at);
                if reached < c.length && reached + c.ends[1].0 < best && self.open(at, c.at, slot) {
                    c.length = reached;
                    c.before = Some(i);
                }
            }
        }
        if last.is_none() {
            return if is_cut { Round::Unknown } else { Round::Far };
        }
        let mut turns = Vec::new();
        let mut step = last;
        while let Some(i) = step {
            turns.push(corners[i].at);
            step = corners[i].before;
        }
        turns.reverse();
        Round::Way(Way {
            length: best,
            corners: turns,
        })
    }

    /// The corners that a way shorter than `within` can turn at
    fn corners(&self, ends: [&End; 2], within: f64) -> Vec<Corner> {
        self.corners
            .iter()
            .filter_map(|&at| {
                let boxed: i64 = ends
                    .iter()
                    .map(|e| e.bbox.separation(Rect::of(at, at)).max(0))
                    .sum();
                if boxed as f64 >= within {
                    return None;
                }
                let [(a, from), (b, to)] = [(ends[0].nearest)(at)?, (ends[1].nearest)(at)?];
                let (a, b) = (a.max(0.0), b.max(0.0));
                (a + b < within).then_some(Corner {
                    at,
                    ends: [(a, from), (b, to)],
                    length: f64::INFINITY,
                    before: None,
                    done: false,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::NM_PER_MM;
    use erc_model::layer::kicad;
    use erc_model::layout::{Geom, Shape};

    fn edge(geom: Geom) -> Shape {
        Shape {
            layer: kicad::layer("Edge.Cuts"),
            geom,
            width: 100_000,
            filled: false,
        }
    }

    /// A board of 40 by 40 mm with these cutouts
    fn board(cutouts: Vec<Geom>) -> Surface {
        let rim = Geom::Rect(pt_mm(0.0, 0.0), pt_mm(40.0, 40.0));
        Surface::of(&Layout {
            graphics: [rim].into_iter().chain(cutouts).map(edge).collect(),
            ..Layout::default()
        })
    }

    fn slot(from: (f64, f64), to: (f64, f64)) -> Geom {
        Geom::Rect(pt_mm(from.0, from.1), pt_mm(to.0, to.1))
    }

    /// The way between two places
    fn round(s: &Surface, from: (f64, f64), to: (f64, f64), slot: f64, within: f64) -> Round {
        let [a, b] = [from, to].map(|(x, y)| pt_mm(x, y));
        let from_a = |p: Pt| Some((distance(a, p), a));
        let from_b = |p: Pt| Some((distance(b, p), b));
        let ends = [
            End {
                bbox: Rect::of(a, a),
                nearest: &from_a,
            },
            End {
                bbox: Rect::of(b, b),
                nearest: &from_b,
            },
        ];
        s.way([&ends[0], &ends[1]], slot * NM_PER_MM, within * NM_PER_MM)
    }

    /// The length of the way between two places, mm
    fn way(s: &Surface, from: (f64, f64), to: (f64, f64), slot: f64, within: f64) -> Option<f64> {
        match round(s, from, to, slot, within) {
            Round::Way(found) => Some(found.length / NM_PER_MM),
            Round::Far | Round::Unknown => None,
        }
    }

    #[test]
    fn straight_lines() {
        let s = board(vec![slot((18.0, 10.0), (22.0, 30.0))]);
        let open = |a: (f64, f64), b: (f64, f64), slot: f64| {
            s.open(pt_mm(a.0, a.1), pt_mm(b.0, b.1), slot * NM_PER_MM)
        };
        assert!(open((5.0, 5.0), (35.0, 5.0), 1.0));
        assert!(!open((15.0, 20.0), (25.0, 20.0), 1.0));
        // Along an edge of the cutout, and past its corner
        assert!(open((18.0, 10.0), (18.0, 30.0), 1.0));
        assert!(open((18.0, 5.0), (18.0, 35.0), 1.0));
        // From corner to corner through the cutout
        assert!(!open((18.0, 10.0), (22.0, 30.0), 1.0));
        // One that the line crosses in less than the width that counts
        assert!(open((15.0, 20.0), (25.0, 20.0), 4.1));
        // Over a notch in the edge
        let notched = board(vec![slot((18.0, -1.0), (22.0, 5.0))]);
        assert!(!notched.open(pt_mm(10.0, 2.0), pt_mm(30.0, 2.0), 1.0));
    }

    #[test]
    fn a_slot_has_one_width_at_every_angle() {
        // 0.8 mm wide, crossed at 45 degrees in 1.13 mm
        let s = board(vec![slot((18.0, 10.0), (18.8, 30.0))]);
        let open = |slot: f64| s.open(pt_mm(16.0, 18.0), pt_mm(20.8, 22.8), slot * NM_PER_MM);
        assert!(open(1.0));
        assert!(!open(0.7));
        // A round hole of 3 mm stays as wide as it is where the line crosses it
        let circle = Geom::Circle {
            center: pt_mm(20.0, 20.0),
            radius: 1_500_000,
        };
        let s = board(vec![circle]);
        assert!(!s.open(pt_mm(15.0, 20.0), pt_mm(25.0, 20.0), 1_000_000.0));
        assert!(!s.open(pt_mm(15.0, 21.0), pt_mm(25.0, 21.0), 1_000_000.0));
    }

    #[test]
    fn many_holes_in_a_row() {
        let row = |x: f64| {
            (-8..=8).map(move |i| Geom::Circle {
                center: pt_mm(x, 20.0 + 1.5 * f64::from(i)),
                radius: 600_000,
            })
        };
        // Through the gap beside the middle hole
        let s = board(row(20.0).collect());
        let found = way(&s, (18.0, 20.0), (22.0, 20.0), 1.0, 20.0);
        assert!(found.is_some_and(|mm| mm < 4.6), "{found:?}");
        // The ends of the long slot behind the holes are not among the corners that are looked at
        let long = slot((19.0, 2.0), (21.0, 38.0));
        let s = board(row(17.5).chain([long]).collect());
        let found = round(&s, (15.0, 20.0), (25.0, 20.0), 1.0, 50.0);
        assert_eq!(found, Round::Unknown);
    }

    #[test]
    fn round_the_end_of_a_slot() {
        let s = board(vec![slot((18.0, 10.0), (22.0, 30.0))]);
        // 5 mm to the corner, 4 mm along the end, 5 mm back
        let found = way(&s, (15.0, 14.0), (25.0, 14.0), 1.0, 20.0).unwrap();
        assert!((found - 14.0).abs() < 0.01, "{found}");
        assert_eq!(way(&s, (15.0, 14.0), (25.0, 14.0), 1.0, 13.9), None);
    }

    #[test]
    fn round_a_hole() {
        let circle = Geom::Circle {
            center: pt_mm(20.0, 20.0),
            radius: 3_000_000,
        };
        let s = board(vec![circle]);
        // Two tangents of 4 mm and the arc between them
        let found = way(&s, (15.0, 20.0), (25.0, 20.0), 0.1, 20.0).unwrap();
        let wanted = 8.0 + 3.0 * (std::f64::consts::PI - 2.0 * (3.0_f64 / 5.0).acos());
        assert!((found - wanted).abs() < 0.01 * wanted, "{found} {wanted}");
    }

    #[test]
    fn no_way_past_a_slot_through_the_board() {
        // The slot runs out of the board at both ends
        let s = board(vec![slot((18.0, -5.0), (22.0, 45.0))]);
        assert_eq!(way(&s, (15.0, 20.0), (25.0, 20.0), 1.0, 90.0), None);
    }
}
