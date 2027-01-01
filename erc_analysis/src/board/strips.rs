//! Copper of a pour that hangs at one end: where a piece of a pour is tied to the rest of its net, how far its copper
//! reaches from there, and its narrow strips. The copper is looked at on a grid of squares.

use super::copper::{Area, Groups};
use super::distance;
use super::graph::{BoardCopper, NetCopper, Node};
use draw_check::Rect;
use erc_model::layout::Pt;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

/// The side of a square, nm, and how many of them the longer side of a piece has at most: a larger one gets larger
/// squares
const SQUARE_NM: f64 = 200_000.0;
const SQUARES_MAX: f64 = 1_000.0;

/// How far from the middle of a via or a pad its copper may meet the pour, nm: thermal relief keeps the pour off a pad
const TIE_REACH_NM: f64 = 5_000_000.0;

/// A step to the next square and to the one across the corner, in tenths of a square
const STEP: u32 = 10;
const CORNER: u32 = 14;

/// A way counted in such steps is at most this many times as long as the straight one
const STEPS_OVER: f64 = 1.08;

/// Copper that reaches away from where it is tied
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// Its far end
    pub at: Pt,
    /// From there through the copper to the nearest tie, nm: no more than it is, and up to 8 % less
    pub length: f64,
}

impl BoardCopper<'_> {
    /// Where a piece of pours that lie on one layer is tied to copper of its net on other layers, by vias, plated
    /// holes, or tracks that lead to one
    pub fn ties(&self, net: &NetCopper, piece: &BTreeSet<usize>) -> Vec<Pt> {
        let Some(layer) = piece.first().map(|i| self.pours[*i].layer.role) else {
            return Vec::new();
        };
        let is_own = |node: usize| matches!(net.nodes[node], Node::Pour(i) if piece.contains(&i));
        // What hangs together without the piece
        let mut groups = Groups::new(net.nodes.len());
        for link in &net.links {
            let [a, b] = link.ends;
            if !is_own(a) && !is_own(b) {
                groups.join(a, b);
            }
        }
        let elsewhere: BTreeSet<usize> = (0..net.nodes.len())
            .filter(|n| matches!(net.nodes[*n], Node::Pour(i) if self.pours[i].layer.role != layer))
            .map(|n| groups.of(n))
            .collect();
        let mut out = Vec::new();
        for link in &net.links {
            let [a, b] = link.ends;
            let (own, far) = match (is_own(a), is_own(b)) {
                (true, false) => (a, b),
                (false, true) => (b, a),
                _ => continue,
            };
            if elsewhere.contains(&groups.of(far)) {
                out.push(link.place(own));
            }
        }
        out
    }
}

/// The copper of a piece on a grid of squares, with a row of empty ones around it
pub struct Squares {
    /// The middle of the first square
    first: Pt,
    side: f64,
    columns: usize,
    copper: Vec<bool>,
}

impl Squares {
    /// `None` without an area
    pub fn of(areas: &[&Area]) -> Option<Squares> {
        let bbox = areas.iter().map(|a| a.bbox()).reduce(Rect::union)?;
        let (width, height) = (bbox.width() as f64, bbox.height() as f64);
        let side = SQUARE_NM.max(width.max(height) / SQUARES_MAX);
        let count = |length: f64| (length / side).ceil() as usize + 2;
        let (columns, rows) = (count(width), count(height));
        let half = (side / 2.0).round() as i64;
        let mut out = Squares {
            first: Pt::new(bbox.min.x - half, bbox.min.y - half),
            side,
            columns,
            copper: Vec::new(),
        };
        out.copper = (0..columns * rows)
            .map(|i| {
                let at = out.middle(i);
                areas.iter().any(|a| a.holds(at))
            })
            .collect();
        Some(out)
    }

    fn middle(&self, square: usize) -> Pt {
        let off = |count: usize| (count as f64 * self.side).round() as i64;
        Pt::new(
            self.first.x + off(square % self.columns),
            self.first.y + off(square / self.columns),
        )
    }

    /// The squares around one, each with the step to it
    fn around(&self, square: usize) -> impl Iterator<Item = (usize, u32)> {
        let (columns, rows) = (
            self.columns as i64,
            (self.copper.len() / self.columns) as i64,
        );
        let (x, y) = (square as i64 % columns, square as i64 / columns);
        (-1..=1_i64)
            .flat_map(|dy| (-1..=1_i64).map(move |dx| (dx, dy)))
            .filter(|(dx, dy)| (*dx, *dy) != (0, 0))
            .filter_map(move |(dx, dy)| {
                let (x, y) = (x + dx, y + dy);
                let step = if dx == 0 || dy == 0 { STEP } else { CORNER };
                ((0..columns).contains(&x) && (0..rows).contains(&y))
                    .then_some(((y * columns + x) as usize, step))
            })
    }

