//! Areas with a drawn outline: the board with its cutouts, the courtyard of a footprint, a body. The outline comes as
//! lines and arcs in any order; an area whose lines do not close is not guessed.

use super::{distance, holds};
use crate::outline::shape_points;
use draw_check::{Rect, Segment};
use erc_model::layout::{Footprint, LayerKind, LayerRole, Layout, Pt, Shape, Side, pt_mm};

/// How far apart two ends of an outline may be and still meet, nm: what KiCad lets pass
const JOIN_NM: f64 = 10_000.0;

/// The distance between the places looked at along an outline, nm
const STEP_NM: f64 = 200_000.0;

/// How far a drawing may reach past the outline around it, nm: half the width of a line, about
const PAST_NM: f64 = 50_000.0;

/// The most lines of a drawing that are searched for an outline
const LINES_MAX: usize = 200;

/// An area by its outlines. What lies inside an even number of them is a hole.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// The corners of each outline, the last one joined to the first
    loops: Vec<Vec<Pt>>,
    edges: Vec<Segment>,
    bbox: Rect,
}

/// A place in an area and how far it is from the edge, nm
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deep {
    pub at: Pt,
    pub depth: f64,
}

impl Region {
    /// The area within drawn shapes; `None` when there is none, when a line of them leads nowhere, or when two
    /// outlines cross, so that what is inside is not clear
    pub fn of<'s>(shapes: impl IntoIterator<Item = &'s Shape>) -> Option<Region> {
        let (mut closed, open) = drawn(shapes);
        closed.extend(stitched(open)?);
        Region::new(closed)
    }

    /// The area within the one outline of a drawing that everything else of it lies in, such as the circle of a round
    /// part around its plus sign. `None` when no outline is around all of it.
    pub fn around_all<'s>(shapes: impl IntoIterator<Item = &'s Shape>) -> Option<Region> {
        let (closed, open) = drawn(shapes);
        if open.len() > LINES_MAX {
            return None;
        }
        let places: Vec<Pt> = closed.iter().chain(&open).flatten().copied().collect();
        let joined = stitched(without_loose(open)).unwrap_or_default();
        closed
            .into_iter()
            .chain(joined)
            .filter_map(Region::of_corners)
            .find(|area| {
                let has = |p: &Pt| area.holds(*p) || area.off_edge(*p) <= PAST_NM;
                places.iter().all(has)
            })
    }

    /// The area within one outline given by its corners
    pub fn of_corners(corners: Vec<Pt>) -> Option<Region> {
        Region::new(vec![corners])
    }

    fn new(loops: Vec<Vec<Pt>>) -> Option<Region> {
        let mut edges = Vec::new();
        let mut starts = Vec::new();
        for corners in &loops {
            starts.push(edges.len());
            let next = corners.iter().cycle().skip(1);
            edges.extend(
                corners
                    .iter()
                    .zip(next)
                    .map(|(a, b)| Segment::new(*a, *b))
                    .filter(|e| !e.is_empty()),
            );
        }
        let crossed = starts.iter().skip(1).any(|start| {
            let (before, own) = edges.split_at(*start);
            own.iter().any(|e| {
                let around = e.bbox();
                before
                    .iter()
                    .any(|o| o.bbox().touches(around) && o.crosses(*e))
            })
        });
        let bbox = Rect::around(edges.iter().flat_map(|e| [e.a, e.b]))?;
        (!crossed).then_some(Region { loops, edges, bbox })
    }

    /// The box around it
    pub fn bbox(&self) -> Rect {
        self.bbox
    }

    /// Whether a place is inside, not in a hole
    pub fn holds(&self, at: Pt) -> bool {
        self.bbox.contains(at) && self.loops.iter().filter(|l| holds(l, at)).count() % 2 == 1
    }

    /// How far a place is from the nearest outline, nm, inside or outside
    pub fn off_edge(&self, at: Pt) -> f64 {
        let off = self.edges.iter().map(|e| e.distance_to(at));
        off.fold(f64::INFINITY, f64::min)
    }

    /// Places along the outlines, at most [`STEP_NM`] apart
    fn along(&self) -> impl Iterator<Item = Pt> + '_ {
        self.edges.iter().flat_map(|e| {
            let pieces = (distance(e.a, e.b) / STEP_NM).ceil().max(1.0);
            let part = move |from: i64, to: i64, i: u32| {
                from + ((to - from) as f64 * f64::from(i) / pieces).round() as i64
            };
            (0..pieces as u32).map(move |i| Pt::new(part(e.a.x, e.b.x, i), part(e.a.y, e.b.y, i)))
        })
    }

    /// The place deepest in the area both share: how far one reaches into the other, nm. `None` for two that only
    /// touch or are apart.
    pub fn shared(&self, other: &Region) -> Option<Deep> {
        let both = self.bbox.intersection(other.bbox)?;
        let into = |from: &Region, of: &Region| {
            from.along()
                .filter(|p| of.holds(*p))
                .map(|at| Deep {
                    at,
                    depth: of.off_edge(at),
                })
                .collect::<Vec<Deep>>()
        };
        let middle = Some(both.center())
            .filter(|p| self.holds(*p) && other.holds(*p))
            .map(|at| Deep {
                at,
                depth: self.off_edge(at).min(other.off_edge(at)),
            });
        into(self, other)
            .into_iter()
            .chain(into(other, self))
            .chain(middle)
            .filter(|d| d.depth > 0.0)
            .max_by(|a, b| a.depth.total_cmp(&b.depth))
    }

    /// The places of this area that lie outside another one, each with its distance from the edge of that one: of a
    /// body on a board, where it hangs over the edge or a cutout
    pub fn outside(&self, other: &Region) -> Vec<Deep> {
        let past = |at: Pt| {
            (!other.holds(at)).then(|| Deep {
                at,
                depth: other.off_edge(at),
            })
        };
        // No edge of the other one comes near: what holds for one place holds for all
        if !other.edges.iter().any(|e| e.bbox().touches(self.bbox)) {
            return past(self.bbox.center()).into_iter().collect();
        }
        let holes = other
            .loops
            .iter()
            .filter_map(|l| Some(Rect::around(l.iter().copied())?.center()))
            .filter(|p| self.holds(*p));
        let middle = Some(self.bbox.center()).filter(|p| self.holds(*p));
        self.along()
            .chain(holes)
            .chain(middle)
            .filter_map(past)
            .collect()
    }

    /// How far two areas are apart, nm; 0 where they share area or touch
    pub fn apart(&self, other: &Region) -> f64 {
        other
            .loops
            .iter()
            .map(|corners| self.gap(corners))
            .fold(f64::INFINITY, f64::min)
    }

    /// How far a piece of copper or another outline, given by its corners, is from this area at the least, nm; 0 where
    /// they meet
    pub fn gap(&self, corners: &[Pt]) -> f64 {
        if corners.iter().any(|p| self.holds(*p)) {
            return 0.0;
        }
        if let Some(first) = self.edges.first()
            && corners.len() > 2
            && holds(corners, first.a)
        {
            return 0.0;
        }
        let next = corners.iter().cycle().skip(1);
        corners
            .iter()
            .zip(next)
            .map(|(a, b)| Segment::new(*a, *b))
            .flat_map(|s| self.edges.iter().map(move |e| e.distance(s)))
            .fold(f64::INFINITY, f64::min)
    }
}

