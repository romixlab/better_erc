//! Alignment: rows and columns things share, things that just miss one, and the lines a set of positions clusters
//! into

use crate::geom::{Pt, Rect, Segment};
use std::collections::BTreeMap;

/// An axis things line up on
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Axis {
    /// A column: x is compared
    X,
    /// A row: y is compared
    Y,
}

/// A line an item offers on an axis: its kind (an anchor, an edge, a centre; compared like with like) and a point
/// on it
pub type Mark = (u8, Pt);

/// Two items whose lines just miss each other on an axis
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Miss {
    /// How far apart the lines are, more than 0
    pub off: i64,
    /// Where the first item's line is on the axis
    pub a: i64,
    /// Where the second item's line is on the axis
    pub b: i64,
}

impl Axis {
    /// The coordinate the axis compares
    pub fn of(self, p: Pt) -> i64 {
        match self {
            Axis::X => p.x,
            Axis::Y => p.y,
        }
    }

    /// The compared coordinate's name
    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
        }
    }

    /// What a shared line is called
    pub fn line(self) -> &'static str {
        match self {
            Axis::X => "column",
            Axis::Y => "row",
        }
    }

    /// `p` moved across the line by `d`: along x for a column, along y for a row
    pub fn shifted(self, p: Pt, d: i64) -> Pt {
        match self {
            Axis::X => Pt::new(p.x + d, p.y),
            Axis::Y => Pt::new(p.x, p.y + d),
        }
    }

    /// Whether a segment runs the way a move across the line goes: horizontal for a column, vertical for a row
    pub fn runs_across(self, s: Segment) -> bool {
        !s.is_empty()
            && match self {
                Axis::X => s.a.y == s.b.y,
                Axis::Y => s.a.x == s.b.x,
            }
    }

    /// How far apart the boxes are across the axis: negative when they run alongside each other
    pub fn apart(self, a: Rect, b: Rect) -> i64 {
        match self {
            Axis::X => (a.min.y - b.max.y).max(b.min.y - a.max.y),
            Axis::Y => (a.min.x - b.max.x).max(b.min.x - a.max.x),
        }
    }

    /// The smallest offset between lines of one kind of two items, more than 0 and under `snap`, of a kind that
    /// `counts`; `None` when a pair of lines of one kind agrees exactly, whatever its kind
    pub fn miss(
        self,
        a: &[Mark],
        b: &[Mark],
        snap: i64,
        counts: impl Fn(u8) -> bool,
    ) -> Option<Miss> {
        let mut best: Option<Miss> = None;
        for (ka, pa) in a {
            for (_, pb) in b.iter().filter(|(kb, _)| kb == ka) {
                let (va, vb) = (self.of(*pa), self.of(*pb));
                let off = (va - vb).abs();
                if off == 0 {
                    return None;
                }
                if counts(*ka) && off < snap && best.is_none_or(|m| off < m.off) {
                    best = Some(Miss { off, a: va, b: vb });
                }
            }
        }
        best
    }
}

/// A line a group of positions shares, with the members that fall just off it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line<T> {
    /// Where the line is
    pub at: i64,
    pub off: Vec<(i64, T)>,
}

/// The lines in a set of positions: values closer than `snap`, chained, form one group, whose line is the value most
/// of them share, on a tie the lowest with `low_wins`, else the highest. A group all on one line gives no line.
pub fn line_up<T: Copy>(members: &[(i64, T)], snap: i64, low_wins: bool) -> Vec<Line<T>> {
    let mut sorted = members.to_vec();
    sorted.sort_by_key(|(v, _)| *v);
    let mut groups: Vec<Vec<(i64, T)>> = Vec::new();
    for m in sorted {
        match groups.last_mut() {
            Some(g) if g.last().is_some_and(|last| m.0 - last.0 < snap) => g.push(m),
            _ => groups.push(vec![m]),
        }
    }
    let mut out = Vec::new();
    for group in groups {
        let mut count: BTreeMap<i64, usize> = BTreeMap::new();
        for (v, _) in &group {
            *count.entry(*v).or_default() += 1;
        }
        if count.len() < 2 {
            continue;
        }
        let most = count.values().copied().max().unwrap_or(0);
        let tied = count.iter().filter(|(_, c)| **c == most).map(|(v, _)| *v);
        let at = if low_wins { tied.min() } else { tied.max() };
        let Some(at) = at else { continue };
        let off = group.into_iter().filter(|(v, _)| *v != at).collect();
        out.push(Line { at, off });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_near_miss_is_the_closest_pair_unless_one_agrees() {
        let a = [(0, Pt::new(10, 0)), (1, Pt::new(20, 0))];
        let b = [(0, Pt::new(13, 50)), (1, Pt::new(21, 50))];
        let all = |_| true;
        assert_eq!(
            Axis::X.miss(&a, &b, 5, all),
            Some(Miss {
                off: 1,
                a: 20,
                b: 21
            })
        );
        assert_eq!(Axis::X.miss(&a, &b, 1, all), None);
        // Kind 1 does not count: only the anchors miss
        assert_eq!(Axis::X.miss(&a, &b, 5, |k| k == 0).map(|m| m.off), Some(3));
        // An exact agreement of any kind clears the pair
        let c = [(0, Pt::new(12, 0)), (1, Pt::new(21, 0))];
        assert_eq!(Axis::X.miss(&c, &b, 5, |k| k == 0), None);
        assert_eq!(Axis::Y.miss(&a, &b, 100, all).map(|m| m.off), Some(50));
    }

    #[test]
    fn positions_cluster_into_lines() {
        let members = [
            (10, 'a'),
            (10, 'b'),
            (12, 'c'),
            (40, 'd'),
            (41, 'e'),
            (90, 'f'),
        ];
        let lines = line_up(&members, 5, true);
        assert_eq!(
            lines,
            [
                Line {
                    at: 10,
                    off: vec![(12, 'c')]
                },
                Line {
                    at: 40,
                    off: vec![(41, 'e')]
                },
            ]
        );
        assert_eq!(line_up(&members, 5, false)[1].at, 41);
    }

    #[test]
    fn moves_and_spans_follow_the_axis() {
        let p = Pt::new(1, 2);
        assert_eq!(Axis::X.shifted(p, 5), Pt::new(6, 2));
        assert_eq!(Axis::Y.shifted(p, 5), Pt::new(1, 7));
        let flat = Segment::new(Pt::new(0, 0), Pt::new(10, 0));
        assert!(Axis::X.runs_across(flat) && !Axis::Y.runs_across(flat));
        let a = Rect::of(Pt::new(0, 0), Pt::new(10, 10));
        let b = Rect::of(Pt::new(0, 15), Pt::new(10, 20));
        assert_eq!(Axis::X.apart(a, b), 5);
        assert_eq!(Axis::Y.apart(a, b), -10);
    }
}
