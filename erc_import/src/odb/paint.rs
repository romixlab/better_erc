//! Copper painted and taken away in the order of a file: a negative layer, a feature that clears, a symbol with a gap

use super::geometry::{self, Arc, JoinError, Work, twice_area};
use super::symbols::Piece;
use erc_model::layout::{Geom, Pt};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay::{Overlay, ShapeType};
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::i_float::int::point::IntPoint;
use std::fmt;

/// How far from the origin a corner may be, nm: what the sums of the overlay fit in
const REACH_MAX: i64 = (1 << 30) - 1;
/// The most pairs of edges of one painting whose boxes meet
const MEETINGS_MAX: usize = 20_000_000;

/// Pieces that are drawn together, or taken away together
pub(super) struct Stroke {
    pub pieces: Vec<Piece>,
    pub is_taken: bool,
}

/// Why something could not be painted
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaintError {
    /// A corner farther out than [`REACH_MAX`]
    Far,
    /// More edges that meet than [`MEETINGS_MAX`]
    TooMany,
    Join(JoinError),
}

impl fmt::Display for PaintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PaintError::Far => write!(f, "a corner is more than a metre from the origin"),
            PaintError::TooMany => write!(f, "its outlines cross too often"),
            PaintError::Join(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for PaintError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PaintError::Join(e) => Some(e),
            PaintError::Far | PaintError::TooMany => None,
        }
    }
}

impl From<JoinError> for PaintError {
    fn from(e: JoinError) -> PaintError {
        PaintError::Join(e)
    }
}

type Contour = Vec<IntPoint<i32>>;

/// What is left after all strokes in their order: islands, each with its holes joined to its edge
pub(super) fn painted(strokes: &[Stroke], work: &mut Work) -> Result<Vec<Vec<Pt>>, PaintError> {
    painted_within(strokes, work, MEETINGS_MAX)
}

fn painted_within(
    strokes: &[Stroke],
    work: &mut Work,
    meetings_max: usize,
) -> Result<Vec<Vec<Pt>>, PaintError> {
    let mut now: Vec<Vec<Contour>> = Vec::new();
    for group in strokes.chunk_by(|a, b| a.is_taken == b.is_taken) {
        let is_taken = group.iter().any(|s| s.is_taken);
        let mut own: Vec<Contour> = Vec::new();
        for piece in group.iter().flat_map(|s| &s.pieces) {
            if let Some(corners) = outline(piece) {
                own.push(contour(&corners)?);
            }
        }
        if own.is_empty() || (is_taken && now.is_empty()) {
            continue;
        }
        let before = || now.iter().flatten();
        bounded(before().chain(&own), work, meetings_max)?;
        let edges = before().chain(&own).map(Vec::len).sum();
        let mut overlay = Overlay::<i32>::new(edges);
        before().for_each(|c| overlay.add_contour(c, ShapeType::Subject));
        own.iter()
            .for_each(|c| overlay.add_contour(c, ShapeType::Clip));
        let rule = match is_taken {
            true => OverlayRule::Difference,
            false => OverlayRule::Union,
        };
        now = overlay.overlay(rule, FillRule::NonZero);
    }
    let point = |p: &IntPoint<i32>| Pt::new(i64::from(p.x), i64::from(p.y));
    let ring = |c: &Contour| c.iter().map(point).collect::<Vec<Pt>>();
    let mut out = Vec::new();
    for shape in &now {
        let rings: Vec<Vec<Pt>> = shape.iter().map(ring).collect();
        let Some((island, holes)) = rings.split_first() else {
            continue;
        };
        let holes: Vec<&[Pt]> = holes.iter().map(Vec::as_slice).collect();
        out.push(geometry::joined(island, &holes, work)?);
    }
    Ok(out)
}

/// The corners of a piece, clockwise to the eye; `None` for one without an area
fn outline(piece: &Piece) -> Option<Vec<Pt>> {
    let circle = |center: Pt, radius: i64| {
        let start = Pt::new(center.x + radius, center.y);
        let around = Arc {
            start,
            end: start,
            center,
            is_clockwise: true,
        };
        around.chords()
    };
    let half = piece.width / 2;
    let mut out = match &piece.geom {
        Geom::Poly(corners) => corners.clone(),
        Geom::Circle { center, radius } if radius + half > 0 => circle(*center, radius + half),
        Geom::Line(a, b) if half > 0 && a == b => circle(*a, half),
        Geom::Line(a, b) if half > 0 => {
            let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
            let share = half as f64 / dx.hypot(dy);
            let aside = Pt::new((-dy * share).round() as i64, (dx * share).round() as i64);
            let end = |center: Pt, aside: Pt| {
                let start = Pt::new(center.x + aside.x, center.y + aside.y);
                let arc = Arc {
                    start,
                    end: Pt::new(center.x - aside.x, center.y - aside.y),
                    center,
                    is_clockwise: true,
                };
                std::iter::once(start).chain(arc.chords())
            };
            let back = Pt::new(-aside.x, -aside.y);
            end(*a, aside).chain(end(*b, back)).collect()
        }
        _ => return None,
    };
    if twice_area(&out) < 0 {
        out.reverse();
    }
    (out.len() > 2).then_some(out)
}

fn contour(corners: &[Pt]) -> Result<Contour, PaintError> {
    let narrow = |v: i64| {
        let is_near = v.abs() <= REACH_MAX;
        i32::try_from(v).ok().filter(|_| is_near)
    };
    let points = corners
        .iter()
        .map(|p| Some(IntPoint::new(narrow(p.x)?, narrow(p.y)?)));
    points.collect::<Option<Contour>>().ok_or(PaintError::Far)
}