/// The corners of the closed shapes, and the lines of the others
fn drawn<'s>(shapes: impl IntoIterator<Item = &'s Shape>) -> (Vec<Vec<Pt>>, Vec<Vec<Pt>>) {
    let (mut closed, mut open) = (Vec::new(), Vec::new());
    for shape in shapes {
        let (points, is_closed) = shape_points(&shape.geom);
        let points: Vec<Pt> = points.into_iter().map(|[x, y]| pt_mm(x, y)).collect();
        if is_closed {
            closed.push(points);
        } else {
            open.push(points);
        }
    }
    (closed, open)
}

/// The lines without those that lead nowhere: one end meets no end of another line
fn without_loose(mut lines: Vec<Vec<Pt>>) -> Vec<Vec<Pt>> {
    loop {
        let meets = |i: usize, end: Option<&Pt>| {
            let Some(end) = end else { return false };
            lines.iter().enumerate().any(|(j, other)| {
                let mut ends = other.first().into_iter().chain(other.last());
                j != i && ends.any(|p| distance(*p, *end) <= JOIN_NM)
            })
        };
        let kept: Vec<Vec<Pt>> = lines
            .iter()
            .enumerate()
            .filter(|(i, line)| meets(*i, line.first()) && meets(*i, line.last()))
            .map(|(_, line)| line.clone())
            .collect();
        if kept.len() == lines.len() {
            return lines;
        }
        lines = kept;
    }
}

