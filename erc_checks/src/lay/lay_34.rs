//! `LAY-34` Open via in a solder pad

use super::lay_33::exposed_pads_of;
use crate::meta::*;
use crate::text::{designators, first_of};
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::copper::{Area, Copper, bbox, measured_copper, nearest, pad_copper};
use erc_analysis::board::{NM_PER_MM, distance};
use erc_model::layout::{
    BoardData, Depth, Footprint, LayerKind, LayerRole, Layout, Pad, PadId, Pt, Side, ViaCover,
};
use erc_model::{PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

pub struct Lay34;

static META: CheckMeta = CheckMeta {
    id: "LAY-34",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
        Need::Board(BoardData::Drills),
        Need::Board(BoardData::Paste),
    ],
    overlaps: &[],
    params: &[Param {
        name: "area",
        default: 4.0,
        unit: "mm²",
        doc: "pad area from which a pad has solder to spare for a via",
        choices: &[],
    }],
};

/// The largest hole of a footprint that is a via in one of its pads and not a hole for a lead, nm
const VIA_DRILL_MAX_NM: i64 = 500_000;

/// How many pads a message names
const NAMED_MAX: usize = 6;

/// A plated hole from one side of the board to the other
struct Hole<'l> {
    at: Pt,
    /// nm
    drill: i64,
    /// The diameter of its ring, nm
    size: i64,
    net: Option<&'l str>,
    cover: ViaCover,
}

/// The holes that solder could run down: the vias through the whole board, and the small plated holes that
/// footprints bring, whose filling no file states. A blind via ends on copper and holds little.
fn holes(layout: &Layout) -> Vec<Hole<'_>> {
    let [top, bottom] = [Depth::TOP, Depth::BOTTOM].map(LayerRole::Copper);
    let vias = layout
        .vias
        .iter()
        .filter(|v| v.on(top) && v.on(bottom))
        .map(|v| Hole {
            at: v.at,
            drill: v.drill,
            size: v.size,
            net: v.net_name.as_deref(),
            cover: layout.cover_of(v),
        });
    let brought = layout.pads.iter().filter_map(|p| {
        let drill = p.drill.filter(|_| p.kind == "thru_hole")?;
        let drill = drill.x.max(drill.y);
        (drill <= VIA_DRILL_MAX_NM).then(|| Hole {
            at: p.at,
            drill,
            size: p.size.x.min(p.size.y),
            net: p.net_name.as_deref(),
            cover: ViaCover::default(),
        })
    });
    vias.chain(brought).collect()
}

/// Whether solder can run down a hole; `None` where the source does not say how it is closed
fn is_open(cover: &ViaCover) -> Option<bool> {
    let closed = [cover.filled, cover.capped, cover.plugged];
    if closed.contains(&Some(true)) {
        return Some(false);
    }
    cover.filled.map(|filled| !filled)
}

/// Where a hole is, seen from a solder pad
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// In the pad, or cut by its edge
    Inside,
    /// Beside it, with no solder mask between the two
    Beside,
}

/// A solder pad and what the board lays around it
struct Target<'l> {
    id: PadId,
    pad: &'l Pad,
    side: Side,
    copper: Vec<Copper>,
    bbox: Rect,
    /// How far the opening in the solder mask goes past the copper, nm; `None` where the file states no mask
    opening: Option<i64>,
}

/// The mask settings of the board, nm
struct Mask {
    /// How far an opening goes past the copper, where the pad and its footprint set nothing
    margin: i64,
    /// Strips of mask narrower than this are left out
    strip_min: i64,
}

impl Mask {
    fn of(layout: &Layout) -> Mask {
        let get = |key: &str| {
            let set = layout.setup.iter().find(|(k, _)| k == key);
            let mm = set.and_then(|(_, v)| v.parse::<f64>().ok()).unwrap_or(0.0);
            (mm * NM_PER_MM).round() as i64
        };
        Mask {
            margin: get("pad_to_mask_clearance"),
            strip_min: get("solder_mask_min_width"),
        }
    }
}

