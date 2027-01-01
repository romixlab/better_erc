//! `LAY-8` No fiducials on a machine-assembled board

use super::bodies::body;
use super::{NM_PER_MM, distance, side_name};
use crate::meta::*;
use crate::package_pins::PackagePins;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::board::body::file_source;
use erc_analysis::package::{Mount, Package};
use erc_model::layout::{BoardData, Footprint, LayerKind, Layout, Pad, Pt, Side};
use erc_model::{PartClass, PartId, Subject};

pub struct Lay8;

pub(super) static META: CheckMeta = CheckMeta {
    id: "LAY-8",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Positions),
        Need::Project("LAY-8.assembly"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "assembly",
            default: 0.0,
            unit: "",
            doc: "how the board is assembled: hand, or machine (pick and place), which needs fiducials",
            choices: &["hand", "machine"],
        },
        Param {
            name: "global",
            default: 3.0,
            unit: "",
            doc: "global fiducials wanted on each side with SMD parts; 0 where the panel rails carry them",
            choices: &[],
        },
        Param {
            name: "fine_pitch",
            default: 0.5,
            unit: "mm",
            doc: "pad pitch at and below which a part needs a local fiducial",
            choices: &[],
        },
        Param {
            name: "fine_pitch_pads",
            default: 8.0,
            unit: "",
            doc: "SMD pads from which a part counts as a fine-pitch part (a 01005 resistor is none)",
            choices: &[],
        },
        Param {
            name: "local_reach",
            default: 10.0,
            unit: "mm",
            doc: "how far a fiducial may be from the nearest pad of a fine-pitch part to serve it",
            choices: &[],
        },
    ],
};

/// The rounding of two rotated pad positions, nm: a 0.5 mm pitch must not read as 0.500001 mm
const PITCH_ROUNDING_NM: f64 = 1_000.0;

/// A fiducial mark on one side of the board
struct Fiducial {
    at: Pt,
    side: Side,
    local: bool,
}

fn pads<'l>(layout: &'l Layout, f: &'l Footprint) -> impl Iterator<Item = &'l Pad> {
    f.pads.iter().map(move |id| layout.pad(*id))
}

fn is_fiducial(cx: &Ctx, layout: &Layout, f: &Footprint) -> bool {
    f.part
        .is_some_and(|p| cx.classes().get(p) == PartClass::Fiducial)
        || f.lib_id.to_lowercase().contains("fiducial")
        || pads(layout, f).any(|p| {
            p.property
                .as_deref()
                .is_some_and(|v| v.starts_with("pad_prop_fiducial"))
        })
}

/// The fiducials by the part's class, the footprint's name or KiCad's fabrication property, once per side their
/// copper is on
fn fiducials(cx: &Ctx, layout: &Layout) -> Vec<Fiducial> {
    let mut out = Vec::new();
    for f in layout
        .footprints
        .iter()
        .filter(|f| is_fiducial(cx, layout, f))
    {
        let local = pads(layout, f).any(|p| p.property.as_deref() == Some("pad_prop_fiducial_loc"))
            || f.lib_id.to_lowercase().contains("local");
        for side in Side::BOTH {
            let on_side = if layout.states.has(BoardData::Pads) {
                pads(layout, f).any(|p| p.on_side(LayerKind::Copper, side))
            } else {
                f.side == side
            };
            if on_side {
                out.push(Fiducial {
                    at: f.at,
                    side,
                    local,
                });
            }
        }
    }
    out
}

/// How a part is soldered by its package, for a file that states no pads; `None` for a name that does not tell
fn mount(cx: &Ctx, part: PartId) -> Option<Mount> {
    Package::of(cx.board(), part)?.mount
}

/// The parts a machine places: fitted, with SMD pads, in the position files, and more than a copper feature. A file
/// without pads is a placement file, which may list through-hole parts too: those known to be so are left out.
pub(super) fn placed<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<(PartId, &'l Footprint)> {
    let b = cx.board();
    layout
        .footprints
        .iter()
        .filter_map(|f| Some((f.part?, f)))
        .filter(|(p, f)| {
            b.is_component(*p)
                && cx.fitted(*p)
                && !f.attrs.exclude_from_pos_files
                && !is_fiducial(cx, layout, f)
                && !matches!(
                    cx.classes().get(*p),
                    PartClass::TestPoint
                        | PartClass::NetTie
                        | PartClass::Jumper
                        | PartClass::MountingHole
                )
                && if layout.states.has(BoardData::Pads) {
                    pads(layout, f).any(|p| p.kind == "smd" && p.on_side(LayerKind::Copper, f.side))
                } else {
                    mount(cx, *p) != Some(Mount::Tht)
                }
        })
        .collect()
}

/// The smallest distance between two differently numbered pads, and whether the footprint is a BGA by name; `None` for a part with fewer than `count` SMD pads
fn pitch(layout: &Layout, f: &Footprint, count: usize) -> Option<Fine> {
    if !layout.states.has(BoardData::Pads) {
        return pitch_by_name(f, count);
    }
    let pins: Vec<&Pad> = pads(layout, f)
        .filter(|p| p.kind == "smd" && !p.number.is_empty() && p.on_side(LayerKind::Copper, f.side))
        .collect();
    if pins.len() < count {
        return None;
    }
    let smallest = pins
        .iter()
        .enumerate()
        .flat_map(|(i, a)| pins[i + 1..].iter().map(move |b| (*a, *b)))
        .filter(|(a, b)| a.number != b.number)
        .map(|(a, b)| distance(a.at, b.at))
        .min_by(f64::total_cmp)?;
    Some(Fine {
        pitch: smallest,
        bga: f.lib_id.to_uppercase().contains("BGA"),
    })
}

