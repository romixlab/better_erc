//! `LAY-38` Part bodies overlap or hang over a cutout

use super::lay_6_marks::{fab_box, fab_shapes};
use super::lay_38_over::{Over, heights, is_clear_above, is_meant, stands_over};
use super::{NM_PER_MM, side_name};
use crate::libraries::READ;
use crate::meta::*;
use crate::text::{and_list, first_of};
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::copper::{Groups, pad_outlines};
use erc_analysis::board::region::{self, Deep, Region};
use erc_model::footprint::rotate;
use erc_model::layout::{BoardData, Footprint, LayerKind, Layout, Pad, Pt, Side};
use erc_model::{PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay38;

static META: CheckMeta = CheckMeta {
    id: "LAY-38",
    category: "LAY",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Outline),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "overhang",
            default: 0.5,
            unit: "mm",
            doc: "how far a body may reach past its pads over the edge of the board or a cutout before it is listed",
            choices: &[],
        },
        Param {
            name: "spacing",
            default: 0.25,
            unit: "mm",
            doc: "the least distance between two bodies that the assembler places without trouble",
            choices: &[],
        },
        READ,
    ],
};

/// Two outlines that share less than this only touch, nm
const TOUCH_NM: f64 = 50_000.0;

/// The most pairs or parts a message names
const NAMED_MAX: usize = 6;

/// The body of a part on the board: the outline around its fab drawing, without one the box around that
pub(crate) fn body(f: &Footprint) -> Option<Region> {
    if let Some(outline) = Region::around_all(fab_shapes(f)) {
        return Some(outline);
    }
    let b = fab_box(f)?;
    let corners = [
        b.min,
        Pt::new(b.max.x, b.min.y),
        b.max,
        Pt::new(b.min.x, b.max.y),
    ];
    let on_board = |p: Pt| {
        let p = rotate(p, f.rotation);
        Pt::new(p.x + f.at.x, p.y + f.at.y)
    };
    Region::of_corners(corners.map(on_board).to_vec())
}

/// The fitted parts with a body of their own: a mounting hole, a test point, a net tie and what is kept out of the BOM
/// are drawn on the board
pub(super) fn with_body<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<(PartId, &'l Footprint)> {
    let b = cx.board();
    layout
        .footprints
        .iter()
        .filter(|f| !f.attrs.board_only && !f.attrs.exclude_from_bom)
        .filter_map(|f| Some((f.part?, f)))
        .filter(|(p, _)| {
            let class = cx.classes().get(*p);
            b.is_component(*p)
                && cx.fitted(*p)
                && !class.is_mechanical()
                && !matches!(class, PartClass::TestPoint | PartClass::NetTie)
        })
        .collect()
}

/// The outlines of the pads a part is soldered with on a side. On the side it does not stand on these are its leads; a
/// hole that shares its number with a pad on the other side is a via in that pad, which nothing stands on.
fn solder_pads(layout: &Layout, f: &Footprint, side: Side) -> Vec<Region> {
    let is_via = |hole: &Pad| {
        hole.number.is_empty()
            || layout
                .pads_of(f)
                .any(|p| p.kind == "smd" && p.number == hole.number)
    };
    layout
        .pads_of(f)
        .filter(|p| p.is_copper() && p.on_side(LayerKind::Copper, side))
        .filter(|p| match p.kind.as_str() {
            "smd" => side == f.side,
            "thru_hole" => !is_via(p),
            _ => false,
        })
        .flat_map(pad_outlines)
        .filter_map(Region::of_corners)
        .collect()
}

/// What a part takes up on a side
enum Space {
    Courtyard(Region),
    /// It has no closed courtyard there: its pads alone
    Pads(Vec<Region>),
}

/// A part with what it takes up on each side, in the order of [`Side::BOTH`]
struct Placed<'l> {
    part: PartId,
    f: &'l Footprint,
    spaces: [Space; 2],
    body: Option<Region>,
    over: Option<Over>,
    /// From where to where its 3D models reach above the board, mm
    heights: Option<(f64, f64)>,
}