/// Outlines made of lines that meet at their ends; `None` when one of them leads nowhere
fn stitched(lines: Vec<Vec<Pt>>) -> Option<Vec<Vec<Pt>>> {
    let mut left: Vec<Vec<Pt>> = Vec::new();
    for line in lines {
        let is_again = |o: &Vec<Pt>| *o == line || o.iter().rev().eq(line.iter());
        if !left.iter().any(is_again) {
            left.push(line);
        }
    }
    let mut out = Vec::new();
    while let Some(mut chain) = left.pop() {
        loop {
            let (start, end) = (*chain.first()?, *chain.last()?);
            if chain.len() > 2 && distance(start, end) <= JOIN_NM {
                break;
            }
            let off = |line: &Vec<Pt>| {
                let to = |p: Option<&Pt>| p.map_or(f64::INFINITY, |p| distance(*p, end));
                to(line.first()).min(to(line.last()))
            };
            let (next, gap) = left
                .iter()
                .map(off)
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            if gap > JOIN_NM {
                return None;
            }
            let mut line = left.swap_remove(next);
            if distance(*line.first()?, end) > distance(*line.last()?, end) {
                line.reverse();
            }
            chain.extend(line.into_iter().skip(1));
        }
        out.push(chain);
    }
    Some(out)
}

/// The board with its cutouts; `None` when its outline is not drawn or not closed. The cutouts that `without` brings
/// itself are left out: its part is made for them.
pub fn board(layout: &Layout, without: Option<&Footprint>) -> Option<Region> {
    let own = |s: &Shape| without.is_some_and(|f| f.graphics.contains(s));
    Region::of(layout.outline().filter(|s| !own(s)))
}

/// Whether a footprint brings a piece of the board outline or a cutout
pub fn has_outline(f: &Footprint) -> bool {
    f.graphics
        .iter()
        .any(|s| s.layer.role == LayerRole::Outline)
}

/// Whether a footprint draws a courtyard on a side
pub fn has_courtyard(f: &Footprint, side: Side) -> bool {
    f.graphics
        .iter()
        .any(|s| s.layer.is(LayerKind::Courtyard, side))
}