/// What makes a part need a fiducial of its own
struct Fine {
    /// The distance between two neighbouring pads, nm
    pitch: f64,
    bga: bool,
}

/// The pitch that a package name states, for a file without pads: `QFN-56-1EP_7x7mm_P0.4mm`. `None` for a name that
/// states no pitch or count, and for fewer than `count` leads
fn pitch_by_name(f: &Footprint, count: usize) -> Option<Fine> {
    let bga = f.lib_id.to_uppercase().contains("BGA");
    let pitch = Package::from_footprint(&f.lib_id)?.pitch_mm()? * NM_PER_MM;
    let enough = || {
        let pins = PackagePins::of_footprint(&f.lib_id);
        pins.is_some_and(|p| p.leads as usize >= count)
    };
    (bga || enough()).then_some(Fine { pitch, bga })
}

/// Whether a fiducial of its side is within `reach` nm of the part's pads; `None` where the file states no pads and
/// the body is not known well enough to rule it out
fn served(
    cx: &Ctx,
    layout: &Layout,
    (part, f): (PartId, &Footprint),
    marks: &[Fiducial],
    reach: f64,
) -> Option<bool> {
    let mut near = marks.iter().filter(|m| m.side == f.side).peekable();
    if layout.states.has(BoardData::Pads) {
        return Some(near.any(|m| pads(layout, f).any(|p| distance(p.at, m.at) <= reach)));
    }
    if near.peek().is_none() {
        return Some(false);
    }
    let body = body(cx, layout, part, f)?;
    near.all(|m| body.clear_of(m.at) > reach).then_some(false)
}

/// The finding for sides with SMD parts and fewer than the wanted global fiducials. Without pads a side counts only for
/// a part whose package is known to be SMD.
fn too_few(
    cx: &Ctx,
    layout: &Layout,
    placed: &[(PartId, &Footprint)],
    marks: &[Fiducial],
) -> Option<Finding> {
    let want = cx.param(&META, "global").max(0.0) as usize;
    let is_smd =
        |part: PartId| layout.states.has(BoardData::Pads) || mount(cx, part) == Some(Mount::Smd);
    let short: Vec<String> = Side::BOTH
        .into_iter()
        .filter(|side| placed.iter().any(|(p, f)| f.side == *side && is_smd(*p)))
        .filter_map(|side| {
            let have = marks.iter().filter(|m| m.side == side && !m.local).count();
            (have < want).then(|| format!("{have} on the {}", side_name(side)))
        })
        .collect();
    if short.is_empty() {
        return None;
    }
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .message(format!(
                "too few global fiducials for machine assembly: {}; {want} wanted on each side with SMD parts",
                and_list(&short)
            ))
            .fact("assembly", "machine", cx.param_source(&META, "assembly"))
            .fix(
                "three global fiducials per side in an asymmetric pattern, 1 mm copper with a mask opening \
                 around them; with fiducials on the panel rails agreed with the assembler, set global = 0",
            )
            .build(),
    )
}

impl Check for Lay8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board the project marks as machine assembled: a side with SMD parts and fewer than `global` global
    /// fiducials, and, one level lower, each fine-pitch part (connectors left out) with no fiducial on its side
    /// within `local_reach` of its pads. A placement file that lists no fiducial says nothing about them, as many
    /// leave them out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        if cx.choice(&META, "assembly") != "machine" {
            return Vec::new();
        }
        let u = cx.units();
        let marks = fiducials(cx, layout);
        if !layout.states.has(BoardData::Pads) && marks.is_empty() {
            cx.note(format!(
                "LAY-8: {} lists no fiducials, and a placement file may leave them out: import the board itself to \
                 check them",
                layout.file
            ));
            return Vec::new();
        }
        let placed = placed(cx, layout);
        let mut out: Vec<Finding> = too_few(cx, layout, &placed, &marks).into_iter().collect();
        let fine = cx.param(&META, "fine_pitch") * NM_PER_MM + PITCH_ROUNDING_NM;
        let count = cx.param(&META, "fine_pitch_pads").max(2.0) as usize;
        let reach = cx.param(&META, "local_reach") * NM_PER_MM;
        for (part, f) in placed {
            if cx.classes().get(part).is_connector() {
                continue;
            }
            let Some(Fine { pitch, bga }) = pitch(layout, f, count) else {
                continue;
            };
            if (pitch > fine && !bga) || served(cx, layout, (part, f), &marks, reach) != Some(false)
            {
                continue;
            }
            let pitch = u.len(pitch.round() as i64);
            out.push(
                cx.finding(&META)
                    .part(part)
                    .severity(Severity::Suggestion)
                    .message(format!(
                        "{} has a pad pitch of {pitch} and no fiducial within {} on its side",
                        b.part(part).designator,
                        u.len(reach.round() as i64)
                    ))
                    .fact("pitch", pitch, file_source(layout))
                    .fix("two local fiducials at opposite corners of the part")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lay8));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, report_with};

    // Top: two global fiducials, three wanted. Bottom: R1 and three global fiducials (right). U1: 0.4 mm pitch, no
    // fiducial near. U2: the same with a local fiducial beside it (right). U3: 1.27 mm pitch (right).
    const SCHEMATIC: &str = "lay-8_fiducials";

    #[test]
    fn missing_fiducials() {
        let found = fingerprints(&super::Lay8, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-8:board lay-8_fiducials", "LAY-8:part U1"],
            "{found:?}"
        );
    }

    #[test]
    fn not_run_without_the_assembly_setting() {
        let report = report_with(&super::Lay8, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-8"));
    }
}