impl<'l> Placed<'l> {
    fn of(cx: &Ctx, layout: &'l Layout, part: PartId, f: &'l Footprint) -> Placed<'l> {
        let space = |side| match region::courtyard(f, side) {
            Some(courtyard) => Space::Courtyard(courtyard),
            None => Space::Pads(solder_pads(layout, f, side)),
        };
        Placed {
            part,
            f,
            spaces: Side::BOTH.map(space),
            body: body(f),
            over: stands_over(cx, layout, part, f),
            heights: layout
                .footprints
                .iter()
                .position(|other| std::ptr::eq(other, f))
                .and_then(|i| heights(cx, i)),
        }
    }

    /// Its body, when it stands on this side
    fn body_on(&self, side: Side) -> Option<&Region> {
        self.body.as_ref().filter(|_| self.f.side == side)
    }
}

/// Whether two parts on a side may share a place: one is made to stand over the other, or ends below it by the 3D
/// models
fn may_share(cx: &Ctx, a: &Placed, b: &Placed) -> bool {
    a.f.side == b.f.side
        && (is_meant(cx, a.over, b.part)
            || is_meant(cx, b.over, a.part)
            || is_clear_above(a.heights, b.heights))
}

/// The deeper of two places
fn deeper(a: Option<Deep>, b: Option<Deep>) -> Option<Deep> {
    a.into_iter()
        .chain(b)
        .max_by(|a, b| a.depth.total_cmp(&b.depth))
}

/// How deep an area reaches into the nearest of some pads
fn on_pads(area: &Region, pads: &[Region]) -> Option<Deep> {
    pads.iter()
        .fold(None, |deep, pad| deeper(deep, area.shared(pad)))
}

/// The place two parts share on a side; two that only have pads there are for the copper checks
fn share_space(a: &Space, b: &Space) -> Option<Deep> {
    match (a, b) {
        (Space::Courtyard(a), Space::Courtyard(b)) => a.shared(b),
        (Space::Courtyard(area), Space::Pads(pads))
        | (Space::Pads(pads), Space::Courtyard(area)) => on_pads(area, pads),
        (Space::Pads(_), Space::Pads(_)) => None,
    }
    .filter(|d| d.depth > TOUCH_NM)
}

/// Whether two parts may be in each other's way on a side, the `n`th: their courtyards share area, or their bodies
/// where neither has a courtyard
fn is_close(a: &Placed, b: &Placed, n: usize, side: Side) -> bool {
    if let (Space::Pads(_), Space::Pads(_)) = (&a.spaces[n], &b.spaces[n]) {
        let bodies = a.body_on(side).zip(b.body_on(side));
        return bodies
            .and_then(|(a, b)| a.shared(b))
            .is_some_and(|d| d.depth > TOUCH_NM);
    }
    share_space(&a.spaces[n], &b.spaces[n]).is_some()
}

/// The place where the body of one of two parts lies on the body or the pads of the other, on a side. A part that may
/// stand over the other still has to have its pads free.
fn share_body(cx: &Ctx, layout: &Layout, a: &Placed, b: &Placed, side: Side) -> Option<Deep> {
    let (of_a, of_b) = (a.body_on(side), b.body_on(side));
    let onto =
        |body: Option<&Region>, other: &Placed| on_pads(body?, &solder_pads(layout, other.f, side));
    let found = if may_share(cx, a, b) {
        // The lower one is the one that is not made to stand over others
        match (a.over.is_some(), b.over.is_some()) {
            (true, false) => onto(of_b, a),
            (false, true) => onto(of_a, b),
            _ => None,
        }
    } else {
        let bodies = of_a.zip(of_b).and_then(|(a, b)| a.shared(b));
        deeper(bodies, deeper(onto(of_a, b), onto(of_b, a)))
    };
    found.filter(|d| d.depth > TOUCH_NM)
}

