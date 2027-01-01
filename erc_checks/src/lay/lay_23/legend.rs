//! What of the silk the fab cannot print well, and designators that stand beside another part

use super::{META, Opening, QUOTED_MAX, ROUNDING_NM, STEP_NM, board_file, depth, openings};
use crate::lay::NM_PER_MM;
use crate::lay::lay_6_marks::{fab_box, places, polyline};
use crate::text::first_of;
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::copper::{Copper, bbox, measured_copper};
use erc_model::footprint::rotate;
use erc_model::layout::{Footprint, LayerKind, Layout, Pt, Shape, Side, Via};
use erc_model::{Subject, natural_cmp};

/// By how much nearer another part must be than a designator's own, nm
const NEARER_NM: f64 = 250_000.0;

/// The silk shapes of the board and its footprints
fn silk_shapes(layout: &Layout) -> impl Iterator<Item = &Shape> {
    layout
        .graphics
        .iter()
        .chain(layout.footprints.iter().flat_map(|f| &f.graphics))
        .filter(|s| s.layer.kind() == LayerKind::Silk)
}

/// The silk lines and texts drawn thinner than the fab prints, one finding for the board. The edge of a filled area
/// has the area beside it, and a width the file does not state says nothing.
pub(super) fn thin(cx: &Ctx, layout: &Layout) -> Option<Finding> {
    let least = (cx.param(&META, "line_width") * NM_PER_MM).round() as i64;
    let is_thin = |width: i64| width > 0 && width < least - ROUNDING_NM;
    let lines: Vec<i64> = silk_shapes(layout)
        .filter(|s| !s.filled && is_thin(s.width))
        .map(|s| s.width)
        .collect();
    let texts: Vec<i64> = layout
        .texts
        .iter()
        .chain(layout.footprints.iter().flat_map(|f| &f.texts))
        .filter(|t| !t.hidden && !t.text.trim().is_empty() && t.layer.kind() == LayerKind::Silk)
        .filter_map(|t| t.stroke.filter(|w| is_thin(*w)))
        .collect();
    let thinnest = lines.iter().chain(&texts).copied().min()?;
    let count = |n: usize, one: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {one}s")),
    };
    let what: Vec<String> = [count(lines.len(), "line"), count(texts.len(), "text")]
        .into_iter()
        .flatten()
        .collect();
    let what = what.join(" and ");
    let (least, thinnest) = (cx.units().fine_len(least), cx.units().fine_len(thinnest));
    let owners = layout.footprints.iter().filter(|f| {
        let line = |s: &Shape| s.layer.kind() == LayerKind::Silk && !s.filled && is_thin(s.width);
        f.graphics.iter().any(line)
    });
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_parts(owners.filter_map(|f| f.part))
            .key("line width")
            .message(format!(
                "{what} on the silk drawn thinner than {least}, down to {thinnest}"
            ))
            .fact("thinnest line", &thinnest, board_file(layout))
            .fact("least width", &least, cx.param_source(&META, "line_width"))
            .input("drawn", &what)
            .input("thinnest line", &thinnest)
            .input("least width", &least)
            .fix("draw the silk as wide as the fab's minimum, or set line_width to what the fab prints")
            .build(),
    )
}

/// Whether the file says that the solder mask leaves the via open on this side
fn is_open(layout: &Layout, via: &Via, side: Side) -> bool {
    let cover = layout.cover_of(via);
    let tented = match side {
        Side::Front => cover.tented_front,
        Side::Back => cover.tented_back,
    };
    tented == Some(false) && via.layers.iter().any(|l| l.is(LayerKind::Copper, side))
}

/// The silk lines over vias that the mask leaves open, one finding for the board. A via in a pad is the pad's matter.
pub(super) fn on_vias(cx: &Ctx, layout: &Layout) -> Option<Finding> {
    let overlap = cx.param(&META, "overlap") * NM_PER_MM;
    let mut crossed: Vec<Pt> = Vec::new();
    for side in Side::BOTH {
        let open: Vec<&Via> = layout
            .vias
            .iter()
            .filter(|v| v.size > 0 && is_open(layout, v, side))
            .collect();
        if open.is_empty() {
            continue;
        }
        let pads: Vec<Opening> = openings(layout, side);
        let lines: Vec<(Vec<Pt>, Rect)> = silk_shapes(layout)
            .filter(|s| s.layer.is(LayerKind::Silk, side))
            .filter_map(|s| {
                let line = polyline(&s.geom);
                let around = Rect::around(line.iter().copied())?;
                Some((line, around))
            })
            .collect();
        for via in open {
            let ring = Copper {
                points: vec![via.at],
                radius: via.size / 2,
                closed: false,
            };
            let Some(around) = bbox(std::slice::from_ref(&ring)) else {
                continue;
            };
            let over = |line: &[Pt]| {
                let inside = places(line, STEP_NM)
                    .into_iter()
                    .filter(|p| depth(&ring, *p) >= 0.0);
                inside.count() as f64 * STEP_NM >= overlap
            };
            let hit = lines.iter().any(|(l, b)| b.touches(around) && over(l));
            if hit && !pads.iter().any(|p| p.holds(via.at)) {
                crossed.push(via.at);
            }
        }
    }
    crossed.sort_by_key(|p| (p.x, p.y));
    crossed.dedup();
    let vias = match crossed.len() {
        0 => return None,
        1 => "1 open via".to_owned(),
        n => format!("{n} open vias"),
    };
    let places: Vec<String> = crossed.iter().map(|p| cx.units().xy(p.x, p.y)).collect();
    let places = first_of(&places, QUOTED_MAX);
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .key("vias")
            .message(format!(
                "silk lines over {vias}: the line breaks at the hole, at {places}"
            ))
            .fact("vias", &places, board_file(layout))
            .input("vias", &places)
            .fix("move the silk or the via, or cover the via with solder mask")
            .build(),
    )
}