    /// The squares of copper at a tie: the one it is in, or those nearest to it
    fn at_tie(&self, tie: Pt) -> Vec<usize> {
        let column = |v: i64, first: i64| ((v - first) as f64 / self.side).round() as i64;
        let (x, y) = (column(tie.x, self.first.x), column(tie.y, self.first.y));
        let (columns, rows) = (
            self.columns as i64,
            (self.copper.len() / self.columns) as i64,
        );
        let square = |x: i64, y: i64| {
            ((0..columns).contains(&x) && (0..rows).contains(&y))
                .then_some((y * columns + x) as usize)
                .filter(|i| self.copper[*i])
        };
        if let Some(own) = square(x, y) {
            return vec![own];
        }
        let reach = (TIE_REACH_NM / self.side).ceil() as i64;
        let near: Vec<(f64, usize)> = (-reach..=reach)
            .flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)))
            .filter_map(|(dx, dy)| square(x + dx, y + dy))
            .map(|i| (distance(self.middle(i), tie), i))
            .collect();
        let nearest = near.iter().map(|n| n.0).fold(f64::INFINITY, f64::min);
        // The spokes of a thermal relief are about as far off on every side
        let all = near
            .into_iter()
            .filter(|n| n.0 <= nearest + 2.0 * self.side);
        all.map(|n| n.1).collect()
    }

    /// The squares at all ties; `None` where the copper at one of them is not found
    fn at_ties(&self, ties: &[Pt]) -> Option<Vec<usize>> {
        let mut out = Vec::new();
        for tie in ties {
            let own = self.at_tie(*tie);
            if own.is_empty() {
                return None;
            }
            out.extend(own);
        }
        Some(out)
    }

    /// How many steps it is from the nearest of `starts` to each square, over the squares that are `free`
    fn steps(&self, starts: &[usize], free: &[bool]) -> Vec<Option<u32>> {
        let mut best: Vec<Option<u32>> = vec![None; self.copper.len()];
        let mut open = BinaryHeap::new();
        for start in starts {
            best[*start] = Some(0);
            open.push(Reverse((0, *start)));
        }
        while let Some(Reverse((steps, square))) = open.pop() {
            if best[square].is_some_and(|b| b < steps) {
                continue;
            }
            for (next, step) in self.around(square) {
                let so_far = steps + step;
                if free[next] && best[next].is_none_or(|b| so_far < b) {
                    best[next] = Some(so_far);
                    open.push(Reverse((so_far, next)));
                }
            }
        }
        best
    }

    /// The straight distance from each square to the nearest one of `to`, in steps, whatever lies between
    fn steps_to(&self, to: &[bool]) -> Vec<u32> {
        let mut out: Vec<u32> = to
            .iter()
            .map(|is| if *is { 0 } else { u32::MAX / 2 })
            .collect();
        // Once from the first square on and once from the last one back, each time from the squares already done
        let mut pass = |square: usize, is_done: &dyn Fn(usize) -> bool| {
            let least = self
                .around(square)
                .filter(|(other, _)| is_done(*other))
                .map(|(other, step)| out[other] + step)
                .min();
            out[square] = least.map_or(out[square], |l| l.min(out[square]));
        };
        for square in 0..to.len() {
            pass(square, &|other| other < square);
        }
        for square in (0..to.len()).rev() {
            pass(square, &|other| other > square);
        }
        out
    }

    fn reach(&self, square: usize, steps: u32) -> Reach {
        Reach {
            at: self.middle(square),
            length: f64::from(steps) / f64::from(STEP) * self.side / STEPS_OVER,
        }
    }

    /// The copper farthest from its ties. `None` where the copper at a tie is not found.
    pub fn farthest(&self, ties: &[Pt]) -> Option<Reach> {
        let steps = self.steps(&self.at_ties(ties)?, &self.copper);
        let reached = steps
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, (*s)?)));
        let (square, steps) = reached.max_by_key(|(_, steps)| *steps)?;
        Some(self.reach(square, steps))
    }

    /// The strips of copper no wider than `width_max` nm, each with its place farthest from any tie in it and from
    /// wider copper. Openings no longer than `width_max`, such as those around vias, do not make the copper between
    /// them a strip. `None` where the copper at a tie is not found.
    pub fn strips(&self, ties: &[Pt], width_max: f64) -> Option<Vec<Reach>> {
        let tied = self.at_ties(ties)?;
        let empty: Vec<bool> = self.solid(width_max).iter().map(|s| !s).collect();
        let to_empty = self.steps_to(&empty);
        // The edge of the copper runs half a square before the middle of the first empty one
        let half = (width_max / 2.0 / self.side + 0.5) * f64::from(STEP);
        let core: Vec<bool> = to_empty.iter().map(|s| f64::from(*s) > half).collect();
        let narrow: Vec<bool> = if core.contains(&true) {
            let to_core = self.steps_to(&core);
            let copper = self.copper.iter().zip(&to_core);
            copper
                .map(|(c, s)| *c && f64::from(*s) > half + f64::from(STEP))
                .collect()
        } else {
            self.copper.clone()
        };
        let mut starts: Vec<usize> = tied.into_iter().filter(|i| narrow[*i]).collect();
        let is_wide = |i: usize| self.copper[i] && !narrow[i];
        starts.extend(
            (0..narrow.len()).filter(|i| is_wide(*i) && self.around(*i).any(|(n, _)| narrow[n])),
        );
        let steps = self.steps(&starts, &narrow);
        let mut seen = vec![false; narrow.len()];
        let mut out = Vec::new();
        for first in 0..narrow.len() {
            if !narrow[first] || seen[first] {
                continue;
            }
            let strip = self.joined(first, &narrow, &mut seen);
            let reached = strip.iter().filter_map(|i| Some((*i, steps[*i]?)));
            if let Some((square, steps)) = reached.max_by_key(|(_, steps)| *steps) {
                out.push(self.reach(square, steps));
            }
        }
        Some(out)
    }

    /// The copper with its small openings closed
    fn solid(&self, opening_max: f64) -> Vec<bool> {
        let empty: Vec<bool> = self.copper.iter().map(|c| !c).collect();
        let mut out = self.copper.clone();
        let mut seen = vec![false; empty.len()];
        for first in 0..empty.len() {
            if !empty[first] || seen[first] {
                continue;
            }
            let opening = self.joined(first, &empty, &mut seen);
            let bbox = Rect::around(opening.iter().map(|i| self.middle(*i)));
            let longer = bbox.map_or(f64::INFINITY, |b| b.width().max(b.height()) as f64);
            // The first one is the ground around the piece, as large as the piece itself
            if first > 0 && longer + self.side <= opening_max {
                for square in opening {
                    out[square] = true;
                }
            }
        }
        out
    }

    /// The squares that hang together with one, of those in `all`
    fn joined(&self, first: usize, all: &[bool], seen: &mut [bool]) -> Vec<usize> {
        let mut out = vec![first];
        seen[first] = true;
        let mut done = 0;
        while let Some(square) = out.get(done).copied() {
            done += 1;
            for (next, _) in self.around(square) {
                if all[next] && !seen[next] {
                    seen[next] = true;
                    out.push(next);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::NM_PER_MM;
    use erc_model::pt_mm;

    fn area(corners: &[(f64, f64)]) -> Area {
        Area::new(corners.iter().map(|(x, y)| pt_mm(*x, *y)).collect()).unwrap()
    }

    /// 20 by 20 mm, with a strip 2 mm wide and 15 mm long at its right side
    fn with_finger() -> Area {
        area(&[
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 9.0),
            (35.0, 9.0),
            (35.0, 11.0),
            (20.0, 11.0),
            (20.0, 20.0),
            (0.0, 20.0),
        ])
    }

    fn longest(area: &Area, ties: &[(f64, f64)]) -> f64 {
        let squares = Squares::of(&[area]).unwrap();
        let ties: Vec<Pt> = ties.iter().map(|(x, y)| pt_mm(*x, *y)).collect();
        let strips = squares.strips(&ties, 3.0 * NM_PER_MM).unwrap();
        let lengths = strips.iter().map(|s| s.length / NM_PER_MM);
        lengths.fold(0.0, f64::max)
    }

    #[test]
    fn strips_by_their_ties() {
        let finger = with_finger();
        // To the wide copper, less the 8 % that steps may be over
        let hanging = longest(&finger, &[(5.0, 5.0)]);
        assert!((12.5..15.0).contains(&hanging), "{hanging}");
        // A tie at its end: no place is farther than half its length
        let tied = longest(&finger, &[(5.0, 5.0), (34.5, 10.0)]);
        assert!((5.5..8.5).contains(&tied), "{tied}");
        // The corners of wide copper are no strips
        let square = area(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]);
        let corner = longest(&square, &[(1.0, 1.0)]);
        assert!(corner < 1.5, "{corner}");
    }

    #[test]
    fn small_openings_make_no_strips() {
        // Openings of 1 mm every 2 mm, in rows joined to the left edge by slits: 1 mm of copper between them
        let mut corners = vec![(0.0, 20.0)];
        for row in (1..10).rev() {
            let y = f64::from(row) * 2.0;
            corners.push((0.0, y));
            for hole in 1..10 {
                let x = f64::from(hole) * 2.0;
                corners.push((x - 0.5, y));
            }
            for hole in (1..10).rev() {
                let x = f64::from(hole) * 2.0;
                corners.extend([
                    (x + 0.5, y),
                    (x + 0.5, y - 0.5),
                    (x - 0.5, y - 0.5),
                    (x - 0.5, y),
                ]);
            }
            corners.push((0.0, y));
        }
        corners.extend([(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)]);
        let holed = area(&corners);
        assert!(!holed.holds(pt_mm(10.0, 9.8)) && holed.holds(pt_mm(10.0, 11.0)));
        let found = longest(&holed, &[(0.3, 0.3)]);
        assert!(found < 1.5, "{found}");
    }

    #[test]
    fn farthest_from_one_tie() {
        let finger = with_finger();
        let squares = Squares::of(&[&finger]).unwrap();
        let far = squares.farthest(&[pt_mm(1.0, 10.0)]).unwrap();
        let length = far.length / NM_PER_MM;
        assert!((30.0..34.1).contains(&length), "{far:?}");
        assert!(far.at.x > 34_000_000, "{far:?}");
        // Farther from all copper than a thermal relief keeps it
        assert_eq!(squares.farthest(&[pt_mm(60.0, 60.0)]), None);
    }
}
