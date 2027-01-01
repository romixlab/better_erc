//! Outlines as ODB++ draws them: rings of straight edges and arcs, islands with holes. All in nm with y down, so an
//! angle that grows turns clockwise to the eye.

use erc_model::layout::Pt;
use std::f64::consts::TAU;
use std::fmt;

/// How far a chord may lie inside its arc, nm
const CHORD_OFF_MAX: f64 = 1_000.0;
/// The fewest and the most chords of an arc. A multiple of four, so that the middle and the quarters are corners.
const CHORDS_MIN: usize = 4;
const CHORDS_MAX: usize = 720;

/// The most steps taken to join the holes of all surfaces to their edges
const JOIN_STEPS_MAX: u64 = 400_000_000;

/// An arc from `start` to `end` around `center`, clockwise to the eye or not. One that ends where it starts is a full
/// circle.
#[derive(Clone, Copy, Debug)]
pub(super) struct Arc {
    pub start: Pt,
    pub end: Pt,
    pub center: Pt,
    pub is_clockwise: bool,
}

impl Arc {
    /// Its corners as a chain of chords, the start left out, the end included; a multiple of four of them
    pub fn chords(self) -> Vec<Pt> {
        let from = |p: Pt| ((p.x - self.center.x) as f64, (p.y - self.center.y) as f64);
        let ((ax, ay), (bx, by)) = (from(self.start), from(self.end));
        let (radius, radius_end) = (ax.hypot(ay), bx.hypot(by));
        let first = ay.atan2(ax);
        let turned = match self.is_clockwise {
            true => (by.atan2(bx) - first).rem_euclid(TAU),
            false => (first - by.atan2(bx)).rem_euclid(TAU),
        };
        let sweep = if self.start == self.end { TAU } else { turned };
        let step = match radius > CHORD_OFF_MAX {
            true => 2.0 * (1.0 - CHORD_OFF_MAX / radius).acos(),
            false => TAU,
        };
        let count = ((sweep / step).ceil() as usize)
            .next_multiple_of(4)
            .clamp(CHORDS_MIN, CHORDS_MAX);
        let sign = if self.is_clockwise { 1.0 } else { -1.0 };
        let mut out: Vec<Pt> = (1..count)
            .map(|i| {
                let share = i as f64 / count as f64;
                let angle = first + sign * sweep * share;
                // The two ends of a rounded file are not equally far from the centre
                let r = radius + (radius_end - radius) * share;
                Pt::new(
                    self.center.x + (r * angle.cos()).round() as i64,
                    self.center.y + (r * angle.sin()).round() as i64,
                )
            })
            .collect();
        out.push(self.end);
        out
    }
}

/// A closed line, its last corner joined to its first one
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Ring {
    pub corners: Vec<Pt>,
    /// The arcs among its edges, by the places of their first and last corner. The last one of a ring may end at the
    /// number of corners, which is the first corner again.
    pub arcs: Vec<[usize; 2]>,
    pub is_hole: bool,
}

/// Twice the area, positive where the corners go clockwise to the eye
pub(super) fn twice_area(corners: &[Pt]) -> i128 {
    let next = corners.iter().cycle().skip(1);
    let crossed = |(a, b): (&Pt, &Pt)| {
        i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y)
    };
    corners.iter().zip(next).map(crossed).sum()
}

/// Whether a point lies in a ring. On its edge it is either.
pub(super) fn is_inside(p: Pt, corners: &[Pt]) -> bool {
    let to_the_right = crossings(corners, p.y)
        .into_iter()
        .filter(|x| (p.x as f64) < *x);
    to_the_right.count() % 2 == 1
}

