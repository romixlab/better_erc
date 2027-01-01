//! `LAY-9` No tooling holes or panel rails

use super::NM_PER_MM;
use super::lay_8;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::layout::{BoardData, Footprint, Geom, LayerKind, LayerRole, Layout, Pad, Pt};
use erc_model::{PartClass, PartId, Provenance, Subject};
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
            default: 1.0,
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

/// The holes that could locate the board in a fixture
#[derive(Clone, Copy)]
struct Holes {
    /// Without plating
    bare: usize,
    /// Mounting holes with plating, whose size varies with it
    plated: usize,
}

/// The middles of the circles of at least `smallest` nm that are cut out of the board: a hole drawn on the outline
/// layer has no plating. The circle that is the edge of a round board is none, and one in a footprint with copper pads
/// is for the pegs of that part.
fn drawn_holes(layout: &Layout, smallest: f64) -> Vec<Pt> {
    let edge = outline_box(layout);
    let free = layout
        .footprints
        .iter()
        .filter(|f| !layout.pads_of(f).any(Pad::is_copper));
    layout
        .graphics
        .iter()
        .chain(free.flat_map(|f| &f.graphics))
        .filter(|s| s.layer.role == LayerRole::Outline)
        .filter_map(|s| match s.geom {
            Geom::Circle { center, radius } => Some((center, radius)),
            _ => None,
        })
        .filter(|(at, r)| {
            let own = (Pt::new(at.x - r, at.y - r), Pt::new(at.x + r, at.y + r));
            2.0 * *r as f64 >= smallest && edge != Some(own)
        })
        .map(|(at, _)| at)
        .collect()
}

/// Counts the round holes of at least `smallest` nm, by their places, those drawn as circles included. A hole in a
/// footprint with copper pads is for the pegs of that part. `None` when the board file does not state its holes.
fn tooling_holes(cx: &Ctx, layout: &Layout, smallest: f64) -> Option<Holes> {
    if !layout.states.has(BoardData::Drills) {
        return None;
    }
    let round = |p: &&Pad| {
        p.drill
            .is_some_and(|d| d.x == d.y && d.x as f64 >= smallest)
    };
    let drawn = drawn_holes(layout, smallest);
    let mut bare: BTreeSet<(i64, i64)> = drawn.iter().map(|at| (at.x, at.y)).collect();
    let mut plated = BTreeSet::new();
    for f in &layout.footprints {
        // A mounting hole of the schematic, or one that was only put on the board
        let mounting = match f.part {
            Some(part) => cx.classes().get(part) == PartClass::MountingHole,
            None => layout.pads_of(f).all(|p| p.net_name.is_none()),
        };
        if mounting || !layout.pads_of(f).any(Pad::is_copper) {
            for p in layout.pads_of(f).filter(round) {
                let into = if p.kind == "np_thru_hole" {
                    &mut bare
                } else {
                    &mut plated
                };
                into.insert((p.at.x, p.at.y));
            }
        }
    }
    Some(Holes {
        bare: bare.len(),
        plated: plated.len(),
    })
}

