//! Places in a sequence that let an edit move one object without touching its neighbours.

use circuit_model::circuit::ORDER_STEP;

/// Gives each entry a place so that the places ascend.
///
/// `old` has the place each entry had, `None` for a new one. As many as possible keep theirs; the others go between
/// their neighbours. Where there is no room left, all get new places.
pub(crate) fn places(old: &[Option<i64>]) -> Vec<i64> {
    let kept = ascending(old);
    let mut out: Vec<i64> = Vec::with_capacity(old.len());
    let mut before: Option<i64> = None;
    let mut i = 0;
    while i < old.len() {
        let run = kept.iter().skip(i).take_while(|k| !**k).count();
        let after = old.get(i + run).copied().flatten();
        let count = i64::try_from(run).unwrap_or(i64::MAX);
        let (from, step) = match (before, after) {
            _ if run == 0 => (0, 1),
            (None, None) => (0, ORDER_STEP),
            (Some(b), None) => (b, ORDER_STEP),
            (None, Some(a)) => (
                a.saturating_sub(ORDER_STEP.saturating_mul(count + 1)),
                ORDER_STEP,
            ),
            (Some(b), Some(a)) => (b, a.saturating_sub(b) / (count + 1)),
        };
        // A foreign file may have places at the ends of the range
        let last = step.checked_mul(count).and_then(|w| from.checked_add(w));
        if step < 1 || last.is_none() || from == i64::MIN {
            return (1..)
                .step_by(1)
                .map(|n: i64| n * ORDER_STEP)
                .take(old.len())
                .collect();
        }
        out.extend((1..=count).map(|n| from + step * n));
        out.extend(after);
        before = out.last().copied();
        i += run + 1;
    }
    out
}

/// Which entries form the longest ascending sequence.
fn ascending(old: &[Option<i64>]) -> Vec<bool> {
    // The end of the best sequence of each length, and what came before each entry in its own
    let mut ends: Vec<(i64, usize)> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; old.len()];
    for (i, place) in old.iter().enumerate() {
        let Some(place) = place else { continue };
        let at = ends.partition_point(|(p, _)| p < place);
        if let Some(b) = before.get_mut(i) {
            *b = at.checked_sub(1).and_then(|a| ends.get(a)).map(|(_, j)| *j);
        }
        match ends.get_mut(at) {
            Some(e) => *e = (*place, i),
            None => ends.push((*place, i)),
        }
    }
    let mut kept = vec![false; old.len()];
    let mut next = ends.last().map(|(_, i)| *i);
    while let Some(i) = next {
        if let Some(k) = kept.get_mut(i) {
            *k = true;
        }
        next = before.get(i).copied().flatten();
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::places;

    #[test]
    fn the_first_file_leaves_room() {
        assert_eq!(places(&[None, None, None]), [1024, 2048, 3072]);
    }

    #[test]
    fn an_insertion_and_a_move_touch_one_entry() {
        assert_eq!(places(&[Some(1024), None, Some(2048)]), [1024, 1536, 2048]);
        assert_eq!(
            places(&[Some(3072), Some(1024), Some(2048)]),
            [0, 1024, 2048]
        );
        assert_eq!(places(&[Some(1024), Some(2048), None]), [1024, 2048, 3072]);
    }

    #[test]
    fn without_room_all_are_placed_again() {
        assert_eq!(places(&[Some(1), None, Some(2)]), [1024, 2048, 3072]);
        assert_eq!(places(&[Some(i64::MAX), None]), [1024, 2048]);
        assert_eq!(places(&[None, Some(i64::MIN)]), [1024, 2048]);
        assert_eq!(
            places(&[Some(5), Some(5)])
                .windows(2)
                .filter(|w| w[0] >= w[1])
                .count(),
            0
        );
    }
}