/// How far the bodies of two parts are apart on a side, nm; of a part that stands on the other side its leads count.
/// `None` where a body is not drawn.
fn apart(layout: &Layout, a: &Placed, b: &Placed, side: Side) -> Option<f64> {
    let to_leads = |body: &Region, other: &Placed| {
        solder_pads(layout, other.f, side)
            .iter()
            .map(|lead| body.apart(lead))
            .min_by(f64::total_cmp)
    };
    match (a.body_on(side), b.body_on(side)) {
        (Some(a), Some(b)) => Some(a.apart(b)),
        (Some(body), None) if b.f.side != side => to_leads(body, b),
        (None, Some(body)) if a.f.side != side => to_leads(body, a),
        _ => None,
    }
}

/// How two parts are in each other's way
#[derive(Clone, Copy)]
enum Clash {
    /// The body of one lies this deep on the other, nm
    Bodies(f64),
    /// Only the courtyards overlap; the bodies are this far apart, nm, where both are drawn
    Courtyards(Option<f64>),
}

/// Two parts in one place, by their position in the list
struct Pair {
    a: usize,
    b: usize,
    side: Side,
    clash: Clash,
}

/// The pairs of parts in each other's way, each once: on the side where their bodies meet, else on the first
fn pairs(cx: &Ctx, layout: &Layout, parts: &[Placed]) -> Vec<Pair> {
    let mut out = Vec::new();
    for (i, a) in parts.iter().enumerate() {
        for (j, b) in parts.iter().enumerate().skip(i + 1) {
            if a.part == b.part {
                continue;
            }
            let found = Side::BOTH.into_iter().enumerate().filter_map(|(n, side)| {
                if !is_close(a, b, n, side) {
                    return None;
                }
                let clash = match share_body(cx, layout, a, b, side) {
                    Some(deep) => Clash::Bodies(deep.depth),
                    None if may_share(cx, a, b) => return None,
                    None => Clash::Courtyards(apart(layout, a, b, side)),
                };
                Some(Pair {
                    a: i,
                    b: j,
                    side,
                    clash,
                })
            });
            out.extend(found.min_by_key(|p| matches!(p.clash, Clash::Courtyards(_))));
        }
    }
    out
}

fn board_file(layout: &Layout) -> Provenance {
    Provenance::Board {
        file: layout.file.clone(),
    }
}

/// `C4 and J1 (0.6 mm)`
fn measured(cx: &Ctx, name: &str, depth: f64) -> String {
    const HUNDREDTH_NM: f64 = 10_000.0;
    let depth = ((depth / HUNDREDTH_NM).round() * HUNDREDTH_NM) as i64;
    format!("{name} ({})", cx.units().len(depth))
}

/// The parts in each other's way: one finding for each group of parts whose bodies meet on a side, and one for each
/// side with all pairs of which only the courtyards overlap
fn overlapping(cx: &Ctx, layout: &Layout, parts: &[Placed]) -> Vec<Finding> {
    let pairs = pairs(cx, layout, parts);
    let mut out = Vec::new();
    for side in Side::BOTH {
        let on_side = || pairs.iter().filter(|p| p.side == side);
        let bodies: Vec<(&Pair, f64)> = on_side()
            .filter_map(|p| match p.clash {
                Clash::Bodies(depth) => Some((p, depth)),
                Clash::Courtyards(_) => None,
            })
            .collect();
        let mut groups = Groups::new(parts.len());
        for (pair, _) in &bodies {
            groups.join(pair.a, pair.b);
        }
        let mut by_group: BTreeMap<usize, Vec<(&Pair, f64)>> = BTreeMap::new();
        for (pair, depth) in bodies {
            let group = by_group.entry(groups.of(pair.a)).or_default();
            group.push((pair, depth));
        }
        out.extend(
            by_group
                .into_values()
                .map(|group| bodies_meet(cx, layout, parts, side, &group)),
        );
        let close: Vec<(&Pair, Option<f64>)> = on_side()
            .filter_map(|p| match p.clash {
                Clash::Courtyards(gap) => Some((p, gap)),
                Clash::Bodies(_) => None,
            })
            .collect();
        out.extend(courtyards_meet(cx, layout, parts, side, close));
    }
    out
}

