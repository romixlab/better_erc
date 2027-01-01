//! `LAY-22` Copper or parts too close to the board edge or V-score

use super::lay_6_marks::{places, polyline};
use super::{NM_PER_MM, distance};
use crate::libraries::{ModelFile, READ};
use crate::meta::*;
use crate::text::{and_list, first_of};
use crate::{Ctx, Finding};
use erc_analysis::board::copper::{Area, Copper, bbox, is_teardrop, measured_copper, nearest};
use erc_analysis::board::perforation::{Perforation, perforations};
use erc_model::layout::{BoardData, Footprint, Geom, LayerKind, Layout, Pt, Shape};
use erc_model::{PartClass, PartId, Provenance, Subject};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay22;

static META: CheckMeta = CheckMeta {
    id: "LAY-22",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Copper),
        Need::Board(BoardData::Fills),
        Need::Board(BoardData::Outline),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "copper",
            default: 0.5,
            unit: "mm",
            doc: "least distance from tracks, vias, pads and zone fills to the board edge or a V-score line",
            choices: &[],
        },
        Param {
            name: "parts",
            default: 3.0,
            unit: "mm",
            doc: "least distance from the pads of a part to a V-score line, where the board bends when it is broken \
                  out",
            choices: &[],
        },
        Param {
            name: "edge",
            default: 0.0,
            unit: "",
            doc: "how the board outline is cut: routed, or scored, which makes every edge a V-score line, or held by \
                  break-off tabs (`tabs`) whose places the board file does not show",
            choices: &["routed", "scored", "tabs"],
        },
        Param {
            name: "tab",
            default: 3.0,
            unit: "mm",
            doc: "least distance from tracks, vias and the pads of a part to the holes of a break-off tab",
            choices: &[],
        },
        Param {
            name: "ceramic",
            default: 6.35,
            unit: "mm",
            doc: "least distance from a ceramic capacitor to the holes of a break-off tab, and to a V-score line that \
                  it does not lie along",
            choices: &[],
        },
        Param {
            name: "tall_part",
            default: 5.0,
            unit: "mm",
            doc: "a part that stands higher than this off the board is listed when it is closer than `ceramic` to a \
                  place where the board is broken out",
            choices: &[],
        },
        READ,
    ],
};

/// A shortfall the message would not show, nm: a distance written as the limit is not below it
const ROUNDING_NM: f64 = 1_000.0;

/// How far KiCad's straight pieces for the curves of a fill may be off, nm: twice the 5 µm it draws them to
const FILL_ERROR_NM: f64 = 10_000.0;

/// How far the straight pieces of [`polyline`] stand off a curve, as a share of its radius: 32 to the full circle
const SAG: f64 = 0.0049;

/// How far a text `V-CUT` may stand from an end of the line it names, nm
const LABEL_REACH_NM: f64 = 10e6;

/// The most nets or parts a message names, the nearest first
const NAMED_MAX: usize = 6;

/// Whether a text or layer name says V-score: `V-CUT`, `V_score`, `VCUT line`
fn says_score(text: &str) -> bool {
    let letters: String = text
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    ["vcut", "vscore", "vgroove"]
        .iter()
        .any(|w| letters.starts_with(w))
}

/// The line a shape is drawn along
fn line(shape: &Shape) -> Copper {
    Copper {
        points: polyline(&shape.geom),
        radius: 0,
        closed: false,
    }
}

/// Whether a drawn line is a V-score line: on a layer the board names so, or with a text that says so on its layer
/// near one of its ends
fn is_score(layout: &Layout, shape: &Shape) -> bool {
    let Geom::Line(a, b) = shape.geom else {
        return false;
    };
    let named = layout
        .layers
        .iter()
        .any(|l| l.layer == shape.layer && l.user_name.as_deref().is_some_and(says_score));
    let labelled = || {
        layout.texts.iter().any(|t| {
            !t.hidden
                && t.layer == shape.layer
                && says_score(&t.text)
                && distance(t.at, a).min(distance(t.at, b)) <= LABEL_REACH_NM
        })
    };
    !matches!(shape.layer.kind(), LayerKind::Outline | LayerKind::Copper) && (named || labelled())
}