/// Refuses outlines that cross so often that an overlay of them takes too long or too much memory: counts the edges
/// whose boxes meet, from the top to the bottom
fn bounded<'c>(
    contours: impl Iterator<Item = &'c Contour>,
    work: &mut Work,
    meetings_max: usize,
) -> Result<(), PaintError> {
    struct Span {
        top: i32,
        bottom: i32,
        left: i32,
        right: i32,
    }
    let mut edges = Vec::new();
    for corners in contours {
        let next = corners.iter().cycle().skip(1);
        edges.extend(corners.iter().zip(next).map(|(a, b)| Span {
            top: a.y.min(b.y),
            bottom: a.y.max(b.y),
            left: a.x.min(b.x),
            right: a.x.max(b.x),
        }));
    }
    edges.sort_unstable_by_key(|e| e.top);
    let mut open: Vec<&Span> = Vec::new();
    let mut meetings = 0;
    for edge in &edges {
        work.take(open.len() + 1)?;
        open.retain(|e| e.bottom >= edge.top);
        let meets = |e: &&&Span| e.left <= edge.right && edge.left <= e.right;
        meetings += open.iter().filter(meets).count();
        if meetings > meetings_max {
            return Err(PaintError::TooMany);
        }
        open.push(edge);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MM: i64 = 1_000_000;

    fn square(x: i64, y: i64, side: i64) -> Piece {
        let corners = [(0, 0), (side, 0), (side, side), (0, side)];
        Piece {
            geom: Geom::Poly(
                corners
                    .map(|(a, b)| Pt::new((x + a) * MM, (y + b) * MM))
                    .into(),
            ),
            width: 0,
        }
    }

    fn drawn(piece: Piece) -> Stroke {
        Stroke {
            pieces: vec![piece],
            is_taken: false,
        }
    }

    fn taken(piece: Piece) -> Stroke {
        Stroke {
            is_taken: true,
            ..drawn(piece)
        }
    }

    /// The islands and their area in mm²
    fn result(strokes: &[Stroke]) -> (usize, f64) {
        let islands = painted(strokes, &mut Work::new()).unwrap();
        let area: f64 = islands.iter().map(|i| twice_area(i) as f64 / 2e12).sum();
        (islands.len(), area)
    }

    fn assert_result(strokes: &[Stroke], islands: usize, area: f64) {
        let (count, got) = result(strokes);
        assert_eq!(count, islands);
        assert!((got - area).abs() < 0.01, "{got} and not {area}");
    }

    #[test]
    fn the_order_decides() {
        let plane = || drawn(square(0, 0, 10));
        assert_result(&[plane(), taken(square(2, 2, 4))], 1, 84.0);
        assert_result(
            &[plane(), taken(square(2, 2, 4)), drawn(square(3, 3, 1))],
            2,
            85.0,
        );
        assert_result(&[taken(square(2, 2, 4)), plane()], 1, 100.0);
        // Two that overlap count once
        assert_result(
            &[plane(), taken(square(2, 2, 4)), taken(square(4, 4, 4))],
            1,
            72.0,
        );
        assert_result(&[plane(), taken(square(-1, -1, 12))], 0, 0.0);
    }

    #[test]
    fn a_plane_cut_in_two() {
        let cut = Piece {
            geom: Geom::Line(Pt::new(5 * MM, -5 * MM), Pt::new(5 * MM, 15 * MM)),
            width: 2 * MM,
        };
        assert_result(&[drawn(square(0, 0, 10)), taken(cut)], 2, 80.0);
    }

    #[test]
    fn round_pieces() {
        let circle = Piece {
            geom: Geom::Circle {
                center: Pt::new(0, 0),
                radius: MM,
            },
            width: 0,
        };
        assert_result(&[drawn(circle)], 1, std::f64::consts::PI);
        // Round ends, at a slant
        let line = Piece {
            geom: Geom::Line(Pt::new(0, 0), Pt::new(3 * MM, 4 * MM)),
            width: 2 * MM,
        };
        assert_result(&[drawn(line)], 1, 10.0 + std::f64::consts::PI);
    }

    /// An area whose hole is joined by a slit keeps the hole
    #[test]
    fn a_hole_behind_a_slit() {
        let once = painted(
            &[drawn(square(0, 0, 10)), taken(square(2, 2, 4))],
            &mut Work::new(),
        );
        let joined = Piece {
            geom: Geom::Poly(once.unwrap().remove(0)),
            width: 0,
        };
        assert_result(&[drawn(joined), drawn(square(20, 0, 1))], 2, 85.0);
    }

    #[test]
    fn what_is_refused() {
        let far = painted(&[drawn(square(2_000, 0, 1))], &mut Work::new());
        assert_eq!(far, Err(PaintError::Far));
        // A comb over a comb crosses at every tooth
        let comb = |is_level: bool| {
            let line = |i: i64| {
                let ends = [Pt::new(i * 10_000, 0), Pt::new(i * 10_000, 24 * MM)];
                let [a, b] = ends.map(|p| if is_level { Pt::new(p.y, p.x) } else { p });
                Piece {
                    geom: Geom::Line(a, b),
                    width: 1_000,
                }
            };
            Stroke {
                pieces: (0..50).map(line).collect(),
                is_taken: is_level,
            }
        };
        // Each of 50 teeth has two long edges, so 100 cross 100
        let combs = [comb(false), comb(true)];
        let within = |meetings_max| painted_within(&combs, &mut Work::new(), meetings_max);
        assert_eq!(within(10_000), Err(PaintError::TooMany));
        assert!(within(20_000).is_ok());
    }
}