/// `C4 and J1`, joined by this word
fn both(cx: &Ctx, parts: &[Placed], pair: &Pair, word: &str) -> String {
    let name = |i: usize| &cx.board().part(parts[i].part).designator;
    format!("{} {word} {}", name(pair.a), name(pair.b))
}

/// The parts of some pairs, each once
fn members<'p>(parts: &[Placed], pairs: impl Iterator<Item = &'p Pair>) -> BTreeSet<PartId> {
    pairs
        .flat_map(|p| [parts[p.a].part, parts[p.b].part])
        .collect()
}

fn bodies_meet(
    cx: &Ctx,
    layout: &Layout,
    parts: &[Placed],
    side: Side,
    pairs: &[(&Pair, f64)],
) -> Finding {
    let names: Vec<String> = pairs
        .iter()
        .map(|(p, depth)| measured(cx, &both(cx, parts, p, "and"), *depth))
        .collect();
    cx.finding(&META)
        .parts(members(parts, pairs.iter().map(|(p, _)| *p)))
        .key(side_name(side))
        .message(format!(
            "the body of one part lies on another part on the {}: {}",
            side_name(side),
            first_of(&names, NAMED_MAX)
        ))
        .fact("overlap", names.join(", "), board_file(layout))
        .input("overlap", names.join(", "))
        .fix("move one of the parts; for parts stacked on purpose, waive the finding")
        .build()
}

/// The pairs on a side of which only the courtyards overlap, the tightest first: a warning when two bodies are closer
/// than `spacing`, else a suggestion
fn courtyards_meet(
    cx: &Ctx,
    layout: &Layout,
    parts: &[Placed],
    side: Side,
    mut pairs: Vec<(&Pair, Option<f64>)>,
) -> Option<Finding> {
    /// A distance written as the limit is not below it, nm
    const ROUNDING_NM: f64 = 1_000.0;
    // Bodies that are not drawn come last: nothing is known of them
    pairs.sort_by(|a, b| {
        let gap = |gap: Option<f64>| gap.unwrap_or(f64::INFINITY);
        gap(a.1).total_cmp(&gap(b.1))
    });
    let (_, tightest) = pairs.first()?;
    let spacing = cx.param(&META, "spacing") * NM_PER_MM;
    let is_tight = tightest.is_some_and(|gap| gap < spacing - ROUNDING_NM);
    let limit = cx.units().len(spacing.round() as i64);
    let names: Vec<String> = pairs
        .iter()
        .map(|(p, gap)| match gap {
            Some(gap) => measured(cx, &both(cx, parts, p, "to"), *gap),
            None => format!("{} (body not drawn)", both(cx, parts, p, "to")),
        })
        .collect();
    let (severity, verdict) = if is_tight {
        let verdict = format!("the closest bodies have less than {limit} between them");
        (Severity::Warning, verdict)
    } else if tightest.is_some() {
        let verdict = format!("the drawn bodies have {limit} or more between them");
        (Severity::Suggestion, verdict)
    } else {
        let verdict = "how far the bodies are apart is not known".to_owned();
        (Severity::Suggestion, verdict)
    };
    Some(
        cx.finding(&META)
            .parts(members(parts, pairs.iter().map(|(p, _)| *p)))
            .key(side_name(side))
            .severity(severity)
            .message(format!(
                "courtyards overlap on the {}, with this distance between the bodies: {}; {verdict}",
                side_name(side),
                first_of(&names, NAMED_MAX)
            ))
            .fact("between the bodies", names.join(", "), board_file(layout))
            .fact("spacing", &limit, cx.param_source(&META, "spacing"))
            .input("between the bodies", names.join(", "))
            .input("spacing", &limit)
            .fix(
                "move the parts apart, or draw the courtyard smaller where the assembler can place them so close",
            )
            .build(),
    )
}