/// Where the board is cut
struct Cuts {
    /// The outline and the V-score lines
    all: Vec<Copper>,
    scores: Vec<Copper>,
    /// The rows of break-off holes
    tabs: Vec<Copper>,
    /// How far each of `all` may be off the drawn line, nm; `None` for a curve that is not known so well
    off: Vec<Option<f64>>,
    /// How many of `all` come first and are the edge of the board, which a fill never crosses
    edges: usize,
}

/// How far the line of a shape may be off the shape, nm
fn off(shape: &Shape) -> Option<f64> {
    match shape.geom {
        Geom::Line(..) | Geom::Rect(..) | Geom::Poly(_) => Some(0.0),
        Geom::Circle { radius, .. } => Some(radius as f64 * SAG),
        Geom::Arc { start, mid, end } => {
            // The radius of the circle through three points: the product of the sides over four times the area
            let (a, b, c) = (
                distance(start, mid),
                distance(mid, end),
                distance(start, end),
            );
            let twice = (mid.x - start.x) as f64 * (end.y - start.y) as f64
                - (mid.y - start.y) as f64 * (end.x - start.x) as f64;
            let radius = a * b * c / (2.0 * twice.abs());
            radius.is_finite().then_some(radius * SAG)
        }
        Geom::Bezier(_) => None,
    }
}

impl Cuts {
    fn of(cx: &Ctx, layout: &Layout) -> Cuts {
        let mut scores: Vec<Copper> = layout
            .graphics
            .iter()
            .filter(|s| is_score(layout, s))
            .map(line)
            .collect();
        let mut all: Vec<Copper> = layout.outline().map(line).collect();
        let edges = all.len();
        let mut off: Vec<Option<f64>> = layout.outline().map(off).collect();
        // The lines drawn as V-scores are straight; of a scored outline the edge itself is measured already
        off.extend(scores.iter().map(|_| Some(0.0)));
        let drawn = scores.clone();
        if cx.choice(&META, "edge") == "scored" {
            scores.extend(all.iter().cloned());
        }
        all.extend(drawn);
        Cuts {
            all,
            scores,
            tabs: perforations(layout)
                .iter()
                .map(Perforation::strip)
                .collect(),
            off,
            edges,
        }
    }
}

/// The cuts a footprint does not bring itself: its pads stand at its own cutout as its maker drew them
fn from_others(cuts: &[Copper], f: &Footprint) -> Vec<Copper> {
    let own: Vec<Copper> = f
        .graphics
        .iter()
        .filter(|s| s.layer.kind() == LayerKind::Outline)
        .map(line)
        .collect();
    cuts.iter().filter(|c| !own.contains(c)).cloned().collect()
}

/// The distance from copper to the nearest of the cuts, nm, when it is less than `limit`
fn short_of(copper: &[Copper], cuts: &[Copper], limit: f64) -> Option<f64> {
    let around = bbox(copper)?.grown(limit.ceil() as i64);
    cuts.iter()
        .filter(|c| c.bbox().is_some_and(|b| b.touches(around)))
        .filter_map(|c| nearest(copper, std::slice::from_ref(c)))
        .map(|n| n.gap.max(0.0))
        .min_by(f64::total_cmp)
        .filter(|gap| *gap < limit - ROUNDING_NM)
}

/// The distance from a fill to the nearest of the cuts, nm, when it is less than `limit` for sure. `Err` where it lies
/// over the edge of the board: the outline has changed since.
fn fill_short_of(fill: &Area, cuts: &Cuts, limit: f64) -> Result<Option<f64>, Moved> {
    let mut least: Option<f64> = None;
    for (i, (cut, off)) in cuts.all.iter().zip(&cuts.off).enumerate() {
        let Some(off) = off else { continue };
        let Some(near) = fill.nearest(cut, limit) else {
            continue;
        };
        if near.gap <= 0.0 && i < cuts.edges {
            return Err(Moved);
        }
        if near.gap < limit - FILL_ERROR_NM - off {
            least = Some(least.map_or(near.gap, |l| l.min(near.gap)).max(0.0));
        }
    }
    Ok(least)
}

/// The edge of the board runs through a fill
struct Moved;

