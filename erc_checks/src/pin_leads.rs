//! The leads of a footprint's 3D models in its plated holes, for `LAY-46`: how wide each is where it goes through the
//! board, and how far down it reaches.
//!
//! The model is cut level by level between the face of the board and its other side. What belongs to a hole is the
//! group of touching outlines around its middle. Where a group is around two holes, the body of the part is there and
//! not its leads, and nothing is said of these holes. The frame is that of [`crate::model3d`].

use crate::libraries::PinLead;
use crate::model3d::{ModelCache, ModelOptions, ModelReport, Resolved, placed_triangles};
use erc_analysis::outline::{self, P};
use erc_model::LocalFootprint;
use erc_step::Vec3;
use std::f64::consts::PI;

/// The first level below the face of the board, mm: a body may stand a little lower than the face
const FIRST_MM: f64 = 0.2;

/// How many levels a lead is cut at
const LEVELS: u32 = 5;

/// How much of a lead at its tip is not cut, mm: the tip is made narrower
const TIP_MM: f64 = 0.5;

/// The thickness of a board that states none, mm: thinner than most, so that the levels are inside it
const THIN_MM: f64 = 0.8;

/// How far apart two outlines are and still touch, mm
const TOUCH_MM: f64 = 0.01;

/// The steps towards the middle of the smallest circle
const STEPS: u32 = 400;

/// A line of the model at a level, and its box
type Cut = [P; 2];

