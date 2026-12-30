//! `TEST-7` Test point too small or too close for its probe

use super::test_points;
use crate::lay::copper::pads_gap;
use crate::libraries::{ModelFile, READ};
use crate::meta::*;
use crate::model3d::{Extents, board_placement};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, Layout, Pad, Side};
use erc_model::{PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Test7;

static META: CheckMeta = CheckMeta {
    id: "TEST-7",
    category: "TEST",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[
        Param {
            name: "probe",
            default: 0.0,
            unit: "",
            doc: "what the test points are for: a probe held by hand, or the spring needles of a fixture",
            choices: &["hand", "fixture"],
        },
        Param {
            name: "hand_pad",
            default: 0.5,
            unit: "mm",
            doc: "the narrowest pad a hand probe stays on",
            choices: &[],
        },
        Param {
            name: "hand_gap",
            default: 0.3,
            unit: "mm",
            doc: "the smallest gap between the pads of two test points that the tip of a hand probe does not bridge",
            choices: &[],
        },
        Param {
            name: "fixture_pad",
            default: 0.9,
            unit: "mm",
            doc: "the narrowest pad a fixture needle hits",
            choices: &[],
        },
        Param {
            name: "fixture_spacing",
            default: 2.54,
            unit: "mm",
            doc: "the smallest distance between the centres of two test points with a needle each",
            choices: &[],
        },
        Param {
            name: "tall_part",
            default: 5.0,
            unit: "mm",
            doc: "a part that stands higher than this off the board is in the way of a fixture's needles",
            choices: &[],
        },
        Param {
            name: "tall_gap",
            default: 2.54,
            unit: "mm",
            doc: "the smallest distance from the centre of a test point to a tall part beside it",
            choices: &[],
        },
        READ,
    ],
};

/// Nanometres per millimetre
const NM_PER_MM: f64 = 1e6;

/// The rounding of positions, nm: a 2.54 mm grid must not read as 2.539999 mm
const ROUNDING_NM: f64 = 1_000.0;

/// A pad of a test point
struct Point<'l> {
    part: PartId,
    pad: &'l Pad,
}

/// The pads of the test points on the board that a probe can go to
fn points<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<Point<'l>> {
    let parts: BTreeSet<PartId> = test_points(cx).into_iter().collect();
    layout
        .footprints
        .iter()
        .filter_map(|f| Some((f.part.filter(|p| parts.contains(p))?, f)))
        .flat_map(|(part, f)| {
            f.pads.iter().map(move |id| Point {
                part,
                pad: layout.pad(*id),
            })
        })
        .filter(|p| p.pad.kind != "np_thru_hole" && p.pad.layers.iter().any(|l| l.ends_with(".Cu")))
        .collect()
}

/// Whether the copper of two pads is on a side both can be probed from
fn share_side(a: &Pad, b: &Pad) -> bool {
    let on = |pad: &Pad, side: &str| {
        pad.layers
            .iter()
            .any(|l| l == side || l == "*.Cu" || l == "F&B.Cu")
    };
    ["F.Cu", "B.Cu"]
        .iter()
        .any(|side| on(a, side) && on(b, side))
}

/// The limits for the probe the project names
struct Limits {
    probe: &'static str,
    pad: &'static str,
    spacing: &'static str,
}

fn limits(cx: &Ctx) -> Limits {
    let probe = cx.choice(&META, "probe");
    let (pad, spacing) = if probe == "fixture" {
        ("fixture_pad", "fixture_spacing")
    } else {
        ("hand_pad", "hand_gap")
    };
    Limits {
        probe,
        pad,
        spacing,
    }
}

/// How far two test points are apart as the probe sees it, nm: the needles by their centres, a hand probe by the gap
fn apart(limits: &Limits, a: &Pad, b: &Pad) -> f64 {
    if limits.probe == "fixture" {
        ((a.at.x - b.at.x) as f64).hypot((a.at.y - b.at.y) as f64)
    } else {
        pads_gap(a, b)
    }
}

/// Test points too close to each other, as a group: each is too close to another one of it
struct Group {
    parts: BTreeSet<PartId>,
    /// The smallest distance in the group, nm
    nearest: f64,
}

fn groups(limits: &Limits, points: &[Point], min: f64) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for (i, a) in points.iter().enumerate() {
        for b in &points[i + 1..] {
            let one_net = a.pad.net_name.is_some() && a.pad.net_name == b.pad.net_name;
            if a.part == b.part || one_net || !share_side(a.pad, b.pad) {
                continue;
            }
            let distance = apart(limits, a.pad, b.pad);
            if distance >= min - ROUNDING_NM {
                continue;
            }
            let mut group = Group {
                parts: BTreeSet::from([a.part, b.part]),
                nearest: distance,
            };
            for other in std::mem::take(&mut out) {
                if other.parts.is_disjoint(&group.parts) {
                    out.push(other);
                } else {
                    group.parts.extend(other.parts);
                    group.nearest = group.nearest.min(other.nearest);
                }
            }
            out.push(group);
        }
    }
    out
}