/// The zones whose fill is below the limit, by net. Those that lie over the edge of the board are noted.
fn fills<'l>(cx: &Ctx<'l>, cuts: &Cuts, limit: f64) -> BTreeMap<&'l str, f64> {
    let mut nets: BTreeMap<&str, f64> = BTreeMap::new();
    let mut moved: BTreeSet<&str> = BTreeSet::new();
    let filled = cx.pours().iter().filter(|p| p.filled);
    for pour in filled.filter(|p| !is_teardrop(p.zone)) {
        let net = pour.zone.net_name.as_deref().filter(|n| !n.is_empty());
        let net = net.unwrap_or("no net");
        match fill_short_of(&pour.area, cuts, limit) {
            Ok(Some(gap)) => note(&mut nets, net, gap),
            Ok(None) => {}
            Err(Moved) => {
                moved.insert(net);
            }
        }
    }
    if !moved.is_empty() {
        let names: Vec<&str> = moved.into_iter().collect();
        cx.note(format!(
            "LAY-22: the fill of zones of {} lies over the edge of the board, so the outline is newer; fill all \
             zones and save the board to have their distance to the edge measured",
            and_list(&names)
        ));
    }
    nets
}

/// The copper of each soldered pad of a footprint; a castellated pad belongs on the edge
fn soldered<'l>(layout: &'l Layout, f: &'l Footprint) -> impl Iterator<Item = Vec<Copper>> {
    f.pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| {
            p.kind != "np_thru_hole"
                && p.property.as_deref() != Some("pad_prop_castellated")
                && p.has(LayerKind::Copper)
        })
        .filter_map(measured_copper)
}

/// The fitted parts whose place is free, with their footprints: connectors belong at an edge, a mounting hole where
/// the screw is, and what is kept out of the BOM is drawn copper
fn placed<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<(PartId, &'l Footprint)> {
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
                && !class.is_connector()
                && !class.is_mechanical()
                && class != PartClass::TestPoint
        })
        .collect()
}

/// The nearest of what a name stands for
fn note<K: Ord>(found: &mut BTreeMap<K, f64>, key: K, gap: f64) {
    let least = found.entry(key).or_insert(gap);
    *least = least.min(gap);
}

/// The keys, the nearest first
fn by_distance<K: Ord + Copy>(found: &BTreeMap<K, f64>) -> Vec<(K, f64)> {
    let mut sorted: Vec<(K, f64)> = found.iter().map(|(k, gap)| (*k, *gap)).collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    sorted
}

/// `D4 (0.3 mm)`
fn named(cx: &Ctx, name: &str, gap: f64) -> String {
    format!("{name} ({})", cx.units().len(tidy(gap)))
}

/// A distance rounded to a hundredth of a millimetre
fn tidy(gap: f64) -> i64 {
    const HUNDREDTH_NM: f64 = 10_000.0;
    ((gap / HUNDREDTH_NM).round() * HUNDREDTH_NM) as i64
}

/// A pad made to be at the edge of the board: a castellated one, or one that the edge runs through
struct EdgePad<'l> {
    net: &'l str,
    copper: Vec<Copper>,
}

fn edge_pads<'l>(layout: &'l Layout, cuts: &[Copper]) -> Vec<EdgePad<'l>> {
    let soldered = layout
        .pads
        .iter()
        .filter(|p| p.kind != "np_thru_hole" && p.has(LayerKind::Copper));
    soldered
        .filter_map(|p| {
            let net = p.net_name.as_deref().filter(|n| !n.is_empty())?;
            let copper = measured_copper(p)?;
            let is_there = p.property.as_deref() == Some("pad_prop_castellated")
                || short_of(&copper, cuts, 2.0 * ROUNDING_NM).is_some();
            is_there.then_some(EdgePad { net, copper })
        })
        .collect()
}

/// The places of a track or via that are farther than `limit` from the pads at the edge it leads to
fn past_pads(piece: &Copper, pads: &[&EdgePad], limit: f64) -> Vec<Copper> {
    const STEP_NM: f64 = 50_000.0;
    let is_past = |at: &Pt| {
        let place = [Copper::point(*at)];
        let gaps = pads.iter().filter_map(|p| nearest(&place, &p.copper));
        gaps.map(|n| n.gap).all(|gap| gap > limit)
    };
    places(&piece.points, STEP_NM)
        .into_iter()
        .filter(is_past)
        .map(|at| Copper {
            points: vec![at],
            radius: piece.radius,
            closed: false,
        })
        .collect()
}