impl Target<'_> {
    /// Where the hole is, when solder of the pad gets to it
    fn place_of(&self, hole: &Hole, mask: &Mask) -> Option<Place> {
        let reach = hole.size / 2 + self.opening.unwrap_or(0) + mask.margin + mask.strip_min;
        if !self.bbox.grown(reach.max(hole.drill / 2)).contains(hole.at) {
            return None;
        }
        let away = nearest(&[Copper::point(hole.at)], &self.copper)?.gap;
        if away < hole.drill as f64 / 2.0 {
            return Some(Place::Inside);
        }
        let tented = match self.side {
            Side::Front => hole.cover.tented_front,
            Side::Back => hole.cover.tented_back,
        };
        // The opening over a via that is not tented grows like that of a pad
        let strip = away - (hole.size / 2 + mask.margin + self.opening?) as f64;
        (tented == Some(false) && strip <= mask.strip_min as f64).then_some(Place::Beside)
    }
}

/// The area of a pad's copper, mm². Of a custom shape it is the sum of its pieces, what they share counted twice;
/// `None` where one of them is not known.
fn area(pad: &Pad) -> Option<f64> {
    if pad.shape != "custom" {
        return Some(pad.size.x as f64 * pad.size.y as f64 / NM_PER_MM.powi(2));
    }
    let covers = |piece: &Copper| {
        let radius = piece.radius as f64 / NM_PER_MM;
        let edges = piece.points.windows(2).map(|p| distance(p[0], p[1]));
        let ends = piece.points.last().zip(piece.points.first());
        let closing = ends.filter(|_| piece.closed).map(|(a, b)| distance(*a, *b));
        let line = edges.chain(closing).sum::<f64>() / NM_PER_MM;
        let inner = piece.closed.then(|| Area::new(piece.points.clone()));
        let inner = inner.flatten().map_or(0.0, |area| area.covers_mm2());
        // Copper on both sides of a line, on the outer side alone of a closed one
        let sides = if piece.closed { 1.0 } else { 2.0 };
        inner + sides * radius * line + PI * radius * radius
    };
    Some(measured_copper(pad)?.iter().map(covers).sum())
}

/// Whether a pad gets solder paste on a side: by its own opening, or by one that the footprint draws in it
fn gets_paste(layout: &Layout, f: &Footprint, pad: &Pad, side: Side) -> bool {
    pad.on_side(LayerKind::Paste, side)
        || f.pads.iter().map(|id| layout.pad(*id)).any(|p| {
            p.on_side(LayerKind::Paste, side)
                && !p.has(LayerKind::Copper)
                && nearest(&[Copper::point(p.at)], &pad_copper(pad)).is_some_and(|n| n.gap <= 0.0)
        })
}

/// The solder pads of a footprint that a via would take too much solder from: surface-mount pads with paste, smaller
/// than `area` mm², the exposed pads left out
fn targets<'l>(
    cx: &Ctx,
    layout: &'l Layout,
    f: &Footprint,
    part: PartId,
    mask: &Mask,
) -> Vec<Target<'l>> {
    let most = cx.param(&META, "area");
    let exposed = exposed_pads_of(cx, layout, part);
    let has_mask = layout.states.has(BoardData::Mask);
    let mut out = Vec::new();
    for id in f.pads.iter().copied().filter(|id| !exposed.contains(id)) {
        let pad = layout.pad(id);
        if pad.kind != "smd" || area(pad).is_none_or(|area| area >= most) {
            continue;
        }
        let side = Side::BOTH.into_iter().find(|side| {
            pad.on_side(LayerKind::Copper, *side) && gets_paste(layout, f, pad, *side)
        });
        let copper = pad_copper(pad);
        let (Some(side), Some(bbox)) = (side, bbox(&copper)) else {
            continue;
        };
        let own = pad.solder_mask_margin.or(f.settings.solder_mask_margin);
        out.push(Target {
            id,
            pad,
            side,
            copper,
            bbox,
            opening: (has_mask && pad.on_side(LayerKind::Mask, side))
                .then(|| own.unwrap_or(mask.margin)),
        });
    }
    out
}

