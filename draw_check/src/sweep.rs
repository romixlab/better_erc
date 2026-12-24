//! The pair sweep: the pairs of items a test scores, with an exemption predicate, and the two tests most layout
//! checks use: shared area and room short of a margin

use crate::geom::Rect;
use crate::shape::{Shape, separation_under};
use std::collections::BTreeMap;

/// A pair of items the sweep found, by their indices, `a` before `b`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub a: usize,
    pub b: usize,
    /// What the test measured: the larger, the worse
    pub score: i64,
}

/// The `pairs` of items, lower index first, that `exempt` lets through and `hit` scores: every pair there is, or only
/// those the caller knows to be near enough, in ascending order. Items of one `group` count as one item: of
/// the pairs between two groups the highest score is kept, the first on a tie. Hits come in the order of their
/// groups.
pub fn sweep(
    pairs: impl IntoIterator<Item = (usize, usize)>,
    group: impl Fn(usize) -> usize,
    mut exempt: impl FnMut(usize, usize) -> bool,
    mut hit: impl FnMut(usize, usize) -> Option<i64>,
) -> Vec<Hit> {
    let mut found: BTreeMap<(usize, usize), Hit> = BTreeMap::new();
    for (a, b) in pairs {
        if exempt(a, b) {
            continue;
        }
        let Some(score) = hit(a, b) else { continue };
        let (ga, gb) = (group(a), group(b));
        let e = found
            .entry((ga.min(gb), ga.max(gb)))
            .or_insert(Hit { a, b, score });
        if score > e.score {
            *e = Hit { a, b, score };
        }
    }
    found.into_values().collect()
}

/// The area two items drawn as shapes share, when their shapes overlap: the overlap of the boxes around each
/// item's shapes, at least 1 where the shapes only cross
pub fn overlap_area(a: &[Shape], b: &[Shape]) -> Option<i64> {
    separation_under(a, b, 0)?;
    let reach = |s: &[Shape]| s.iter().map(Shape::bbox).reduce(Rect::union);
    let shared = reach(a)?.intersection(reach(b)?);
    Some(shared.map_or(1, |i| i.width().max(1) * i.height().max(1)))
}

/// How far two items drawn as shapes fall short of the room their margins ask for, each item's margin grown around
/// it: `None` when they keep it, or when they overlap bare (that is [`overlap_area`]'s)
pub fn shortfall(a: &[Shape], b: &[Shape], margins: (i64, i64)) -> Option<i64> {
    let room = margins.0 + margins.1;
    let apart = separation_under(a, b, room)?;
    (apart >= 0).then_some(room - apart)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Pt;

    fn square(x: i64, y: i64, side: i64) -> Shape {
        Shape::Box(Rect::of(Pt::new(x, y), Pt::new(x + side, y + side)))
    }

    #[test]
    fn pairs_by_group_keep_their_highest_score() {
        // Items 0 and 1 are one group; 3 is exempt from everything
        let group = |i: usize| if i == 1 { 0 } else { i };
        let scores = [[0, 0, 5, 0], [0, 0, 7, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
        let hits = sweep(
            (0..4).flat_map(|a| (a + 1..4).map(move |b| (a, b))),
            group,
            |a, b| a == 3 || b == 3,
            |a, b| (scores[a][b] > 0).then_some(scores[a][b]),
        );
        assert_eq!(
            hits,
            [Hit {
                a: 1,
                b: 2,
                score: 7
            }]
        );
    }

    #[test]
    fn overlap_and_shortfall_split_at_touching() {
        let a = [square(0, 0, 10)];
        assert_eq!(overlap_area(&a, &[square(5, 5, 10)]), Some(25));
        assert_eq!(overlap_area(&a, &[square(12, 0, 10)]), None);
        assert_eq!(shortfall(&a, &[square(12, 0, 10)], (2, 3)), Some(3));
        assert_eq!(shortfall(&a, &[square(15, 0, 10)], (2, 3)), None);
        assert_eq!(shortfall(&a, &[square(5, 5, 10)], (2, 3)), None);
    }
}