/// The nets whose tracks or vias are closer to the cuts than `limit`. What leads to a pad of its net in `at_edge` has
/// to come close there.
fn nets_short_of<'l>(
    layout: &'l Layout,
    cuts: &[Copper],
    limit: f64,
    at_edge: &[EdgePad],
) -> BTreeMap<&'l str, f64> {
    let mut nets: BTreeMap<&str, f64> = BTreeMap::new();
    let tracks = layout
        .tracks
        .iter()
        .map(|t| (t.net_name.as_deref(), Copper::track(t)));
    let vias = layout
        .vias
        .iter()
        .map(|v| (v.net_name.as_deref(), Copper::via(v)));
    for (net, piece) in tracks.chain(vias) {
        let short = |c: &Copper| short_of(std::slice::from_ref(c), cuts, limit);
        let Some(gap) = short(&piece) else { continue };
        let beside = |p: &&EdgePad| {
            Some(p.net) == net
                && nearest(std::slice::from_ref(&piece), &p.copper).is_some_and(|n| n.gap <= limit)
        };
        let own: Vec<&EdgePad> = at_edge.iter().filter(beside).collect();
        let gap = if own.is_empty() {
            Some(gap)
        } else {
            let rest = past_pads(&piece, &own, limit);
            rest.iter().filter_map(short).min_by(f64::total_cmp)
        };
        if let Some(gap) = gap {
            note(&mut nets, net.unwrap_or("no net"), gap);
        }
    }
    nets
}

/// Copper below the limit, one finding for the board: the cause is one design rule. A pad over the edge is made to
/// be there (an edge contact) and is left out.
fn copper<'l>(cx: &Ctx<'l>, layout: &'l Layout, cuts: &Cuts) -> Option<Finding> {
    let b = cx.board();
    let limit = cx.param(&META, "copper") * NM_PER_MM;
    let nets = nets_short_of(layout, &cuts.all, limit, &edge_pads(layout, &cuts.all));
    let mut parts: BTreeMap<PartId, f64> = BTreeMap::new();
    for (part, f) in placed(cx, layout) {
        let around = from_others(&cuts.all, f);
        for pieces in soldered(layout, f) {
            if let Some(gap) = short_of(&pieces, &around, limit).filter(|gap| *gap > 0.0) {
                note(&mut parts, part, gap);
            }
        }
    }
    let nets = by_distance(&nets);
    let fills = by_distance(&fills(cx, cuts, limit));
    let parts = by_distance(&parts);
    if nets.is_empty() && fills.is_empty() && parts.is_empty() {
        return None;
    }
    let net_names: Vec<String> = nets.iter().map(|(n, gap)| named(cx, n, *gap)).collect();
    let fill_names: Vec<String> = fills.iter().map(|(n, gap)| named(cx, n, *gap)).collect();
    let part_names: Vec<String> = parts
        .iter()
        .map(|(p, gap)| named(cx, &b.part(*p).designator, *gap))
        .collect();
    let mut said = Vec::new();
    if !net_names.is_empty() {
        said.push(format!(
            "tracks or vias of {}",
            first_of(&net_names, NAMED_MAX)
        ));
    }
    if !fill_names.is_empty() {
        said.push(format!("zones of {}", first_of(&fill_names, NAMED_MAX)));
    }
    if !part_names.is_empty() {
        said.push(format!("pads of {}", first_of(&part_names, NAMED_MAX)));
    }
    let said = said.join("; ");
    let mut input = format!("{}; {}", net_names.join(", "), part_names.join(", "));
    if !fill_names.is_empty() {
        input.push_str(&format!("; {}", fill_names.join(", ")));
    }
    let limit = cx.units().len(limit.round() as i64);
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_nets(nets.iter().chain(&fills).filter_map(|(n, _)| b.net_by_name(n)))
            .related_parts(parts.iter().map(|(p, _)| *p))
            .key("copper")
            .message(format!(
                "copper closer than {limit} to where the board is cut: {said}"
            ))
            .fact(
                "copper",
                &said,
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .fact("limit", &limit, cx.param_source(&META, "copper"))
            .input("copper", input)
            .input("limit", &limit)
            .fix(
                "move the copper back, and set the board edge clearance in the design rules so that zones keep it \
                 too",
            )
            .build(),
    )
}

