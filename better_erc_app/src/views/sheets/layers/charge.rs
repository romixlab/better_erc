//! Charge that moves along the wires of the nets that are on, from the source to the loads (VIEW-66).
//!
//! The dots are shapes of egui and no layer: the sheet and what lies over it keep their pictures while they move. The
//! window is drawn again for them only while a wire with movement is in view.

use super::Showing;
use crate::views::sheets::shapes::{point, polyline};
use better_erc::workspace::query::Run;
use egui::{Painter, Shape};
use paint_canvas::Sight;
use paint_list::kurbo::{Point, Rect, Shape as _};
use std::time::Duration;

/// How far a dot is from the next one, points
const SPACING: f64 = 14.0;

/// How fast the dots move, points in a second: the same on every net, as no current is known
const SPEED: f64 = 24.0;

/// The radius of a dot in nanometres, and the least and the most of it in points
const RADIUS: f64 = 350_000.0;
const RADIUS_MIN: f64 = 1.0;
const RADIUS_MAX: f64 = 4.0;

/// With more dots than this in view, all of them are further apart
const DOTS_MAX: f64 = 3_000.0;

/// The time from one picture of the dots to the next
const FRAME: Duration = Duration::from_millis(33);

/// Paints the dots where they are now, and asks for the next frame while there is something that moves
pub(super) fn paint(painter: &Painter, sight: &Sight, on: &Showing<'_>) {
    if !on.powered.moves {
        return;
    }
    let seen = sight.rect().intersect(painter.clip_rect());
    if !seen.is_positive() {
        return;
    }
    let seen = Rect::from_points(sight.to_world(seen.min), sight.to_world(seen.max));
    let runs = on.powered.wires().iter().flat_map(|w| &w.runs);
    let ways: Vec<Way> = runs.filter_map(|run| Way::in_view(run, seen)).collect();
    if ways.is_empty() {
        return;
    }
    let ctx = painter.ctx();
    let (time, predicted, is_seen) = ctx.input(|i| {
        let is_seen = i.viewport().visible() != Some(false);
        (i.time, i.predicted_dt, is_seen)
    });
    if !is_seen {
        return;
    }
    // Egui takes the time of a frame off again
    let frame = Duration::try_from_secs_f32(predicted).unwrap_or_default();
    ctx.request_repaint_after(FRAME + frame);

    let per_point = sight.world_per_point();
    let radius = (RADIUS / per_point).clamp(RADIUS_MIN, RADIUS_MAX) as f32;
    let colour = on.scene.inks.wire;
    let dots = places(&ways, per_point, time);
    painter.extend(dots.map(|at| Shape::circle_filled(sight.to_screen(at), radius, colour)));
}

/// The part of a run that is in view, nanometres
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    from: Point,
    to: Point,
    length: f64,
    /// How far the start of the run is from the source
    before: f64,
    /// Where the part in view starts and ends, from the start of the run
    seen: (f64, f64),
}

impl Way {
    /// `None` for a run that is not in view, and for one without a length
    fn in_view(run: &Run, view: Rect) -> Option<Way> {
        let (from, to) = (point(run.line.a), point(run.line.b));
        let length = from.distance(to);
        // The box says it at once for most of the wires of a sheet that is seen from near
        let around = polyline(&[run.line.a, run.line.b]).bounding_box();
        if length == 0.0 || around.x0 > view.x1 || around.x1 < view.x0 {
            return None;
        }
        let (mut first, mut last) = (0.0_f64, 1.0_f64);
        let sides = [
            (from.x, to.x - from.x, view.x0, view.x1),
            (from.y, to.y - from.y, view.y0, view.y1),
        ];
        for (at, along, low, high) in sides {
            if along == 0.0 {
                if at < low || at > high {
                    return None;
                }
                continue;
            }
            let (a, b) = ((low - at) / along, (high - at) / along);
            first = first.max(a.min(b));
            last = last.min(a.max(b));
        }
        (first < last).then_some(Way {
            from,
            to,
            length,
            before: run.before as f64,
            seen: (first * length, last * length),
        })
    }
}