/// Which of some points lie inside a ring, as [`is_inside`] says of each, going once from the top to the bottom
pub(super) fn all_inside(
    points: &[Pt],
    corners: &[Pt],
    work: &mut Work,
) -> Result<Vec<bool>, JoinError> {
    let next = corners.iter().cycle().skip(1);
    let mut edges: Vec<(Pt, Pt)> = corners
        .iter()
        .zip(next)
        .filter(|(a, b)| a.y != b.y)
        .map(|(a, b)| if a.y < b.y { (*a, *b) } else { (*b, *a) })
        .collect();
    edges.sort_unstable_by_key(|(top, _)| top.y);
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_unstable_by_key(|i| points[*i].y);
    let mut out = vec![false; points.len()];
    let mut later = edges.iter().peekable();
    let mut open: Vec<&(Pt, Pt)> = Vec::new();
    for i in order {
        let p = points[i];
        while let Some(edge) = later.next_if(|(top, _)| top.y <= p.y) {
            open.push(edge);
        }
        work.take(open.len() + 1)?;
        open.retain(|(_, bottom)| bottom.y > p.y);
        let to_the_right = open
            .iter()
            .filter(|(a, b)| (p.x as f64) < edge_x(*a, *b, p.y));
        out[i] = to_the_right.count() % 2 == 1;
    }
    Ok(out)
}

/// Where the edges of a ring cross the height `y`, two for each stretch inside it
pub(super) fn crossings(corners: &[Pt], y: i64) -> Vec<f64> {
    let next = corners.iter().cycle().skip(1);
    let edges = corners.iter().zip(next);
    edges
        .filter(|(a, b)| (a.y > y) != (b.y > y))
        .map(|(a, b)| edge_x(*a, *b, y))
        .collect()
}

/// Where an edge that is not level crosses the height `y`
fn edge_x(a: Pt, b: Pt, y: i64) -> f64 {
    let share = (y - a.y) as f64 / (b.y - a.y) as f64;
    a.x as f64 + (b.x - a.x) as f64 * share
}

/// Why the holes of a surface could not be joined to its edge
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JoinError {
    /// A hole with no edge beside it: it is not in the surface
    Outside,
    /// More than [`JOIN_STEPS_MAX`]
    TooMany,
}

impl fmt::Display for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JoinError::Outside => write!(f, "a hole lies outside of its surface"),
            JoinError::TooMany => write!(f, "the surfaces have too many holes and corners"),
        }
    }
}

impl std::error::Error for JoinError {}

/// What is left of the work that joining holes may take, over all surfaces of a job
#[derive(Debug)]
pub(super) struct Work(u64);

impl Work {
    pub fn new() -> Work {
        Work(JOIN_STEPS_MAX)
    }

    pub fn take(&mut self, steps: usize) -> Result<(), JoinError> {
        self.0 = self
            .0
            .checked_sub(steps as u64)
            .ok_or(JoinError::TooMany)?;
        Ok(())
    }
}

/// An edge that is not level, from the ring and corner it starts at
struct Edge {
    top: i64,
    bottom: i64,
    ends: [Pt; 2],
    ring: usize,
    corner: usize,
}

/// A slit from an edge of a ring to the first corner of a hole
#[derive(Clone, Copy)]
struct Slit {
    corner: usize,
    at: Pt,
    hole: usize,
}

/// One closed line around an island with its holes, as a fill of the model is: each hole is joined by a slit without
/// width that runs level from its leftmost corner to the nearest edge on its left. The island goes clockwise and the
/// holes the other way.
pub(super) fn joined(island: &[Pt], holes: &[&[Pt]], work: &mut Work) -> Result<Vec<Pt>, JoinError> {
    let mut island = island.to_vec();
    if twice_area(&island) < 0 {
        island.reverse();
    }
    if holes.is_empty() {
        return Ok(island);
    }
    let mut rings: Vec<Vec<Pt>> = holes
        .iter()
        .filter(|h| h.len() > 2)
        .map(|hole| {
            let mut hole = hole.to_vec();
            if twice_area(&hole) > 0 {
                hole.reverse();
            }
            let places = hole.iter().enumerate();
            let first = places.min_by_key(|(_, p)| (p.x, p.y)).map_or(0, |(i, _)| i);
            hole.rotate_left(first);
            hole
        })
        .collect();
    // From left to right: a slit only ever meets the island or a hole before its own
    rings.sort_by_key(|hole| (hole[0].x, hole[0].y));
    rings.insert(0, island);
    let slits = slits(&rings, work)?;
    let corners = rings.iter().map(Vec::len).sum::<usize>() + 2 * rings.len();
    let mut out = Vec::with_capacity(corners);
    // The rings being walked around, with the next corner and the next slit of each
    let mut open: Vec<(usize, usize, usize)> = vec![(0, 0, 0)];
    while let Some((ring, corner, slit)) = open.pop() {
        let (corners, own) = (&rings[ring], &slits[ring]);
        if let Some(s) = own.get(slit).filter(|s| s.corner < corner) {
            out.push(s.at);
            open.push((ring, corner, slit + 1));
            open.push((s.hole, 0, 0));
        } else if corner < corners.len() {
            out.push(corners[corner]);
            open.push((ring, corner + 1, slit));
        } else if ring > 0 {
            out.push(corners[0]);
            // The end of the slit at the edge it comes from, which the line then goes on from
            if let Some((edge_ring, _, next)) = open.last() {
                out.push(slits[*edge_ring][*next - 1].at);
            }
        }
    }
    Ok(out)
}