/// How far the pads of a part are from the nearest of the cuts, nm, when that is less than `limit`
fn part_short_of(layout: &Layout, f: &Footprint, cuts: &[Copper], limit: f64) -> Option<f64> {
    let around = from_others(cuts, f);
    soldered(layout, f)
        .filter_map(|pieces| short_of(&pieces, &around, limit))
        .min_by(f64::total_cmp)
}

fn is_ceramic(cx: &Ctx, part: PartId) -> bool {
    cx.classes().get(part) == PartClass::Capacitor { polarized: false }
}

/// A length setting, nm
fn limit_nm(cx: &Ctx, name: &str) -> f64 {
    cx.param(&META, name) * NM_PER_MM
}

/// The ends of the way from the first pad of a part to its last: the long side of a capacitor
fn long_side(layout: &Layout, f: &Footprint) -> Option<(Pt, Pt)> {
    let mut pads = layout.pads_of(f).filter(|p| p.is_copper());
    let first = pads.next()?.at;
    let last = pads.last()?.at;
    (first != last).then_some((first, last))
}

/// Whether a part lies along a straight cut, its long side less than 45 degrees from it. `None` for a part with one
/// pad and a cut that is not straight.
fn lies_along(layout: &Layout, f: &Footprint, cut: &Copper) -> Option<bool> {
    let (a, b) = long_side(layout, f)?;
    let [from, to] = cut.points[..] else {
        return None;
    };
    let (px, py) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let (cx, cy) = ((to.x - from.x) as f64, (to.y - from.y) as f64);
    Some((px * cx + py * cy).abs() > (px * cy - py * cx).abs())
}

/// The ceramic capacitors across a V-score line that are past the distance for all parts, but closer than `ceramic`
fn across(cx: &Ctx, layout: &Layout, cuts: &Cuts) -> Option<Finding> {
    let (all, limit) = (limit_nm(cx, "parts"), limit_nm(cx, "ceramic"));
    let mut near: BTreeMap<PartId, f64> = BTreeMap::new();
    for (part, f) in placed(cx, layout) {
        if !is_ceramic(cx, part) || part_short_of(layout, f, &cuts.scores, all).is_some() {
            continue;
        }
        for score in from_others(&cuts.scores, f) {
            for ends in score.points.windows(2) {
                let piece = Copper {
                    points: ends.to_vec(),
                    ..score.clone()
                };
                if lies_along(layout, f, &piece) == Some(false)
                    && let Some(gap) = part_short_of(layout, f, &[piece], limit)
                {
                    note(&mut near, part, gap);
                }
            }
        }
    }
    let near = by_distance(&near);
    let names = part_names(cx, &near);
    (!names.is_empty()).then(|| {
        let limit = cx.units().len(limit.round() as i64);
        cx.finding(&META)
            .parts(near.iter().map(|(p, _)| *p))
            .key("across")
            .message(format!(
                "ceramic capacitors closer than {limit} to a V-score line and not along it: {}; the board bends along \
                 their long side when it is broken out, which can crack them",
                first_of(&names, NAMED_MAX)
            ))
            .fact("distance", names.join(", "), board_file(layout))
            .fact("limit", &limit, cx.param_source(&META, "ceramic"))
            .input("distance", names.join(", "))
            .input("limit", &limit)
            .fix("turn the capacitors so that their long side lies along the line, or move them back")
            .build()
    })
}

fn board_file(layout: &Layout) -> Provenance {
    Provenance::Board {
        file: layout.file.clone(),
    }
}

/// `D4 (0.3 mm)` of each part
fn part_names(cx: &Ctx, near: &[(PartId, f64)]) -> Vec<String> {
    let b = cx.board();
    near.iter()
        .map(|(p, gap)| named(cx, &b.part(*p).designator, *gap))
        .collect()
}

/// The parts closer to the cuts than they may be: ceramic capacitors by the limit of their own
fn near_tabs(cx: &Ctx, layout: &Layout, cuts: &[Copper]) -> Vec<(PartId, f64)> {
    let (limit, ceramic) = (limit_nm(cx, "tab"), limit_nm(cx, "ceramic"));
    let mut near: BTreeMap<PartId, f64> = BTreeMap::new();
    for (part, f) in placed(cx, layout) {
        let limit = if is_ceramic(cx, part) {
            limit.max(ceramic)
        } else {
            limit
        };
        if let Some(gap) = part_short_of(layout, f, cuts, limit) {
            note(&mut near, part, gap);
        }
    }
    by_distance(&near)
}