/// Where the plane at `z` cuts a triangle
fn cut(tri: &[Vec3; 3], z: f64) -> Option<Cut> {
    let mut ends = Vec::with_capacity(3);
    for i in 0..3 {
        let (a, b) = (tri[i], tri[(i + 1) % 3]);
        if (a[2] > z) != (b[2] > z) {
            let t = (z - a[2]) / (b[2] - a[2]);
            ends.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    Some([*ends.first()?, *ends.get(1)?])
}

/// A group of touching outlines
struct Outline {
    low: P,
    high: P,
    points: Vec<P>,
}

impl Outline {
    fn touches(&self, other: &Outline) -> bool {
        (0..2).all(|k| {
            self.low[k] <= other.high[k] + TOUCH_MM && other.low[k] <= self.high[k] + TOUCH_MM
        })
    }

    fn around(&self, at: P) -> bool {
        (0..2).all(|k| self.low[k] <= at[k] && at[k] <= self.high[k])
    }

    fn join(&mut self, other: Outline) {
        for k in 0..2 {
            self.low[k] = self.low[k].min(other.low[k]);
            self.high[k] = self.high[k].max(other.high[k]);
        }
        self.points.extend(other.points);
    }
}

/// The groups of touching outlines at a level, by their boxes
fn outlines(tris: &[[Vec3; 3]], z: f64) -> Vec<Outline> {
    let mut groups: Vec<Outline> = Vec::new();
    for [a, b] in tris.iter().filter_map(|t| cut(t, z)) {
        let mut mine = Outline {
            low: [a[0].min(b[0]), a[1].min(b[1])],
            high: [a[0].max(b[0]), a[1].max(b[1])],
            points: vec![a, b],
        };
        // A wider box may touch a group that it did not touch before
        while let Some(i) = groups.iter().position(|g| g.touches(&mine)) {
            mine.join(groups.swap_remove(i));
        }
        groups.push(mine);
    }
    groups
}

/// A hole: its middle, the direction of its long side, and by how much it is longer than wide
#[derive(Clone, Copy)]
struct Hole {
    at: P,
    along: P,
    longer: f64,
}

/// The width of the narrowest hole that `points` go into, as long as `hole` is longer than wide: of a round hole the
/// smallest circle around them
fn across(points: &[P], hole: Hole) -> f64 {
    let half = hole.longer / 2.0;
    // From the line in the middle of the slot to a point, with the slot's middle at `c`
    let off = |c: P, p: P| {
        let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
        let t = (dx * hole.along[0] + dy * hole.along[1]).clamp(-half, half);
        [dx - t * hole.along[0], dy - t * hole.along[1]]
    };
    let far = |c: P| {
        points
            .iter()
            .map(|p| off(c, *p))
            .map(|d| (d[0].hypot(d[1]), d))
            .max_by(|a, b| a.0.total_cmp(&b.0))
    };
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in points {
        for k in 0..2 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    let mut middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    let mut best = f64::INFINITY;
    for i in 0..STEPS {
        let Some((radius, d)) = far(middle) else {
            return 0.0;
        };
        best = best.min(radius);
        let step = 1.0 / f64::from(i + 2);
        middle = [middle[0] + d[0] * step, middle[1] + d[1] * step];
    }
    2.0 * best
}

/// The share of its circle that the outline around `points` fills: 1 for a round lead, 0.64 for a square one
fn roundness(points: &[P], across: f64) -> f64 {
    let hull = hull(points.to_vec());
    let next = hull.iter().cycle().skip(1);
    let twice: f64 = hull
        .iter()
        .zip(next)
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum();
    (twice.abs() / 2.0) / (PI * across * across / 4.0)
}

/// The corners of the smallest convex outline around the points
fn hull(mut points: Vec<P>) -> Vec<P> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let left = |a: P, b: P, c: P| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0.0
    };
    let half = |points: &mut dyn Iterator<Item = P>| {
        let mut out: Vec<P> = Vec::new();
        for p in points {
            while let [.., a, b] = out[..]
                && !left(a, b, p)
            {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
        out
    };
    let mut out = half(&mut points.iter().copied());
    out.extend(half(&mut points.iter().rev().copied()));
    out
}

/// The triangles of the shown models; `None` when one of them was not read or is not whole
fn triangles(
    models: &[ModelReport],
    cache: &ModelCache,
    opts: &ModelOptions,
) -> Option<Vec<[Vec3; 3]>> {
    let mut out = Vec::new();
    for m in models.iter().filter(|m| !m.entry.hide) {
        let whole = m.analysis.as_ref()?;
        if whole.faces_meshed < whole.faces {
            return None;
        }
        let Resolved::Found { path, .. } = &m.resolved else {
            return None;
        };
        let read = cache.get(path, &opts.read);
        out.extend(placed_triangles(read.as_ref().as_ref().ok()?, &m.entry));
    }
    Some(out)
}

/// The lead in each plated hole of a footprint on a board of `thickness` mm, the package's own vias left out. Empty
/// where a shown model is missing or not whole. A hole without a lead around its middle is not in the list.
pub(crate) fn pin_leads(
    f: &LocalFootprint,
    models: &[ModelReport],
    cache: &ModelCache,
    opts: &ModelOptions,
    thickness: Option<f64>,
) -> Vec<PinLead> {
    let up = |[x, y]: P| [x, -y];
    let mm = |nm: i64| nm as f64 / 1e6;
    let drilled: Vec<(usize, Hole)> = f
        .pads
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let drill = p.drill?;
            let (w, h) = (mm(drill.x), mm(if drill.y > 0 { drill.y } else { drill.x }));
            let side = if w >= h { [1.0, 0.0] } else { [0.0, 1.0] };
            let hole = Hole {
                at: up([mm(p.at.x), mm(p.at.y)]),
                along: up(outline::rotate(side, p.rotation)),
                longer: (w - h).abs(),
            };
            Some((i, hole))
        })
        .collect();
    if drilled.is_empty() {
        return Vec::new();
    }
    let Some(tris) = triangles(models, cache, opts) else {
        return Vec::new();
    };
    let lowest = tris.iter().flatten().map(|p| p[2]);
    let lowest = lowest.fold(f64::INFINITY, f64::min);
    let last = (-thickness.unwrap_or(THIN_MM)).max(lowest + TIP_MM);
    if last > -FIRST_MM {
        return Vec::new();
    }
    let levels: Vec<Vec<Outline>> = (0..LEVELS)
        .map(|i| {
            let share = f64::from(i) / f64::from(LEVELS - 1);
            outlines(&tris, -FIRST_MM + share * (last + FIRST_MM))
        })
        .collect();
    let mut out = Vec::new();
    for (i, hole) in &drilled {
        let pad = &f.pads[*i];
        if pad.kind == "np_thru_hole" || outline::is_via(pad, &f.pads) {
            continue;
        }
        let mut widths: Vec<(f64, f64)> = Vec::new();
        let mut shared = false;
        for level in &levels {
            let Some(lead) = level.iter().find(|o| o.around(hole.at)) else {
                // A shorter lead than another of the same part ends above this level
                break;
            };
            shared |= drilled.iter().any(|(j, o)| j != i && lead.around(o.at));
            let wide = across(&lead.points, *hole);
            widths.push((wide, roundness(&lead.points, wide)));
        }
        let narrow = widths
            .iter()
            .copied()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(w, _)| *w > 0.0 && !shared);
        let Some((narrow, roundness)) = narrow else {
            continue;
        };
        let wide = widths.iter().map(|(w, _)| *w).fold(narrow, f64::max);
        // The lead goes on down from the last level around the hole
        let near = (wide + hole.longer) / 2.0 + TOUCH_MM;
        let reach = tris
            .iter()
            .flatten()
            .filter(|p| (p[0] - hole.at[0]).hypot(p[1] - hole.at[1]) <= near)
            .map(|p| -p[2])
            .fold(0.0, f64::max);
        out.push(PinLead {
            pad: *i,
            narrow_mm: narrow,
            wide_mm: wide,
            round: hole.longer == 0.0 && roundness > PinLead::ROUND_MIN,
            reach_mm: reach,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROUND: Hole = Hole {
        at: [0.0, 0.0],
        along: [1.0, 0.0],
        longer: 0.0,
    };

    fn rectangle(w: f64, h: f64) -> Vec<P> {
        let (x, y) = (w / 2.0, h / 2.0);
        vec![[-x, -y], [x, -y], [x, y], [-x, y]]
    }

    // A pin of 1.3 mm square is 1.84 mm across its corners
    #[test]
    fn a_square_pin_counts_by_its_corners() {
        let pin = rectangle(1.3, 1.3);
        let width = across(&pin, ROUND);
        assert!((width - 1.838).abs() < 0.002, "{width}");
        assert!(roundness(&pin, width) < PinLead::ROUND_MIN);
    }

    #[test]
    fn a_round_pin_is_round() {
        let pin: Vec<P> = (0..24)
            .map(|i| f64::from(i) * PI / 12.0)
            .map(|a| [3.0 + 0.5 * a.cos(), 0.5 * a.sin()])
            .collect();
        let width = across(&pin, ROUND);
        assert!((width - 1.0).abs() < 0.005, "{width}");
        assert!(roundness(&pin, width) > PinLead::ROUND_MIN);
    }

    // A blade of 0.3 by 1.2 mm in a slot that is 0.8 mm longer than wide: its corners are 0.2 mm past the straight
    // part, and 0.15 mm beside the middle, so the slot has to be 0.5 mm wide
    #[test]
    fn a_blade_in_a_slot() {
        let slot = Hole {
            longer: 0.8,
            ..ROUND
        };
        let width = across(&rectangle(1.2, 0.3), slot);
        assert!((width - 0.5).abs() < 0.003, "{width}");
    }

    #[test]
    fn outlines_that_touch_are_one() {
        let wall = |x: f64| [[x, 0.0, -1.0], [x + 1.0, 0.0, -1.0], [x, 0.0, 1.0]];
        let found = outlines(&[wall(0.0), wall(5.0), wall(0.3)], 0.0);
        assert_eq!(found.len(), 2);
    }
}