/// A board that the line can hold by two edges, with fewer than two holes to locate it by
fn holes_only(cx: &Ctx, layout: &Layout, holes: Holes) -> Finding {
    let found = match holes.bare {
        0 => "no unplated hole",
        _ => "only one unplated hole",
    };
    let plated = if holes.plated > 0 {
        "; the plated mounting holes do not serve, as their size varies with the plating"
    } else {
        ""
    };
    let smallest = (cx.param(&META, "tooling_hole") * NM_PER_MM).round() as i64;
    cx.finding(&META)
        .subject(Subject::Board(cx.board_id))
        .key("holes")
        .message(format!(
            "{found} to locate the board by in a fixture, and no panel rails planned: two are needed{plated}"
        ))
        .fact(
            "tooling holes",
            holes.bare,
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact(
            "smallest tooling hole",
            cx.units().len(smallest),
            cx.param_source(&META, "tooling_hole"),
        )
        .fact(
            "assembly",
            "machine",
            cx.param_source(&lay_8::META, "assembly"),
        )
        .fix(
            "add two unplated round holes in opposite corners, or plan a panel with rails and tooling holes and set \
             panel = \"planned\"",
        )
        .build()
}

impl Check for Lay9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board the project marks as machine assembled (`assembly` of `LAY-8`) with no rails planned: no pair of
    /// opposite edges with a strip free of machine-placed parts, to hold the board by; else fewer than two unplated
    /// holes to locate it by. A board file without an outline is a draft, and one with several copies of a part is a
    /// panel: neither is looked at.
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
        let holes = tooling_holes(cx, layout, cx.param(&META, "tooling_hole") * NM_PER_MM);
        if held([0, 1]) || held([2, 3]) {
            return holes
                .filter(|h| h.bare < 2)
                .map(|h| holes_only(cx, layout, h))
                .into_iter()
                .collect();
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
        let located = match holes.map(|h| h.bare) {
            Some(0) => ", and no tooling holes",
            Some(1) => ", and one tooling hole only",
            _ => "",
        };
        let mut out = cx
            .finding(&META)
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
            );
        if let Some(holes) = holes {
            out = out.fact(
                "tooling holes",
                holes.bare,
                Provenance::Board {
                    file: layout.file.clone(),
                },
            );
        }
        vec![
            out.fix(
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
    use crate::testing::{design, fingerprints, fingerprints_with, report_with, with_project};
    use crate::{RunOptions, run_with};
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
    fn quiet_with_a_plan() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-9.panel", "planned").unwrap();
        let found = fingerprints_with(&super::Lay9, SCHEMATIC, &opts);
        assert!(found.is_empty(), "{found:?}");
    }

    // The same board with a strip that two edges keep free, which leaves the missing holes
    #[test]
    fn free_edges_and_no_holes() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-9.strip", "1").unwrap();
        let report = report_with(&super::Lay9, SCHEMATIC, &opts);
        assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
        let message = &report.findings[0].message;
        assert!(message.starts_with("no unplated hole"), "{message}");
    }

    // A 50 by 40 mm board with R1 in the middle: H1 is an unplated hole of 1.5 mm, H2 a plated one of 3.2 mm, and the
    // pegs of J1 are two unplated holes in a footprint with pads. H3 is an unplated hole of 1.1 mm.
    const HOLES: &str = "lay-9_one_tooling_hole";

    #[test]
    fn one_hole_that_serves() {
        let mut opts = with_project(HOLES);
        opts.config.set_text("LAY-9.tooling_hole", "1.2").unwrap();
        let report = report_with(&super::Lay9, HOLES, &opts);
        assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
        let message = &report.findings[0].message;
        assert!(message.starts_with("only one unplated hole"), "{message}");
        assert!(message.contains("plated mounting holes"), "{message}");
        // With the default H3 is the second
        opts.config.set_text("LAY-9.tooling_hole", "1").unwrap();
        let found = fingerprints_with(&super::Lay9, HOLES, &opts);
        assert!(found.is_empty(), "{found:?}");
    }

    fn circle(x: f64, y: f64, radius: i64) -> Shape {
        Shape {
            layer: erc_model::layer::kicad::layer("Edge.Cuts"),
            geom: Geom::Circle {
                center: pt_mm(x, y),
                radius,
            },
            width: 100_000,
            filled: false,
        }
    }

    #[test]
    fn a_hole_drawn_on_the_outline_layer_serves() {
        let mut opts = with_project(HOLES);
        opts.config.set_text("LAY-9.tooling_hole", "1.2").unwrap();
        let mut board = design(HOLES);
        let layout = board.boards[0].layout.as_mut().unwrap();
        let (low, high) = super::outline_box(layout).unwrap();
        let middle = [low.x.midpoint(high.x), low.y.midpoint(high.y)].map(|v| v as f64 / 1e6);
        layout
            .graphics
            .push(circle(middle[0], middle[1], 1_500_000));
        let report = run_with(&[&super::Lay9], &board, &opts).unwrap();
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }

    #[test]
    fn the_edge_of_a_round_board_is_no_hole() {
        let layout = Layout {
            graphics: vec![
                circle(20.0, 20.0, 15_000_000),
                circle(12.0, 20.0, 1_500_000),
            ],
            ..Layout::default()
        };
        assert_eq!(super::drawn_holes(&layout, 1e6), [pt_mm(12.0, 20.0)]);
    }

    #[test]
    fn not_run_without_the_assembly_setting() {
        let report = report_with(&super::Lay9, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-9"));
    }
}