/// What is too close to the holes of the break-off tabs, one finding for the board: the limits are `tab` and, for
/// ceramic capacitors, `ceramic`
fn tabs(cx: &Ctx, layout: &Layout, cuts: &Cuts) -> Option<Finding> {
    if cuts.tabs.is_empty() {
        return None;
    }
    let b = cx.board();
    let limit = limit_nm(cx, "tab");
    let parts = near_tabs(cx, layout, &cuts.tabs);
    let nets = by_distance(&nets_short_of(layout, &cuts.tabs, limit, &[]));
    let mut said = Vec::new();
    if !parts.is_empty() {
        said.push(first_of(&part_names(cx, &parts), NAMED_MAX));
    }
    if !nets.is_empty() {
        let names: Vec<String> = nets.iter().map(|(n, gap)| named(cx, n, *gap)).collect();
        said.push(format!("tracks or vias of {}", first_of(&names, NAMED_MAX)));
    }
    if said.is_empty() {
        return None;
    }
    let said = said.join("; ");
    let limit = cx.units().len(limit.round() as i64);
    let ceramic = cx.units().len(limit_nm(cx, "ceramic").round() as i64);
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_parts(parts.iter().map(|(p, _)| *p))
            .related_nets(nets.iter().filter_map(|(n, _)| b.net_by_name(n)))
            .key("tabs")
            .message(format!(
                "closer than {limit}, or {ceramic} for ceramic capacitors, to the holes of a break-off tab: {said}; \
                 breaking the tab bends the board there"
            ))
            .fact("distance", &said, board_file(layout))
            .fact("limit", &limit, cx.param_source(&META, "tab"))
            .fact("ceramic", &ceramic, cx.param_source(&META, "ceramic"))
            .input("distance", &said)
            .input("limit", &limit)
            .input("ceramic", &ceramic)
            .fix("move the tab to a free stretch of the edge, or move the parts and the copper back from it")
            .build(),
    )
}

/// With `edge = "tabs"`, the parts that a tab must stay clear of, as a candidate: where the tabs are is not known
fn keep_tabs_away(cx: &Ctx, layout: &Layout, cuts: &Cuts) -> Option<Finding> {
    if cx.choice(&META, "edge") != "tabs" {
        return None;
    }
    let near = near_tabs(cx, layout, &cuts.all[..cuts.edges]);
    let names = part_names(cx, &near);
    (!names.is_empty()).then(|| {
        cx.finding(&META)
            .parts(near.iter().map(|(p, _)| *p))
            .key("no tab here")
            .candidate()
            .message(format!(
                "too close to the edge for a break-off tab beside them: {}",
                first_of(&names, NAMED_MAX)
            ))
            .fact("distance", names.join(", "), board_file(layout))
            .fact("edge", "tabs", cx.param_source(&META, "edge"))
            .input("distance", names.join(", "))
            .fix("tell the maker of the panel where no tab may be, or draw the tabs")
            .build()
    })
}

/// The tall parts near a V-score line or a break-off tab, as a candidate: a tool or a hand that breaks the board out
/// pushes on them. Their heights are those of the 3D models; without them nothing is said.
fn tall(cx: &Ctx, layout: &Layout, cuts: &Cuts) -> Option<Finding> {
    let b = cx.board();
    let (tall, limit) = (cx.param(&META, "tall_part"), limit_nm(cx, "ceramic"));
    let broken: Vec<Copper> = cuts.scores.iter().chain(&cuts.tabs).cloned().collect();
    let heights: BTreeMap<PartId, f64> = layout
        .footprints
        .iter()
        .zip(cx.footprint_models())
        .filter_map(|(f, models)| {
            let heights = models.models.iter().filter_map(|m| match &m.file {
                ModelFile::Placed { extents, .. } => extents.as_ref().map(|e| e.height),
                _ => None,
            });
            Some((f.part?, heights.max_by(f64::total_cmp)?))
        })
        .filter(|(_, height)| *height > tall)
        .collect();
    let mut near: BTreeMap<PartId, f64> = BTreeMap::new();
    for (part, f) in placed(cx, layout) {
        if heights.contains_key(&part)
            && let Some(gap) = part_short_of(layout, f, &broken, limit)
        {
            note(&mut near, part, gap);
        }
    }
    let near = by_distance(&near);
    let names: Vec<String> = near
        .iter()
        .map(|(p, gap)| {
            let height = cx.units().len(tidy(heights[p] * NM_PER_MM));
            let gap = cx.units().len(tidy(*gap));
            format!("{} ({height} high, {gap} away)", b.part(*p).designator)
        })
        .collect();
    (!names.is_empty()).then(|| {
        let limit = cx.units().len(limit.round() as i64);
        cx.finding(&META)
            .parts(near.iter().map(|(p, _)| *p))
            .key("tall")
            .candidate()
            .message(format!(
                "tall parts closer than {limit} to where the board is broken out: {}",
                first_of(&names, NAMED_MAX)
            ))
            .fact("parts", names.join(", "), board_file(layout))
            .fact("limit", &limit, cx.param_source(&META, "ceramic"))
            .input("parts", names.join(", "))
            .input("limit", &limit)
            .fix("check that the tool which separates the boards clears them, or move them back")
            .build()
    })
}