/// Where a part lies: the box around its fab outline and its pads, in the footprint's own frame
struct Area<'l> {
    footprint: &'l Footprint,
    area: Rect,
}

impl<'l> Area<'l> {
    fn of(layout: &Layout, f: &'l Footprint) -> Option<Area<'l>> {
        let pads = layout
            .pads_of(f)
            .filter_map(measured_copper)
            .flatten()
            .filter_map(|c| {
                let points = c.points.iter().map(|p| own_frame(f, *p));
                Some(Rect::around(points)?.grown(c.radius))
            });
        let area = pads.chain(fab_box(f)).reduce(|a, b| a.union(b))?;
        Some(Area { footprint: f, area })
    }

    /// How far a place of the board is from the part, nm; 0 on it
    fn distance(&self, p: Pt) -> f64 {
        let q = own_frame(self.footprint, p);
        let off = |v: i64, min: i64, max: i64| (min - v).max(v - max).max(0) as f64;
        off(q.x, self.area.min.x, self.area.max.x).hypot(off(q.y, self.area.min.y, self.area.max.y))
    }
}

fn own_frame(f: &Footprint, p: Pt) -> Pt {
    rotate(Pt::new(p.x - f.at.x, p.y - f.at.y), -f.rotation)
}

/// Where the designator of a footprint stands on its side's silk; the nearest one where there are several
fn designator_at(own: &Area) -> Option<Pt> {
    let f = own.footprint;
    f.texts
        .iter()
        .filter(|t| !t.hidden && t.layer.is(LayerKind::Silk, f.side))
        .filter(|t| t.text == "${REFERENCE}" || t.text == f.reference)
        .map(|t| t.at)
        .min_by(|a, b| own.distance(*a).total_cmp(&own.distance(*b)))
}

/// The designators whose anchor is nearer to another part than to their own, one candidate for the board. A part
/// that stands around the designator's own (a module, a shield) is no other part, and a designator on an open pad is
/// found as silk on pads.
pub(super) fn astray(cx: &Ctx, layout: &Layout) -> Option<Finding> {
    let areas: Vec<Area> = layout
        .footprints
        .iter()
        .filter(|f| f.part.is_some() && !f.attrs.board_only)
        .filter_map(|f| Area::of(layout, f))
        .collect();
    let pads = Side::BOTH.map(|side| (side, openings(layout, side)));
    let on_pad = |side: Side, at: Pt| {
        let mut there = pads.iter().filter(|(s, _)| *s == side);
        there.any(|(_, open)| open.iter().any(|o| o.holds(at)))
    };
    let mut found: Vec<(&Footprint, &Footprint)> = Vec::new();
    for (i, own) in areas.iter().enumerate() {
        let Some(at) = designator_at(own) else {
            continue;
        };
        let limit = own.distance(at) - NEARER_NM;
        if limit <= 0.0 || on_pad(own.footprint.side, at) {
            continue;
        }
        let nearest = areas
            .iter()
            .enumerate()
            .filter(|(j, o)| *j != i && o.footprint.side == own.footprint.side)
            .map(|(_, o)| (o.distance(at), o))
            .filter(|(d, o)| *d < limit && o.distance(own.footprint.at) > 0.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, other)) = nearest {
            found.push((own.footprint, other.footprint));
        }
    }
    if found.is_empty() {
        return None;
    }
    found.sort_by(|a, b| natural_cmp(&a.0.reference, &b.0.reference));
    let named: Vec<String> = found
        .iter()
        .map(|(f, other)| format!("{} (beside {})", f.reference, other.reference))
        .collect();
    let listed = first_of(&named, QUOTED_MAX * 2);
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_parts(found.iter().flat_map(|(f, o)| [f.part, o.part]).flatten())
            .key("designators")
            .message(format!(
                "designators nearer to another part than to their own: {listed}"
            ))
            .fact("designators", &listed, board_file(layout))
            .input("designators", named.join(", "))
            .fix("move each designator beside its own part")
            .candidate()
            .build(),
    )
}