/// The pads with a via of the parts on one kind of footprint, by whether the vias are known to be open
#[derive(Default)]
struct Group {
    parts: BTreeSet<PartId>,
    pads: BTreeSet<PadId>,
    inside: usize,
    beside: usize,
}

fn finding(cx: &Ctx, layout: &Layout, stated_open: bool, g: &Group) -> Finding {
    let names: Vec<String> = g
        .pads
        .iter()
        .map(|id| {
            let pad = layout.pad(*id);
            let f = layout.footprint(pad.footprint);
            format!("{}.{}", f.reference, pad.number)
        })
        .collect();
    let vias = |count: usize| {
        if count == 1 {
            "one via".to_owned()
        } else {
            format!("{count} vias")
        }
    };
    let pads = format!(
        "the solder {} {}",
        if g.pads.len() == 1 { "pad" } else { "pads" },
        first_of(&names, NAMED_MAX)
    );
    let what = match (g.inside, g.beside) {
        (inside, 0) => format!("{} in {pads}", vias(inside)),
        (0, beside) => format!(
            "{} beside {pads} with no solder mask in between",
            vias(beside)
        ),
        (inside, beside) => format!(
            "{} in and {} beside {pads}, with no solder mask in between",
            vias(inside),
            vias(beside)
        ),
    };
    let b = cx.board();
    let pins = g.pads.iter().flat_map(|id| {
        let pad = layout.pad(*id);
        let part = layout.footprint(pad.footprint).part;
        part.into_iter()
            .flat_map(move |part| b.pins_by_number(part, &pad.number))
    });
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    let f = cx
        .finding(&META)
        .parts(g.parts.iter().copied())
        .related_pins(pins)
        .fact("pads with a via", names.join(", "), source.clone())
        .fact(
            "area",
            format!("pads smaller than {} mm²", cx.param(&META, "area")),
            cx.param_source(&META, "area"),
        );
    let start = format!("{}: {what}", designators(cx, g.parts.iter().copied()));
    if stated_open {
        return f
            .message(format!(
                "{start}; the board file states that nothing fills or plugs the hole, and the \
                 solder of the pad runs down it"
            ))
            .fact("via filling", "none", source)
            .fix(
                "move the via out of the pad with solder mask between them, or order it filled and capped \
                 (IPC-4761 type VII) and set that in the board file",
            )
            .build();
    }
    f.message(format!(
        "{start}; the board file does not say whether the hole is filled and capped"
    ))
    .fact("via filling", "not stated", source)
    .fix(format!(
        "check that the fab notes order the vias in pads filled and capped (IPC-4761 type VII); {}",
        BoardData::ViaFill.give()
    ))
    .candidate()
    .build()
}

impl Check for Lay34 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The holes through the whole board in a small solder pad of their own net, or beside one with no solder mask in
    /// between. Where the file states that the hole is not closed it is a finding, where it is silent a candidate. One
    /// for all parts on the same kind of footprint.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let mask = Mask::of(layout);
        // What is known to be closed takes no solder
        let holes: Vec<(Hole, bool)> = holes(layout)
            .into_iter()
            .filter_map(|h| match is_open(&h.cover) {
                Some(false) => None,
                open => Some((h, open.is_some())),
            })
            .collect();
        let mut groups: BTreeMap<(&str, bool), Group> = BTreeMap::new();
        for f in &layout.footprints {
            let Some(part) = f.part.filter(|p| cx.fitted(*p)) else {
                continue;
            };
            for target in targets(cx, layout, f, part, &mask) {
                let own = holes
                    .iter()
                    .filter(|(h, _)| h.net.is_some() && h.net == target.pad.net_name.as_deref());
                for (hole, stated) in own {
                    let Some(place) = target.place_of(hole, &mask) else {
                        continue;
                    };
                    let group = groups.entry((f.lib_id.as_str(), *stated)).or_default();
                    group.parts.insert(part);
                    group.pads.insert(target.id);
                    match place {
                        Place::Inside => group.inside += 1,
                        Place::Beside => group.beside += 1,
                    }
                }
            }
        }
        groups
            .iter()
            .map(|((_, stated), group)| finding(cx, layout, *stated, group))
            .collect()
    }
}