/// What is wrong with some test points
struct Fault {
    parts: BTreeSet<PartId>,
    message: String,
    /// What was measured on the board, by name
    measured: (&'static str, String),
    /// The setting it is held against
    limit: Option<&'static str>,
    fix: &'static str,
}

fn finding(cx: &Ctx, layout: &Layout, limits: &Limits, fault: Fault) -> Finding {
    let (name, value) = fault.measured;
    let mut f = cx
        .finding(&META)
        .parts(fault.parts)
        .key(name)
        .message(fault.message)
        .fact(
            name,
            value,
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact("probe", limits.probe, cx.param_source(&META, "probe"));
    if let Some(limit) = fault.limit {
        f = f.fact(
            limit,
            cx.units().len(nm(cx, limit)),
            cx.param_source(&META, limit),
        );
    }
    f.fix(fault.fix).build()
}

/// A length setting, nm
fn nm(cx: &Ctx, name: &str) -> i64 {
    (cx.param(&META, name) * NM_PER_MM).round() as i64
}

/// The test points narrower than the probe needs, one fault for each width
fn narrow(cx: &Ctx, limits: &Limits, points: &[Point]) -> Vec<Fault> {
    let u = cx.units();
    let min = nm(cx, limits.pad);
    let mut by_width: BTreeMap<i64, BTreeSet<PartId>> = BTreeMap::new();
    for p in points {
        let width = p.pad.size.x.min(p.pad.size.y);
        if width < min {
            by_width.entry(width).or_default().insert(p.part);
        }
    }
    by_width
        .into_iter()
        .map(|(width, parts)| Fault {
            message: format!(
                "the pad of {} is {} wide, less than the {} a {} probe needs",
                designators(cx, parts.iter().copied()),
                u.len(width),
                u.num(min),
                limits.probe
            ),
            parts,
            measured: ("width", u.len(width)),
            limit: Some(limits.pad),
            fix: "a wider test pad: 1 mm suits hand probes and most fixtures",
        })
        .collect()
}

/// The groups of test points too close together
fn close(cx: &Ctx, limits: &Limits, points: &[Point]) -> Vec<Fault> {
    let u = cx.units();
    let min = nm(cx, limits.spacing);
    groups(limits, points, min as f64)
        .into_iter()
        .map(|g| {
            let nearest = g.nearest.round() as i64;
            let (how, fix) = if limits.probe == "fixture" {
                (
                    "from centre to centre",
                    "move the test points apart, or agree on finer needles with the maker of the fixture",
                )
            } else {
                (
                    "between their pads",
                    "move the test points apart, so that the tip of a probe does not short them",
                )
            };
            Fault {
                message: format!(
                    "{} are too close together: as little as {} {how}, less than {}",
                    designators(cx, g.parts.iter().copied()),
                    u.len(nearest),
                    u.num(min)
                ),
                parts: g.parts,
                measured: ("nearest", u.len(nearest)),
                limit: Some(limits.spacing),
                fix,
            }
        })
        .collect()
}

/// The only side a pad has copper on; `None` for a pad that can be probed from both
fn only_side(pad: &Pad) -> Option<Side> {
    let on = |side: &str| {
        pad.layers
            .iter()
            .any(|l| l == side || l == "*.Cu" || l == "F&B.Cu")
    };
    match (on("F.Cu"), on("B.Cu")) {
        (true, false) => Some(Side::Front),
        (false, true) => Some(Side::Back),
        _ => None,
    }
}

/// How far the centre of a pad is from the box around the 3D model of a footprint, nm; 0 under it
fn from_body(footprint: &Footprint, body: &Extents, pad: &Pad) -> f64 {
    let at = [
        pad.at.x as f64 / NM_PER_MM,
        -(pad.at.y as f64) / NM_PER_MM,
        0.0,
    ];
    let [x, y, _] = board_placement(footprint, 0.0).inverse().apply_point(at);
    let outside = |v: f64, min: f64, max: f64| (min - v).max(v - max).max(0.0);
    let gap = outside(x, body.min[0], body.max[0]).hypot(outside(y, body.min[1], body.max[1]));
    gap * NM_PER_MM
}

/// For each part higher than `tall_part`, the test points on its side closer to it than `tall_gap`. The heights are
/// those of the 3D models: without them nothing is known, and nothing said.
fn beside_tall(cx: &Ctx, layout: &Layout, points: &[Point]) -> Vec<Fault> {
    let u = cx.units();
    let (tall, min) = (cx.param(&META, "tall_part"), nm(cx, "tall_gap"));
    let mut out = Vec::new();
    for (footprint, models) in layout.footprints.iter().zip(cx.footprint_models()) {
        let Some(part) = footprint.part.filter(|p| cx.fitted(*p)) else {
            continue;
        };
        let bodies: Vec<&Extents> = models
            .models
            .iter()
            .filter_map(|m| match &m.file {
                ModelFile::Placed { extents, .. } => extents.as_ref(),
                _ => None,
            })
            .filter(|e| e.height > tall)
            .collect();
        let gap = |pad: &Pad| {
            bodies
                .iter()
                .map(|e| from_body(footprint, e, pad))
                .min_by(f64::total_cmp)
        };
        let near: Vec<(PartId, f64)> = points
            .iter()
            .filter(|p| p.part != part && only_side(p.pad) == Some(footprint.side))
            .filter_map(|p| Some((p.part, gap(p.pad)?)))
            .filter(|(_, d)| *d < min as f64 - ROUNDING_NM)
            .collect();
        let Some(nearest) = near.iter().map(|(_, d)| *d).min_by(f64::total_cmp) else {
            continue;
        };
        let nearest = nearest.round() as i64;
        let height = bodies.iter().map(|e| e.height).fold(0.0, f64::max);
        let beside: BTreeSet<PartId> = near.iter().map(|(p, _)| *p).collect();
        out.push(Fault {
            message: format!(
                "too little room for a needle beside {}, {} high: {} as near as {} to it, less than {}",
                cx.board().part(part).designator,
                u.len((height * NM_PER_MM).round() as i64),
                designators(cx, beside.iter().copied()),
                u.len(nearest),
                u.num(min)
            ),
            parts: beside.into_iter().chain([part]).collect(),
            measured: ("distance to the tall part", u.len(nearest)),
            limit: Some("tall_gap"),
            fix: "move the test point away from the tall part, or to the other side of the board",
        });
    }
    out
}

/// The test points with no pad free of solder mask
fn masked(cx: &Ctx, points: &[Point]) -> Option<Fault> {
    let open = |p: &&Point| p.pad.layers.iter().any(|l| l.ends_with(".Mask"));
    let bare: BTreeSet<PartId> = points.iter().filter(open).map(|p| p.part).collect();
    let parts: BTreeSet<PartId> = points
        .iter()
        .map(|p| p.part)
        .filter(|p| !bare.contains(p))
        .collect();
    (!parts.is_empty()).then(|| Fault {
        message: format!(
            "no opening in the solder mask over the pad of {}",
            designators(cx, parts.iter().copied())
        ),
        parts,
        measured: ("mask layers", "none on the pads".to_owned()),
        limit: None,
        fix: "add the mask layer of its side to the pad",
    })
}

impl Check for Test7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On the test points of the board file: pads under solder mask, pads narrower than the probe needs, and points
    /// of different nets too close together on one side. `probe` picks the limits: `hand_pad` and `hand_gap`, or
    /// `fixture_pad` and `fixture_spacing`. For a fixture, also points closer than `tall_gap` to a part higher than
    /// `tall_part` by its 3D model, where the model files are read.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let limits = limits(cx);
        let points = points(cx, layout);
        let mut faults = narrow(cx, &limits, &points);
        faults.extend(close(cx, &limits, &points));
        faults.extend(masked(cx, &points));
        if limits.probe == "fixture" {
            faults.extend(beside_tall(cx, layout, &points));
        }
        faults
            .into_iter()
            .map(|fault| finding(cx, layout, &limits, fault))
            .collect()
    }
}