/// The parts beside a V-score line, one finding for all of them
fn parts(cx: &Ctx, layout: &Layout, cuts: &Cuts) -> Option<Finding> {
    let b = cx.board();
    let limit = cx.param(&META, "parts") * NM_PER_MM;
    let mut near: BTreeMap<PartId, f64> = BTreeMap::new();
    for (part, f) in placed(cx, layout) {
        if let Some(gap) = part_short_of(layout, f, &cuts.scores, limit) {
            note(&mut near, part, gap);
        }
    }
    let near = by_distance(&near);
    if near.is_empty() {
        return None;
    }
    let names: Vec<String> = near
        .iter()
        .map(|(p, gap)| named(cx, &b.part(*p).designator, *gap))
        .collect();
    let limit = cx.units().len(limit.round() as i64);
    let ceramics = near.iter().any(|(p, _)| is_ceramic(cx, *p));
    let risk = if ceramics {
        "breaking the board out bends it there and can crack ceramic capacitors"
    } else {
        "breaking the board out bends it there"
    };
    Some(
        cx.finding(&META)
            .parts(near.iter().map(|(p, _)| *p))
            .message(format!(
                "closer than {limit} to a V-score line: {}; {risk}",
                first_of(&names, NAMED_MAX)
            ))
            .fact(
                "distance",
                names.join(", "),
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .fact("limit", &limit, cx.param_source(&META, "parts"))
            .input("distance", names.join(", "))
            .input("limit", &limit)
            .fix(
                "move the parts back, turn ceramic capacitors parallel to the line, or separate the boards with \
                 routed tabs there",
            )
            .build(),
    )
}

impl Check for Lay22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Tracks, vias, zone fills and the pads of parts closer than `copper` to the board outline or a V-score line, in
    /// one finding, and the parts closer than `parts` to a V-score line in another. So are ceramic capacitors across
    /// such a line, and what is near the holes of a break-off tab. A board file without an outline is a draft and is
    /// left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        if layout.outline().next().is_none() {
            return Vec::new();
        }
        let cuts = Cuts::of(cx, layout);
        copper(cx, layout, &cuts)
            .into_iter()
            .chain(parts(cx, layout, &cuts))
            .chain(across(cx, layout, &cuts))
            .chain(tabs(cx, layout, &cuts))
            .chain(keep_tabs_away(cx, layout, &cuts))
            .chain(tall(cx, layout, &cuts))
            .collect()
    }
}

inventory::submit!(Registered(&Lay22));

#[cfg(test)]
mod tests {
    use super::says_score;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    const SCHEMATIC: &str = "lay-22_board_edge";

    // A 60 by 40 mm board with a V-score line labelled V-CUT across it. A track of /SIG and a via of /GND 0.3 mm from
    // the edge, R1 0.3 mm from it, C1 1 mm from the line. Right: a track of /SDA at 0.5 mm, J1 (a connector) at the
    // edge, C2 1 mm from the edge and far from the line, C3 beside a line without a label and with a slot of its own
    // footprint 0.4 mm from its pads.
    #[test]
    fn copper_and_parts() {
        let found = fingerprints(&super::Lay22, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-22:board lay-22_board_edge", "LAY-22:part C1"],
            "{found:?}"
        );
    }