/// Whether a pad is made to be at the edge: a castellation, a contact finger, or a plated hole that the edge cuts
fn is_edge_pad(board: &Region, pad: &Pad) -> bool {
    let is_cut = pad
        .drill
        .is_some_and(|d| board.off_edge(pad.at) < d.x.max(d.y) as f64 / 2.0);
    pad.kind == "connect" || pad.property.as_deref() == Some("pad_prop_castellated") || is_cut
}

/// How far the soldered pads of a part reach over a cutout or past the edge, nm
fn pads_over(layout: &Layout, board: &Region, f: &Footprint) -> Option<f64> {
    layout
        .pads_of(f)
        .filter(|p| p.is_copper() && !is_edge_pad(board, p))
        .flat_map(pad_outlines)
        .filter_map(Region::of_corners)
        .flat_map(|pad| pad.outside(board))
        .map(|d| d.depth)
        .max_by(f64::total_cmp)
        .filter(|depth| *depth > TOUCH_NM)
}

/// The box between the outermost pads of a part, in its own frame. Along an axis on which the pads are in line it has
/// no end: where the body stands on two pads, its width is carried by them.
fn carried(layout: &Layout, f: &Footprint) -> Option<Rect> {
    const IN_LINE_NM: i64 = 100_000;
    const FAR_NM: i64 = 1_000_000_000;
    let pads = Rect::around(
        layout
            .pads_of(f)
            .filter(|p| p.is_copper())
            .map(|p| local(f, p.at)),
    )?;
    let along = |from: i64, to: i64| {
        if to - from <= IN_LINE_NM {
            (-FAR_NM, FAR_NM)
        } else {
            (from, to)
        }
    };
    let (x, y) = (along(pads.min.x, pads.max.x), along(pads.min.y, pads.max.y));
    Some(Rect::of(Pt::new(x.0, y.0), Pt::new(x.1, y.1)))
}

/// A point of the board in the footprint's own frame
fn local(f: &Footprint, p: Pt) -> Pt {
    rotate(Pt::new(p.x - f.at.x, p.y - f.at.y), -f.rotation)
}

/// How far the body of a part reaches over a cutout or past the edge where no pads stand around it, nm. Between its
/// pads a body may span a slot: an isolation slot under an optocoupler is meant to be there.
fn body_over(layout: &Layout, board: &Region, f: &Footprint) -> Option<f64> {
    let carried = carried(layout, f)?;
    body(f)?
        .outside(board)
        .into_iter()
        .filter(|d| !carried.contains(local(f, d.at)))
        .map(|d| d.depth)
        .max_by(f64::total_cmp)
}

/// Whether parts of this class are built to stand over the edge of a board
fn belongs_at_edge(class: PartClass) -> bool {
    class.is_connector() || class.is_switch() || class.is_led() || class == PartClass::Battery
}

