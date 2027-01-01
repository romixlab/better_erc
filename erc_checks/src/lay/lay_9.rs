//! `LAY-9` No tooling holes or panel rails

use super::NM_PER_MM;
use super::lay_8;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::layout::{BoardData, Footprint, Geom, LayerKind, Layout, Pad, Pt};
use erc_model::{PartId, Provenance, Subject};
use std::collections::BTreeSet;

pub struct Lay9;

static META: CheckMeta = CheckMeta {
    id: "LAY-9",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Outline),
        Need::Project("LAY-8.assembly"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "panel",
            default: 0.0,
            unit: "",
            doc: "whether panel rails are planned for the board, by its own panel file, the fab or the assembler",
            choices: &["open", "planned"],
        },
        Param {
            name: "strip",
            default: 5.0,
            unit: "mm",
            doc: "how wide a strip along two opposite edges the assembly line needs free of parts",
            choices: &[],
        },
        Param {
            name: "tooling_hole",
            default: 1.5,
            unit: "mm",
            doc: "diameter from which an unplated hole can locate the board in a fixture",
            choices: &[],
        },
    ],
};

/// The edges in the order of [`clearances`]
const EDGES: [&str; 4] = ["left", "right", "top", "bottom"];

/// The points of an arc that lie farthest left, right, up and down on its circle, those that the arc runs through
fn arc_extremes(start: Pt, mid: Pt, end: Pt) -> Vec<Pt> {
    let from_start = |p: Pt| ((p.x - start.x) as f64, (p.y - start.y) as f64);
    let ((mx, my), (ex, ey)) = (from_start(mid), from_start(end));
    let twice = 2.0 * (mx * ey - my * ex);
    if twice.abs() < 1.0 {
        return Vec::new();
    }
    // The centre of the circle through the three points, from `start`
    let (m, e) = (mx * mx + my * my, ex * ex + ey * ey);
    let (cx, cy) = ((ey * m - my * e) / twice, (mx * e - ex * m) / twice);
    let r = cx.hypot(cy);
    // The arc is the part of the circle on the same side of the line from start to end as its middle
    let side = |x: f64, y: f64| ex * y - ey * x;
    [(cx - r, cy), (cx + r, cy), (cx, cy - r), (cx, cy + r)]
        .into_iter()
        .filter(|(x, y)| side(*x, *y) * side(mx, my) > 0.0)
        .map(|(x, y)| Pt::new(start.x + x.round() as i64, start.y + y.round() as i64))
        .collect()
}

/// The box around the board's outline: its smallest and largest corner
pub(super) fn outline_box(layout: &Layout) -> Option<(Pt, Pt)> {
    let mut points: Vec<Pt> = Vec::new();
    for shape in layout.outline() {
        match &shape.geom {
            Geom::Line(a, b) | Geom::Rect(a, b) => points.extend([*a, *b]),
            Geom::Circle { center, radius } => points.extend([
                Pt::new(center.x - radius, center.y - radius),
                Pt::new(center.x + radius, center.y + radius),
            ]),
            Geom::Arc { start, mid, end } => {
                points.extend([*start, *mid, *end]);
                points.extend(arc_extremes(*start, *mid, *end));
            }
            Geom::Poly(corners) => points.extend(corners),
            Geom::Bezier(controls) => points.extend(controls),
        }
    }
    let low = Pt::new(
        points.iter().map(|p| p.x).min()?,
        points.iter().map(|p| p.y).min()?,
    );
    let high = Pt::new(
        points.iter().map(|p| p.x).max()?,
        points.iter().map(|p| p.y).max()?,
    );
    Some((low, high))
}

/// Half the width and height of the box around a pad as it is turned, nm
fn half_size(pad: &Pad) -> (f64, f64) {
    let (sin, cos) = pad.rotation.to_radians().sin_cos();
    let (w, h) = (pad.size.x as f64 / 2.0, pad.size.y as f64 / 2.0);
    (
        (w * cos).abs() + (h * sin).abs(),
        (w * sin).abs() + (h * cos).abs(),
    )
}

/// How far a pad is from the left, right, top and bottom edge, nm; negative past the edge
fn clearances(pad: &Pad, (low, high): (Pt, Pt)) -> [f64; 4] {
    let (w, h) = half_size(pad);
    [
        (pad.at.x - low.x) as f64 - w,
        (high.x - pad.at.x) as f64 - w,
        (pad.at.y - low.y) as f64 - h,
        (high.y - pad.at.y) as f64 - h,
    ]
}

/// The machine-placed part nearest to each edge and its distance, nm
fn nearest(
    layout: &Layout,
    placed: &[(PartId, &Footprint)],
    board: (Pt, Pt),
) -> Option<[(PartId, f64); 4]> {
    let first = placed.first()?.0;
    let mut out = [(first, f64::INFINITY); 4];
    for (part, f) in placed {
        for pad in f.pads.iter().map(|id| layout.pad(*id)) {
            if !pad.on_side(LayerKind::Copper, f.side) {
                continue;
            }
            for (best, distance) in out.iter_mut().zip(clearances(pad, board)) {
                if distance < best.1 {
                    *best = (*part, distance);
                }
            }
        }
    }
    Some(out)
}

/// Whether a part of the schematic is on the board more than once: the board file is itself a panel
fn is_panel(layout: &Layout) -> bool {
    let mut seen = BTreeSet::new();
    layout
        .footprints
        .iter()
        .filter_map(|f| f.part)
        .any(|p| !seen.insert(p))
}