    // The fill of /GND ends 0.2 mm from the edge. Right: that of /SDA, at 0.5 mm. The fill of /SIG lies over the edge:
    // it is older than the outline.
    #[test]
    fn zone_fills() {
        const FILLS: &str = "lay-22_zone_fill";
        let report = report_with(&super::Lay22, FILLS, &with_project(FILLS));
        let mut found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        found.sort_unstable();
        assert_eq!(found, ["LAY-22:board lay-22_zone_fill", "LAY-22:part C1"]);
        let of_board = |f: &&crate::Finding| f.message.starts_with("copper closer");
        let copper = report.findings.iter().find(of_board).unwrap();
        assert!(
            copper.message.ends_with("zones of /GND (0.2 mm)"),
            "{}",
            copper.message
        );
        let moved = |n: &str| n.starts_with("LAY-22: the fill of zones of /SIG lies over the edge");
        assert!(
            report.notes.iter().any(|n| moved(&n.message)),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_scored_outline() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-22.edge", "scored").unwrap();
        let found = fingerprints_with(&super::Lay22, SCHEMATIC, &opts);
        assert_eq!(
            found,
            [
                "LAY-22:board lay-22_board_edge",
                "LAY-22:part C1|part C2|part R1"
            ],
            "{found:?}"
        );
    }

    const TABS: &str = "lay-22_break_off_tabs";

    // A row of five 0.5 mm holes at the top edge holds the board. C1 is 5 mm from it, R1 and a track of /SIG 2 mm. C2
    // lies across the V-score line, 4 mm from it. Right: R2, 5 mm from the holes; C3, 4 mm from the line and along it;
    // three holes far apart beside R3.
    #[test]
    fn near_a_break_off_tab() {
        let report = report_with(&super::Lay22, TABS, &with_project(TABS));
        let mut found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        found.sort_unstable();
        assert_eq!(
            found,
            ["LAY-22:board lay-22_break_off_tabs", "LAY-22:part C2"]
        );
        let of_tab = |f: &&crate::Finding| f.message.contains("break-off tab");
        let tab = report.findings.iter().find(of_tab).unwrap();
        for said in ["R1 (2 mm)", "C1 (5 mm)", "tracks or vias of /SIG (2 mm)"] {
            assert!(tab.message.contains(said), "{said}: {}", tab.message);
        }
        assert!(!tab.message.contains("R2"), "{}", tab.message);
        assert!(report.candidates.is_empty(), "{:?}", report.candidates);
    }

    // The tracks of /SIG and /GND end in castellated pads, that of /CLK is 0.3 mm from the edge. Right: a row of vent
    // holes 3 mm inside the edge and along it, with C1 beside it.
    #[test]
    fn castellated_pads_and_vent_holes() {
        const EDGE: &str = "lay-22_castellated_and_vents";
        let report = report_with(&super::Lay22, EDGE, &with_project(EDGE));
        assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
        let message = &report.findings[0].message;
        assert!(
            message.ends_with("tracks or vias of /CLK (0.3 mm)"),
            "{message}"
        );
    }

    // Tabs in places the file does not show: what is near the edge at all is listed, not judged
    #[test]
    fn tabs_not_drawn() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-22.edge", "tabs").unwrap();
        let report = report_with(&super::Lay22, SCHEMATIC, &opts);
        let listed: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(listed, ["LAY-22:part C2|part R1"]);
    }

    // L1 is 8 mm high and 4 mm from the V-score line, L2 2 mm high at the same distance, L3 8 mm high and 10 mm from
    // it
    #[test]
    fn tall_parts_by_their_models() {
        const TALL: &str = "lay-22_tall_parts";
        let report = report_with(&super::Lay22, TALL, &with_project(TALL));
        let listed: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(listed, ["LAY-22:part L1"], "{:?}", report.candidates);
        let report = report_with(&super::Lay22, TALL, &crate::RunOptions::default());
        assert!(
            report.candidates.is_empty(),
            "no heights without the models"
        );
    }

    #[test]
    fn score_names() {
        for text in ["V-CUT", "v_score", "VCUT line"] {
            assert!(says_score(text), "{text}");
        }
        for text in ["CUT", "Cmts.User", "no V-cut here"] {
            assert!(!says_score(text), "{text}");
        }
    }
}