/// The slits that start at the edges of each ring, in the order they are met around it
fn slits(rings: &[Vec<Pt>], work: &mut Work) -> Result<Vec<Vec<Slit>>, JoinError> {
    let mut edges = Vec::new();
    for (ring, corners) in rings.iter().enumerate() {
        let next = corners.iter().cycle().skip(1);
        for (corner, (a, b)) in corners.iter().zip(next).enumerate() {
            edges.push(Edge {
                top: a.y.min(b.y),
                bottom: a.y.max(b.y),
                ends: [*a, *b],
                ring,
                corner,
            });
        }
    }
    edges.sort_by_key(|e| (e.top, e.ring, e.corner));
    let mut heights: Vec<usize> = (1..rings.len()).collect();
    heights.sort_by_key(|ring| (rings[*ring][0].y, *ring));
    let mut out: Vec<Vec<Slit>> = rings.iter().map(|_| Vec::new()).collect();
    let mut later = edges.iter().peekable();
    let mut crossed: Vec<&Edge> = Vec::new();
    for hole in heights {
        let from = rings[hole][0];
        while let Some(edge) = later.next_if(|e| e.top <= from.y) {
            crossed.push(edge);
        }
        crossed.retain(|e| e.bottom >= from.y);
        work.take(crossed.len() + 1)?;
        let mut nearest: Option<(f64, &Edge)> = None;
        for edge in crossed.iter().filter(|e| e.ring < hole) {
            let [a, b] = edge.ends;
            let x = match a.y == b.y {
                true => a.x.max(b.x) as f64,
                false => edge_x(a, b, from.y),
            };
            if x <= from.x as f64 && nearest.is_none_or(|(best, _)| x > best) {
                nearest = Some((x, edge));
            }
        }
        let (x, edge) = nearest.ok_or(JoinError::Outside)?;
        out[edge.ring].push(Slit {
            corner: edge.corner,
            at: Pt::new(x.round() as i64, from.y),
            hole,
        });
    }
    for (ring, own) in out.iter_mut().enumerate() {
        own.sort_by_key(|s| {
            let start = rings[ring][s.corner];
            let along = (s.at.x - start.x).abs() + (s.at.y - start.y).abs();
            (s.corner, along, s.hole)
        });
    }
    Ok(out)
}