/// Where the dots are at a time in seconds, with `per_point` nanometres to a point on the screen.
///
/// A dot is one of a row that starts at the source, so it goes on from a piece of wire to the next one.
fn places(ways: &[Way], per_point: f64, time: f64) -> impl Iterator<Item = Point> + '_ {
    let in_view: f64 = ways.iter().map(|w| w.seen.1 - w.seen.0).sum();
    let spacing = (SPACING * per_point).max(in_view / DOTS_MAX);
    let moved = (time * SPEED * per_point).rem_euclid(spacing);
    ways.iter().flat_map(move |way| {
        let (first, last) = way.seen;
        let row = moved - way.before;
        let next = ((first - row) / spacing).ceil();
        let dots = (0_u32..).map(move |i| (next + f64::from(i)) * spacing + row);
        // The end of a piece is the start of the next one
        dots.take_while(move |at| *at < last)
            .map(move |at| way.from.lerp(way.to, at / way.length))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::model::Pt;
    use better_erc::model::geometry::Segment;

    /// Nanometres in a point: a spacing is 14 000
    const SCALE: f64 = 1_000.0;

    const ALL: Rect = Rect::new(-1e9, -1e9, 1e9, 1e9);

    fn run(a: (i64, i64), b: (i64, i64), before: i64) -> Run {
        Run {
            line: Segment::new(Pt::new(a.0, a.1), Pt::new(b.0, b.1)),
            before,
        }
    }

    fn dots(runs: &[Run], view: Rect, time: f64) -> Vec<(i64, i64)> {
        let ways: Vec<Way> = runs.iter().filter_map(|r| Way::in_view(r, view)).collect();
        let dots = places(&ways, SCALE, time);
        dots.map(|p| (p.x.round() as i64, p.y.round() as i64))
            .collect()
    }

    #[test]
    fn the_dots_move_from_the_start_of_a_run_to_its_end() {
        let right = [run((0, 0), (40_000, 0), 0)];
        assert_eq!(dots(&right, ALL, 0.0), [(0, 0), (14_000, 0), (28_000, 0)]);
        // A quarter of a second is 6 points
        let later = [(6_000, 0), (20_000, 0), (34_000, 0)];
        assert_eq!(dots(&right, ALL, 0.25), later);
        let up = [run((0, 40_000), (0, 0), 0)];
        assert_eq!(
            dots(&up, ALL, 0.25),
            [(0, 34_000), (0, 20_000), (0, 6_000)]
        );
    }

    #[test]
    fn the_row_goes_on_over_a_corner() {
        let whole = [run((0, 0), (60_000, 0), 0)];
        let bent = [
            run((0, 0), (25_000, 0), 0),
            run((25_000, 0), (25_000, 35_000), 25_000),
        ];
        for time in [0.0, 0.1, 0.4, 7.3] {
            let along = |(x, y): (i64, i64)| x + y;
            let straight: Vec<i64> = dots(&whole, ALL, time).into_iter().map(along).collect();
            let bent: Vec<i64> = dots(&bent, ALL, time).into_iter().map(along).collect();
            assert_eq!(straight, bent, "{time}");
        }
    }

    #[test]
    fn only_what_is_in_view_has_dots() {
        let view = Rect::new(10_000.0, -5_000.0, 30_000.0, 5_000.0);
        let through = [run((0, 0), (1_000_000, 0), 0)];
        assert_eq!(dots(&through, view, 0.0), [(14_000, 0), (28_000, 0)]);
        for beside in [
            run((0, 9_000), (40_000, 9_000), 0),
            run((40_000, 0), (50_000, 0), 0),
            run((0, 0), (0, 0), 0),
        ] {
            assert_eq!(Way::in_view(&beside, view), None, "{beside:?}");
        }
    }

    #[test]
    fn very_many_dots_are_further_apart() {
        let long = 14_000 * 9_000;
        let runs = [run((0, 0), (long, 0), 0), run((0, 1), (long, 1), 0)];
        let view = Rect::new(-1e12, -1e12, 1e12, 1e12);
        let count = dots(&runs, view, 0.0).len() as f64;
        assert!((count - DOTS_MAX).abs() <= 2.0, "{count}");
    }
}