/// The courtyard of a footprint on a side; `None` when it has none there or it is not closed
pub fn courtyard(f: &Footprint, side: Side) -> Option<Region> {
    Region::of(
        f.graphics
            .iter()
            .filter(|s| s.layer.is(LayerKind::Courtyard, side)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::layout::Geom;

    fn shape(geom: Geom) -> Shape {
        Shape {
            layer: erc_model::layer::kicad::named(LayerRole::Outline),
            geom,
            width: 0,
            filled: false,
        }
    }

    fn line(from: (f64, f64), to: (f64, f64)) -> Shape {
        shape(Geom::Line(pt_mm(from.0, from.1), pt_mm(to.0, to.1)))
    }

    fn square(x: f64, y: f64, side: f64) -> Region {
        let corners = [(x, y), (x + side, y), (x + side, y + side), (x, y + side)];
        Region::of_corners(corners.map(|(x, y)| pt_mm(x, y)).to_vec()).unwrap()
    }

    fn mm(deep: Option<Deep>) -> f64 {
        (deep.unwrap().depth / 1e4).round() / 100.0
    }

    /// A 20 by 10 mm board from lines in no order, one of them drawn twice, with a round cutout of 2 mm
    fn outline() -> Vec<Shape> {
        vec![
            line((0.0, 0.0), (20.0, 0.0)),
            line((0.0, 10.0), (20.0, 10.0)),
            line((20.0, 10.0), (20.0, 0.0)),
            line((20.0, 0.0), (0.0, 0.0)),
            line((0.0, 0.0), (0.0, 10.004)),
            shape(Geom::Circle {
                center: pt_mm(5.0, 5.0),
                radius: 1_000_000,
            }),
        ]
    }

    #[test]
    fn outlines_from_lines() {
        let board = Region::of(&outline()).unwrap();
        assert!(board.holds(pt_mm(10.0, 5.0)));
        assert!(!board.holds(pt_mm(5.0, 5.0)), "in the cutout");
        assert!(!board.holds(pt_mm(21.0, 5.0)));
        assert!((board.off_edge(pt_mm(10.0, 2.0)) - 2e6).abs() < 1.0);
    }

    #[test]
    fn what_does_not_close_is_no_area() {
        let mut shapes = outline();
        shapes.remove(1);
        assert!(Region::of(&shapes).is_none(), "one side is missing");
        assert!(Region::of(&[]).is_none());
        let crossing = [
            shape(Geom::Rect(pt_mm(0.0, 0.0), pt_mm(4.0, 4.0))),
            shape(Geom::Rect(pt_mm(2.0, 2.0), pt_mm(6.0, 6.0))),
        ];
        assert!(Region::of(&crossing).is_none());
    }

    #[test]
    fn the_outline_around_a_drawing() {
        let round = shape(Geom::Circle {
            center: pt_mm(0.0, 0.0),
            radius: 5_000_000,
        });
        let plus = [
            line((-4.0, 0.0), (-3.0, 0.0)),
            line((-3.5, -0.5), (-3.5, 0.5)),
        ];
        let body = Region::around_all([&round, &plus[0], &plus[1]]).unwrap();
        assert!(!body.holds(pt_mm(4.0, 4.0)), "the corner of its box");
        assert!(body.holds(pt_mm(-3.5, 0.2)), "the plus sign is no hole");
        // A square of four lines with a bar in it, and the same with a lead that reaches out of it
        let corners = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
        let mut square: Vec<Shape> = (0..4)
            .map(|i| line(corners[i], corners[(i + 1) % 4]))
            .collect();
        square.push(line((1.0, 0.0), (1.0, 4.0)));
        assert!(Region::around_all(&square).unwrap().holds(pt_mm(2.0, 2.0)));
        square.push(line((4.0, 2.0), (6.0, 2.0)));
        assert!(Region::around_all(&square).is_none());
    }

    #[test]
    fn how_far_two_areas_share() {
        assert!(
            square(0.0, 0.0, 2.0)
                .shared(&square(3.0, 0.0, 2.0))
                .is_none()
        );
        assert!(
            square(0.0, 0.0, 2.0)
                .shared(&square(2.0, 0.0, 2.0))
                .is_none()
        );
        assert_eq!(
            mm(square(0.0, 0.0, 2.0).shared(&square(1.7, 0.0, 2.0))),
            0.3
        );
        assert_eq!(
            mm(square(0.0, 0.0, 2.0).shared(&square(0.0, 0.0, 2.0))),
            1.0
        );
        assert_eq!(
            mm(square(0.0, 0.0, 9.0).shared(&square(4.0, 4.0, 1.0))),
            4.0
        );
    }

    #[test]
    fn what_hangs_over() {
        let board = Region::of(&outline()).unwrap();
        let deepest = |r: &Region| {
            let all = r.outside(&board).into_iter();
            all.map(|d| d.depth).fold(0.0, f64::max).round()
        };
        assert!(square(10.0, 4.0, 2.0).outside(&board).is_empty());
        assert_eq!(deepest(&square(19.0, 4.0, 2.0)), 1e6);
        assert!(
            deepest(&square(30.0, 4.0, 2.0)) > 9e6,
            "wholly off the board"
        );
        let over = square(3.0, 3.0, 4.0).outside(&board);
        assert!(!over.is_empty(), "the cutout is under the middle of it");
        assert!(
            over.iter()
                .all(|d| distance(d.at, pt_mm(5.0, 5.0)) < 1_000.0)
        );
    }

    #[test]
    fn gaps() {
        let body = square(0.0, 0.0, 2.0);
        let pad = |x: f64| [(x, 0.5), (x + 1.0, 0.5), (x + 1.0, 1.5), (x, 1.5)];
        let gap = |x: f64| body.gap(&pad(x).map(|(x, y)| pt_mm(x, y)));
        assert!((gap(2.7) - 7e5).abs() < 1.0);
        assert_eq!(gap(1.5), 0.0);
        assert!((body.apart(&square(2.3, 0.0, 1.0)) - 3e5).abs() < 1.0);
        assert_eq!(body.apart(&square(0.5, 0.5, 1.0)), 0.0);
        let around = [(-1.0, -1.0), (3.0, -1.0), (3.0, 3.0), (-1.0, 3.0)];
        assert_eq!(body.gap(&around.map(|(x, y)| pt_mm(x, y))), 0.0);
    }
}