inventory::submit!(Registered(&Lay34));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{design, fingerprints, report_with};
    use crate::{RunOptions, run_with};
    use erc_model::layer::kicad;
    use erc_model::layout::{Geom, Shape};
    use erc_model::pt_mm;

    #[test]
    fn what_closes_a_hole() {
        let cover = |filled, capped, plugged| ViaCover {
            filled,
            capped,
            plugged,
            ..ViaCover::default()
        };
        assert_eq!(is_open(&cover(Some(false), Some(false), None)), Some(true));
        assert_eq!(is_open(&cover(Some(true), None, None)), Some(false));
        assert_eq!(is_open(&cover(Some(false), None, Some(true))), Some(false));
        assert_eq!(is_open(&cover(None, Some(true), None)), Some(false));
        assert_eq!(is_open(&cover(None, Some(false), None)), None);
        assert_eq!(is_open(&ViaCover::default()), None);
    }

    // C1 has an open via in its pad, C4 one beside it without solder mask in between: one finding. Right: C2 (filled
    // and capped), C3 (tented, beside the pad), C5 (not tented, with a strip of mask), the vias in the exposed pad of
    // U1 and those in the large pad of L1.
    #[test]
    fn open_vias_in_pads() {
        let sheet = "lay-34_vias_in_pads";
        assert_eq!(fingerprints(&Lay34, sheet), ["LAY-34:part C1|part C4"]);
        let report = report_with(&Lay34, sheet, &RunOptions::default());
        assert!(report.candidates.is_empty());
        let message = &report.findings[0].message;
        let said = "one via in and one via beside the solder pads C1.2 and C4.2, with no solder mask in between";
        assert!(message.contains(said), "{message}");
    }

    // The pad of C1 as a custom shape: an anchor of 0.5 mm and a polygon of 3 by 4 mm have solder to spare, one of 1 by
    // 1 mm has not.
    #[test]
    fn a_custom_pad_counts_by_its_copper() {
        let sheet = "lay-34_vias_in_pads";
        for (width, height, found) in [
            (3.0, 4.0, "LAY-34:part C4"),
            (1.0, 1.0, "LAY-34:part C1|part C4"),
        ] {
            let mut design = design(sheet);
            let layout = design.boards[0].layout.as_mut().unwrap();
            let c1 = layout.footprints.iter().find(|f| f.reference == "C1");
            let id = c1.unwrap().pads[1];
            let pad = &mut layout.pads[id.index()];
            assert_eq!(pad.number, "2");
            pad.shape = "custom".into();
            pad.size = pt_mm(0.5, 0.5);
            pad.primitives = vec![Shape {
                layer: kicad::layer("F.Cu"),
                geom: Geom::Poly(vec![
                    pt_mm(-0.25, -0.25),
                    pt_mm(width - 0.25, -0.25),
                    pt_mm(width - 0.25, height - 0.25),
                    pt_mm(-0.25, height - 0.25),
                ]),
                width: 0,
                filled: true,
            }];
            let covers = area(pad).unwrap();
            assert!((covers - (width * height + 0.25)).abs() < 1e-6, "{covers}");
            let report = run_with(&[&Lay34], &design, &RunOptions::default()).unwrap();
            let names: Vec<&str> = report
                .findings
                .iter()
                .map(|f| f.fingerprint_names())
                .collect();
            assert_eq!(names, [found]);
        }
    }

    // The file of KiCad 8 does not say how the via in the pad of C1 is closed: a candidate. C2 has its via outside.
    // No part of this sheet has pin data, and the check runs all the same.
    #[test]
    fn filling_not_stated() {
        let report = report_with(&Lay34, "lay-34_filling_not_stated", &RunOptions::default());
        assert!(report.findings.is_empty());
        let found: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(found, ["LAY-34:part C1"]);
    }
}