/// The distance of a point to the nearest edge of a ring, nm
pub(super) fn edge_distance(p: Pt, corners: &[Pt]) -> f64 {
    let next = corners.iter().cycle().skip(1);
    let to_edge = |(a, b): (&Pt, &Pt)| {
        let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
        let (px, py) = ((p.x - a.x) as f64, (p.y - a.y) as f64);
        let squared = dx * dx + dy * dy;
        let share = match squared > 0.0 {
            true => ((px * dx + py * dy) / squared).clamp(0.0, 1.0),
            false => 0.0,
        };
        (px - dx * share).hypot(py - dy * share)
    };
    corners
        .iter()
        .zip(next)
        .map(to_edge)
        .fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: i64, y: i64, side: i64) -> Vec<Pt> {
        [(0, 0), (side, 0), (side, side), (0, side)]
            .map(|(dx, dy)| Pt::new(x + dx, y + dy))
            .to_vec()
    }

    #[test]
    fn many_points_in_a_ring() {
        let corners = [(0, 0), (40, 0), (40, 30), (20, 10), (0, 30)];
        let ring = corners.map(|(x, y)| Pt::new(x, y));
        let grid = (-1..=31).rev().flat_map(|y| (-1..=41).map(move |x| Pt::new(x, y)));
        let points: Vec<Pt> = grid.collect();
        let wanted: Vec<bool> = points.iter().map(|p| is_inside(*p, &ring)).collect();
        assert!(wanted.contains(&true) && wanted.contains(&false));
        assert_eq!(all_inside(&points, &ring, &mut Work::new()), Ok(wanted));
    }

    fn area(corners: &[Pt]) -> i128 {
        twice_area(corners) / 2
    }

    // With y down a quarter from the right to the bottom is clockwise, and the other way round it takes three quarters
    #[test]
    fn an_arc_turns_the_way_it_says() {
        let arc = |is_clockwise| Arc {
            start: Pt::new(1_000_000, 0),
            end: Pt::new(0, 1_000_000),
            center: Pt::new(0, 0),
            is_clockwise,
        };
        let middle = |is_clockwise| {
            let chords = arc(is_clockwise).chords();
            assert_eq!(chords.len() % 4, 0);
            assert_eq!(chords.last(), Some(&Pt::new(0, 1_000_000)));
            chords[chords.len() / 2 - 1]
        };
        assert_eq!(middle(true), Pt::new(707_107, 707_107));
        assert_eq!(middle(false), Pt::new(-707_107, -707_107));
    }

    #[test]
    fn a_full_circle() {
        let arc = Arc {
            start: Pt::new(5_000_000, 0),
            end: Pt::new(5_000_000, 0),
            center: Pt::new(0, 0),
            is_clockwise: false,
        };
        let circle = area(&arc.chords()) as f64;
        let wanted = -std::f64::consts::PI * 25e12;
        assert!((circle - wanted).abs() < 0.001 * wanted.abs(), "{circle}");
        // One without a size stays small
        let point = Arc {
            start: Pt::new(0, 0),
            end: Pt::new(0, 0),
            center: Pt::new(0, 0),
            is_clockwise: true,
        };
        assert_eq!(point.chords().len(), CHORDS_MIN);
    }

    #[test]
    fn holes_are_joined_to_the_edge() {
        let island = square(0, 0, 100);
        let (a, b) = (square(10, 10, 20), square(50, 15, 20));
        let corners = joined(&island, &[&b, &a], &mut Work::new()).unwrap();
        assert_eq!(area(&corners), 10_000 - 2 * 400);
        // The slit of the second hole ends at the first one
        assert!(corners.contains(&Pt::new(30, 15)), "{corners:?}");
        assert!(!is_inside(Pt::new(20, 20), &corners));
        assert!(!is_inside(Pt::new(60, 25), &corners));
        assert!(is_inside(Pt::new(40, 25), &corners));
        // An island drawn the other way round is the same
        let turned: Vec<Pt> = island.iter().rev().copied().collect();
        let corners = joined(&turned, &[&a], &mut Work::new()).unwrap();
        assert_eq!(area(&corners), 9_600);
    }

    #[test]
    fn two_slits_from_one_edge() {
        let island = square(0, 0, 100);
        let (a, b) = (square(10, 60, 20), square(10, 10, 20));
        let corners = joined(&island, &[&a, &b], &mut Work::new()).unwrap();
        assert_eq!(area(&corners), 9_200);
        assert!(!is_inside(Pt::new(20, 70), &corners) && !is_inside(Pt::new(20, 20), &corners));
    }

    #[test]
    fn a_hole_that_is_not_in_the_surface() {
        let hole = square(-50, 0, 10);
        let joined = joined(&square(0, 0, 100), &[&hole], &mut Work::new());
        assert_eq!(joined, Err(JoinError::Outside));
    }

    #[test]
    fn distances_to_an_edge() {
        let ring = square(0, 0, 100);
        assert_eq!(edge_distance(Pt::new(50, 20), &ring), 20.0);
        assert_eq!(edge_distance(Pt::new(103, 104), &ring), 5.0);
    }
}