/// The parts with pads past the edge or over a cutout, in one finding, and those whose body alone hangs over it, as a
/// candidate
fn over_edge(cx: &Ctx, layout: &Layout, board: &Region, parts: &[Placed]) -> Vec<Finding> {
    let limit = cx.param(&META, "overhang") * NM_PER_MM;
    let mut unsoldered: Vec<(PartId, f64)> = Vec::new();
    let mut hanging: Vec<(PartId, f64)> = Vec::new();
    for p in parts {
        let class = cx.classes().get(p.part);
        if class.is_connector() {
            continue;
        }
        let without_own = region::has_outline(p.f).then(|| region::board(layout, Some(p.f)));
        let board = match &without_own {
            Some(Some(board)) => board,
            // It draws a piece of the edge itself
            Some(None) => continue,
            None => board,
        };
        if let Some(depth) = pads_over(layout, board, p.f) {
            unsoldered.push((p.part, depth));
        } else if !belongs_at_edge(class)
            && p.over != Some(Over::Leds)
            && let Some(depth) = body_over(layout, board, p.f).filter(|d| *d > limit)
        {
            hanging.push((p.part, depth));
        }
    }
    let names = |found: &[(PartId, f64)]| -> Vec<String> {
        let name = |p: PartId| &cx.board().part(p).designator;
        let named = found.iter().map(|(p, d)| measured(cx, name(*p), *d));
        named.collect()
    };
    let mut out = Vec::new();
    if !unsoldered.is_empty() {
        let names = names(&unsoldered);
        out.push(
            cx.finding(&META)
                .parts(unsoldered.iter().map(|(p, _)| *p))
                .key("pads")
                .message(format!(
                    "pads lie over a cutout or past the edge of the board: {}",
                    first_of(&names, NAMED_MAX)
                ))
                .fact("past the edge", names.join(", "), board_file(layout))
                .input("past the edge", names.join(", "))
                .fix("move the part onto the board, or change the outline")
                .build(),
        );
    }
    if !hanging.is_empty() {
        let names = names(&hanging);
        let limit = cx.units().len(limit.round() as i64);
        out.push(
            cx.finding(&META)
                .parts(hanging.iter().map(|(p, _)| *p))
                .key("body")
                .candidate()
                .severity(Severity::Suggestion)
                .message(format!(
                    "bodies hang over a cutout or the edge of the board with no pads around the place: {}",
                    first_of(&names, NAMED_MAX)
                ))
                .fact("overhang", names.join(", "), board_file(layout))
                .fact("limit", &limit, cx.param_source(&META, "overhang"))
                .input("overhang", names.join(", "))
                .input("limit", &limit)
                .fix("move the part, or waive the finding where the part is made to stand over the opening")
                .build(),
        );
    }
    out
}

/// Says what of the board could not be looked at
fn say_unknown(cx: &Ctx, layout: &Layout, parts: &[Placed]) {
    if !layout.states.has(BoardData::Courtyard) {
        cx.note(
            "LAY-38: the board file states no courtyards, so only parts whose drawn bodies overlap are found"
                .to_owned(),
        );
        return;
    }
    let is_open = |p: &&Placed| {
        Side::BOTH
            .into_iter()
            .any(|side| region::has_courtyard(p.f, side) && region::courtyard(p.f, side).is_none())
    };
    let open: Vec<&str> = parts
        .iter()
        .filter(is_open)
        .map(|p| cx.board().part(p.part).designator.as_str())
        .collect();
    if !open.is_empty() {
        cx.note(format!(
            "LAY-38: the courtyard of {} is not a closed outline, so only the pads are looked at",
            and_list(&open)
        ));
    }
    let is_bare = |p: &&Placed| !region::has_courtyard(p.f, p.f.side) && p.body.is_none();
    let bare: Vec<&str> = parts
        .iter()
        .filter(is_bare)
        .map(|p| cx.board().part(p.part).designator.as_str())
        .collect();
    if !bare.is_empty() {
        cx.note(format!(
            "LAY-38: neither a courtyard nor a fab drawing for {}, so only the pads are looked at",
            first_of(&bare, NAMED_MAX)
        ));
    }
}