inventory::submit!(Registered(&Test7));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with};

    const SCHEMATIC: &str = "test-7_small_and_close_points";

    // TP1 and TP2: 0.2 mm between their pads. TP3: a 0.4 mm pad. TP4: no mask opening. TP5 and TP6: 2 mm from centre
    // to centre, 1 mm between the pads. TP7 and TP8: 0.2 mm apart on one net (right). TP9 and TP10: over each other
    // on the two sides (right).
    #[test]
    fn hand_probes() {
        let found = fingerprints(&super::Test7, SCHEMATIC);
        assert_eq!(
            found,
            [
                "TEST-7:part TP1|part TP2",
                "TEST-7:part TP3",
                "TEST-7:part TP4"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn fixture_needles() {
        let mut opts = crate::RunOptions::default();
        opts.config.set_text("TEST-7.probe", "fixture").unwrap();
        let found = fingerprints_with(&super::Test7, SCHEMATIC, &opts);
        assert_eq!(
            found,
            [
                "TEST-7:part TP1|part TP2",
                "TEST-7:part TP3",
                "TEST-7:part TP4",
                "TEST-7:part TP5|part TP6"
            ],
            "{found:?}"
        );
    }

    // J1 is 8 mm high, J2 2 mm, J3 8 mm and turned by 90 degrees, J4 8 mm on the back. 1.5 mm beside the bodies: TP1
    // at J1, TP2 at J2 (right), TP5 on the other side than J4 (right). TP3 is 2 mm from J3, TP4 4 mm from J1 (right).
    #[test]
    fn tall_parts() {
        let found = fingerprints(&super::Test7, "test-7_tall_parts");
        assert_eq!(
            found,
            ["TEST-7:part J1|part TP1", "TEST-7:part J3|part TP3"],
            "{found:?}"
        );
    }

    #[test]
    fn heights_are_unknown_without_the_models() {
        let mut opts = crate::RunOptions::default();
        opts.config.set_text("TEST-7.probe", "fixture").unwrap();
        let found = fingerprints_with(&super::Test7, "test-7_tall_parts", &opts);
        assert!(found.is_empty(), "{found:?}");
    }
}