/// Unplated holes of at least `smallest` nm
fn tooling_holes(layout: &Layout, smallest: f64) -> usize {
    layout
        .pads
        .iter()
        .filter(|p| p.kind == "np_thru_hole")
        .filter_map(|p| p.drill)
        .filter(|d| d.x == d.y && d.x as f64 >= smallest)
        .count()
}

impl Check for Lay9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board the project marks as machine assembled (`assembly` of `LAY-8`) with no rails planned: no pair of
    /// opposite edges with a strip free of machine-placed parts, to hold the board by. A board file without an
    /// outline is a draft, and one with several copies of a part is a panel: neither is looked at.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        if cx.choice(&lay_8::META, "assembly") != "machine"
            || cx.choice(&META, "panel") == "planned"
            || is_panel(layout)
        {
            return Vec::new();
        }
        let Some(board) = outline_box(layout) else {
            return Vec::new();
        };
        let Some(near) = nearest(layout, &lay_8::placed(cx, layout), board) else {
            return Vec::new();
        };
        let strip = cx.param(&META, "strip") * NM_PER_MM;
        let blocked: Vec<usize> = (0..EDGES.len()).filter(|i| near[*i].1 < strip).collect();
        let held = |pair: [usize; 2]| !pair.iter().any(|i| blocked.contains(i));
        if held([0, 1]) || held([2, 3]) {
            return Vec::new();
        }
        let u = cx.units();
        let said: Vec<String> = blocked
            .iter()
            .map(|i| {
                let (part, distance) = near[*i];
                let name = &b.part(part).designator;
                let edge = EDGES[*i];
                if distance < 0.0 {
                    format!("{name} over the {edge} edge")
                } else {
                    format!(
                        "{name} {} from the {edge} edge",
                        u.len(distance.round() as i64)
                    )
                }
            })
            .collect();
        let holes = tooling_holes(layout, cx.param(&META, "tooling_hole") * NM_PER_MM);
        let located = match holes {
            0 => ", and no tooling holes",
            1 => ", and one tooling hole only",
            _ => "",
        };
        vec![
            cx.finding(&META)
                .subject(Subject::Board(cx.board_id))
                .related_parts(blocked.iter().map(|i| near[*i].0))
                .message(format!(
                    "no two opposite edges free for the assembly line, and no panel rails planned: {}{located}",
                    and_list(&said)
                ))
                .fact(
                    "strip",
                    u.len(strip.round() as i64),
                    cx.param_source(&META, "strip"),
                )
                .fact(
                    "assembly",
                    "machine",
                    cx.param_source(&lay_8::META, "assembly"),
                )
                .fact(
                    "tooling holes",
                    holes,
                    Provenance::Board {
                        file: layout.file.clone(),
                    },
                )
                .fix(
                    "plan a panel with rails, tooling holes and fiducials and set panel = \"planned\", or keep the \
                     strip along two opposite edges free",
                )
                .build(),
        ]
    }
}

inventory::submit!(Registered(&Lay9));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};
    use erc_model::layout::{Geom, Layout, Shape};
    use erc_model::pt_mm;

    // A 40 by 25 mm board: R1 2 mm from the left edge, R2 from the right, U1 from the top. The bottom edge is
    // free, with the through-hole J1 near it, which no machine places. The outline is drawn in a footprint.
    const SCHEMATIC: &str = "lay-9_no_free_edges";

    #[test]
    fn parts_at_the_edges() {
        let found = fingerprints(&super::Lay9, SCHEMATIC);
        assert_eq!(found, ["LAY-9:board lay-9_no_free_edges"], "{found:?}");
    }

    // A round board of two half circles whose ends lie at 45 degrees
    #[test]
    fn a_round_outline() {
        let (r, at) = (10.0, 10.0 * std::f64::consts::FRAC_1_SQRT_2);
        let half = |mid: f64| Shape {
            layer: erc_model::layer::kicad::layer("Edge.Cuts"),
            geom: Geom::Arc {
                start: pt_mm(-at, -at),
                mid: pt_mm(mid, -mid),
                end: pt_mm(at, at),
            },
            width: 100_000,
            filled: false,
        };
        let layout = Layout {
            graphics: vec![half(at), half(-at)],
            ..Layout::default()
        };
        let (low, high) = super::outline_box(&layout).unwrap();
        for (found, wanted) in [(low.x, -r), (low.y, -r), (high.x, r), (high.y, r)] {
            assert!(
                (found as f64 - wanted * 1e6).abs() < 10.0,
                "{low:?} {high:?}"
            );
        }
        // The half circle to the upper right alone
        let straight = super::arc_extremes(pt_mm(-at, -at), pt_mm(at, -at), pt_mm(at, at));
        assert_eq!(straight.len(), 2, "{straight:?}");
    }

    #[test]
    fn quiet_with_a_plan_or_free_edges() {
        for (key, value) in [("LAY-9.panel", "planned"), ("LAY-9.strip", "1")] {
            let mut opts = with_project(SCHEMATIC);
            opts.config.set_text(key, value).unwrap();
            let found = fingerprints_with(&super::Lay9, SCHEMATIC, &opts);
            assert!(found.is_empty(), "{key} = {value}: {found:?}");
        }
    }

    #[test]
    fn not_run_without_the_assembly_setting() {
        let report = report_with(&super::Lay9, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-9"));
    }
}