impl Check for Lay38 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The fitted parts of the board: pairs whose courtyards share area on a side, as an error where the drawn body of
    /// one lies on the body or the pads of the other and is not made to stand there, else one finding for the side;
    /// pads over a cutout or past the edge; and, as a candidate, bodies that hang over it farther than `overhang`. A
    /// connector may stand over the edge.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let parts: Vec<Placed> = with_body(cx, layout)
            .into_iter()
            .map(|(part, f)| Placed::of(cx, layout, part, f))
            .collect();
        say_unknown(cx, layout, &parts);
        let mut out = overlapping(cx, layout, &parts);
        if let Some(board) = region::board(layout, None) {
            out.extend(over_edge(cx, layout, &board, &parts));
        } else if layout.outline().next().is_some() {
            cx.note(
                "LAY-38: the outline of the board is not closed, so parts over its edge are not looked for"
                    .to_owned(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lay38));

#[cfg(test)]
mod tests {
    use crate::Severity;
    use crate::testing::{fingerprints, report_with, with_project};

    const SCHEMATIC: &str = "lay-38_bodies_in_one_place";

    // C1 lies under the body of J1. R1 and R2: their courtyards share 0.3 mm, their bodies are 1.06 mm apart. C2 on
    // the bottom lies on a lead of J2. R3 has a pad over the slot, and R8 hangs 2 mm over the edge. Right: R4 and R5,
    // whose courtyards touch; R6, which is not fitted, on R4; C3 on the bottom under C4; J3, a connector over the
    // edge; R7, which spans the slot between its pads.
    #[test]
    fn bodies_and_edges() {
        let found = fingerprints(&super::Lay38, SCHEMATIC);
        assert_eq!(
            found,
            [
                "LAY-38:part C1|part J1",
                "LAY-38:part C2|part J2",
                "LAY-38:part R1|part R2",
                "LAY-38:part R3",
                "LAY-38:part R8",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn how_bad_each_is() {
        let report = report_with(&super::Lay38, SCHEMATIC, &with_project(SCHEMATIC));
        let severity = |part: &str| {
            let all = report.findings.iter();
            let found = all
                .filter(|f| f.fingerprint_names().ends_with(part))
                .map(|f| f.severity);
            found.collect::<Vec<Severity>>()
        };
        assert_eq!(severity("part J1"), [Severity::Error]);
        assert_eq!(severity("part R2"), [Severity::Suggestion]);
        assert_eq!(severity("part R3"), [Severity::Error]);
        assert_eq!(report.candidates.len(), 1, "R8 only hangs over");
    }

    const MEANT: &str = "lay-38_made_to_stand_over";

    // D1 under the light pipe J1, C1 and C2 in the shield can SH1, C3 under the display J2 on its header: right. C4
    // lies under the light pipe and is no LED. On the top R1 and R2 have 0.16 mm between their bodies, R3 and R4 1.06
    // mm: one finding.
    #[test]
    fn what_is_made_to_stand_over_others() {
        let report = report_with(&super::Lay38, MEANT, &with_project(MEANT));
        let found: Vec<(&str, Severity)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint_names(), f.severity))
            .collect();
        assert_eq!(
            found,
            [
                ("LAY-38:part C4|part J1", Severity::Error),
                ("LAY-38:part R1|part R2|part R3|part R4", Severity::Warning),
            ],
            "{found:?}"
        );
        let close = &report.findings[1].message;
        assert!(
            close.contains("R1 to R2 (0.16 mm) and R3 to R4 (1.06 mm)"),
            "{close}"
        );
    }

    // C2 stands beside the round body of C1, in the corner of the box around it: their courtyards overlap. C3 lies
    // under the 7-segment display J1, which stands flat on the board. R1 and R2 have no courtyards and share 0.2 mm of
    // their bodies. Right: R3 and R4, without courtyards and apart.
    #[test]
    fn bodies_by_their_shape() {
        const SHAPES: &str = "lay-38_bodies_by_shape";
        let report = report_with(&super::Lay38, SHAPES, &with_project(SHAPES));
        let found: Vec<(&str, Severity)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint_names(), f.severity))
            .collect();
        assert_eq!(
            found,
            [
                ("LAY-38:part C3|part J1", Severity::Error),
                ("LAY-38:part R1|part R2", Severity::Error),
                ("LAY-38:part C1|part C2", Severity::Suggestion),
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_closer_spacing_allowed() {
        let mut opts = with_project(MEANT);
        opts.config.set("LAY-38.spacing", 0.15).unwrap();
        let report = report_with(&super::Lay38, MEANT, &opts);
        let warned = report
            .findings
            .iter()
            .any(|f| f.severity == Severity::Warning);
        assert!(!warned, "0.16 mm is enough then");
    }

    #[test]
    fn overhang_allowed() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set("LAY-38.overhang", 2.5).unwrap();
        let report = report_with(&super::Lay38, SCHEMATIC, &opts);
        assert!(report.candidates.is_empty());
    }
}
