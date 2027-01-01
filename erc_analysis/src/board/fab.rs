//! What a board asks of the fab that makes it: the gaps between copper of two nets, the drilled holes with the copper
//! ring around them, the webs of solder mask between two openings, and the inner corners that a round tool mills.
//!
//! Each is a measure of the drawing, with no limit of its own. Copper of a shape that is not measured
//! ([`measured_copper`](super::copper::measured_copper)) is left out.

use super::copper::{Copper, Near, bbox, measured_copper, nearest};
use super::graph::BoardCopper;
use super::{NM_PER_MM, distance, holds};
use crate::outline::{self, Margins, shape_points};
use draw_check::Rect;
use erc_model::layout::{Geom, LayerKind, LayerRole, Layout, Pad, Pt, Shape, Side};
use erc_model::pt_mm;

/// How far apart the ends of two lines of an outline may be and still meet, nm
const JOIN_NM: f64 = 10_000.0;

/// The smallest turn of an outline that is a corner, degrees: the pieces of a curve turn by less
const CORNER_DEG: f64 = 30.0;

/// The most lines of an outline that are put together
const OUTLINE_MAX: usize = 5_000;

/// Two pieces of copper of different nets on one layer
#[derive(Clone, Copy, Debug)]
pub struct Tight<'l> {
    pub near: Near,
    pub nets: [&'l str; 2],
    /// One of the two is the fill of a zone, whose curves are drawn as straight pieces
    pub poured: bool,
}

/// A track, via or pad of a net on the layer looked at
struct Item<'l> {
    net: &'l str,
    copper: Vec<Copper>,
    bbox: Rect,
}

fn item(net: Option<&str>, copper: Vec<Copper>) -> Option<Item<'_>> {
    Some(Item {
        net: net.filter(|n| !n.is_empty())?,
        bbox: bbox(&copper)?,
        copper,
    })
}

/// The tracks, vias and pads with a net on one layer, from left to right. The pads of a net tie are left out: they
/// join two nets on purpose.
fn items(layout: &Layout, layer: LayerRole) -> Vec<Item<'_>> {
    let tracks = layout.tracks.iter().filter(|t| t.layer.role == layer);
    let tracks = tracks.filter_map(|t| item(t.net_name.as_deref(), vec![Copper::track(t)]));
    let vias = layout.vias.iter().filter(|v| v.on(layer));
    let vias = vias.filter_map(|v| item(v.net_name.as_deref(), vec![Copper::via(v)]));
    let pads = layout.pads.iter().filter(|p| {
        p.kind != "np_thru_hole"
            && p.on(layer)
            && layout.footprint(p.footprint).net_tie_pad_groups.is_empty()
    });
    let pads = pads.filter_map(|p| item(p.net_name.as_deref(), measured_copper(p)?));
    let mut out: Vec<Item> = tracks.chain(vias).chain(pads).collect();
    out.sort_by_key(|i| i.bbox.min.x);
    out
}

/// The boxes around the pads of each net tie: the two nets come as close there as they like
fn ties(layout: &Layout) -> Vec<Rect> {
    let ties = layout.footprints.iter();
    ties.filter(|f| !f.net_tie_pad_groups.is_empty())
        .filter_map(|f| {
            let copper: Vec<Copper> = layout
                .pads_of(f)
                .filter_map(measured_copper)
                .flatten()
                .collect();
            bbox(&copper)
        })
        .collect()
}

/// The places on one layer where copper of two nets is closer than `within` nm and does not touch: between tracks,
/// vias and pads, and between these or a fill and the fill of a zone. Zones without a current fill are left out.
pub fn tight_gaps<'l>(board: &BoardCopper<'l>, layer: LayerRole, within: f64) -> Vec<Tight<'l>> {
    let layout = board.layout();
    let (items, ties) = (items(layout, layer), ties(layout));
    let reach = within.ceil() as i64;
    let mut out = Vec::new();
    let mut note = |near: Option<Near>, nets: [&'l str; 2], poured: bool| {
        let near = near.filter(|n| n.gap > 0.0 && n.gap < within);
        if let Some(near) = near
            && !ties.iter().any(|t| t.contains(near.middle()))
        {
            out.push(Tight { near, nets, poured });
        }
    };
    for (i, a) in items.iter().enumerate() {
        let around = a.bbox.grown(reach);
        for b in &items[i + 1..] {
            if b.bbox.min.x > around.max.x {
                break;
            }
            if a.net != b.net && b.bbox.touches(around) {
                note(nearest(&a.copper, &b.copper), [a.net, b.net], false);
            }
        }
    }
    let fills: Vec<_> = board
        .pours
        .iter()
        .filter(|p| p.filled && p.layer.role == layer)
        .filter_map(|p| Some((p, p.zone.net_name.as_deref().filter(|n| !n.is_empty())?)))
        .collect();
    for (i, (fill, net)) in fills.iter().enumerate() {
        for a in items.iter().filter(|a| a.net != *net) {
            note(fill.area.nearest_of(&a.copper, within), [a.net, *net], true);
        }
        for (other, theirs) in fills[i + 1..].iter().filter(|(_, n)| n != net) {
            let near = fill.area.nearest_area(&other.area, within, &|_| true);
            note(near, [*net, *theirs], true);
        }
    }
    out
}

/// A drilled or milled hole of the board
#[derive(Clone, Copy, Debug)]
pub struct Drilled<'l> {
    pub at: Pt,
    /// The finished width, of a slot its narrow side, nm
    pub width: i64,
    /// The finished length, the width again for a round hole, nm
    pub length: i64,
    pub plated: bool,
    /// From the top to the bottom of the board
    pub through: bool,
    /// Burnt with a laser, as the holes of microvias are
    pub laser: bool,
    /// A via, also one that a footprint brings as a pad
    pub via: bool,
    /// The narrowest copper around the hole, nm, below 0 where the hole cuts the edge of it; `None` for a pad of a
    /// shape that is not measured, one that lies on the edge of the board on purpose, and a hole without plating
    pub ring: Option<f64>,
    /// The pad, `None` for a via of the board
    pub pad: Option<&'l Pad>,
}

impl Drilled<'_> {
    pub fn is_slot(&self) -> bool {
        self.length > self.width
    }
}

/// The narrowest copper around the hole of a pad, nm
fn ring_of(pad: &Pad, hole: Pt) -> Option<f64> {
    let cut = pad.property.as_deref() == Some("pad_prop_castellated");
    let plain = matches!(pad.shape.as_str(), "circle" | "oval" | "rect" | "roundrect");
    if cut || !plain || pad.details.padstack.is_some() {
        return None;
    }
    let off = pad.details.drill_offset.unwrap_or_default();
    if pad.shape == "circle" {
        let moved = (off.x as f64).hypot(off.y as f64);
        return Some((pad.size.x - hole.x.max(hole.y)) as f64 / 2.0 - moved);
    }
    let side = |size: i64, hole: i64, off: i64| (size - hole) as f64 / 2.0 - off.abs() as f64;
    Some(side(pad.size.x, hole.x, off.x).min(side(pad.size.y, hole.y, off.y)))
}

/// Every hole with a size that the board file states
pub fn holes(layout: &Layout) -> Vec<Drilled<'_>> {
    let vias = layout.vias.iter().map(|v| Drilled {
        at: v.at,
        width: v.drill,
        length: v.drill,
        plated: true,
        through: v.kind == "through",
        laser: v.kind == "micro",
        via: true,
        ring: Some((v.size - v.drill) as f64 / 2.0),
        pad: None,
    });
    let of_pad = |p: &Pad, around: &[Pad]| {
        let drill = p.drill?;
        let hole = Pt::new(drill.x, if drill.y > 0 { drill.y } else { drill.x });
        let plated = p.kind != "np_thru_hole";
        Some((hole, plated, plated && outline::is_via(p, around)))
    };
    let pads = layout.footprints.iter().flat_map(move |f| {
        let own: Vec<Pad> = layout.pads_of(f).cloned().collect();
        let holes = layout.pads_of(f).filter_map(move |p| {
            let (hole, plated, via) = of_pad(p, &own)?;
            Some(Drilled {
                at: p.at,
                width: hole.x.min(hole.y),
                length: hole.x.max(hole.y),
                plated,
                through: true,
                laser: false,
                via,
                ring: if plated { ring_of(p, hole) } else { None },
                pad: Some(p),
            })
        });
        holes.collect::<Vec<_>>()
    });
    vias.chain(pads).filter(|h| h.width > 0).collect()
}

/// The solder mask left between two openings
#[derive(Clone, Copy, Debug)]
pub struct Web<'l> {
    pub width: f64,
    pub at: Pt,
    pub side: Side,
    /// The pads in the two openings, `None` for a via that is not covered
    pub pads: [Option<&'l Pad>; 2],
}

/// An opening of the solder mask: the copper in it and how far it reaches past that
struct Opening<'l> {
    pad: Option<&'l Pad>,
    net: Option<&'l str>,
    copper: Vec<Copper>,
    margin: i64,
    bbox: Rect,
}

fn opening<'l>(
    pad: Option<&'l Pad>,
    net: Option<&'l str>,
    copper: Vec<Copper>,
    margin: i64,
) -> Option<Opening<'l>> {
    Some(Opening {
        pad,
        net: net.filter(|n| !n.is_empty()),
        bbox: bbox(&copper)?.grown(margin.max(0)),
        copper,
        margin,
    })
}

fn openings(layout: &Layout, side: Side) -> Vec<Opening<'_>> {
    let board = (Margins::of_setup(&layout.setup).mask * NM_PER_MM).round() as i64;
    let pads = layout
        .pads
        .iter()
        .filter(|p| p.on_side(LayerKind::Mask, side));
    let pads = pads.filter_map(|p| {
        let own = layout.footprint(p.footprint).settings.solder_mask_margin;
        let margin = p.solder_mask_margin.or(own).unwrap_or(board);
        opening(Some(p), p.net_name.as_deref(), measured_copper(p)?, margin)
    });
    // A via counts only where the file says that it is open
    let vias = layout.vias.iter().filter(|v| {
        let cover = layout.cover_of(v);
        let tented = match side {
            Side::Front => cover.tented_front,
            Side::Back => cover.tented_back,
        };
        tented == Some(false)
            && v.layers
                .iter()
                .any(|l| l.is_copper() && l.side() == Some(side))
    });
    let vias =
        vias.filter_map(|v| opening(None, v.net_name.as_deref(), vec![Copper::via(v)], board));
    let mut out: Vec<Opening> = pads.chain(vias).collect();
    out.sort_by_key(|o| o.bbox.min.x);
    out
}

/// Whether the mask between two openings keeps no solder apart: both hold the same net, or the same pin
fn is_same(a: &Opening, b: &Opening) -> bool {
    let pin = |o: &Opening| o.pad.map(|p| (p.footprint, p.number.clone()));
    (a.net.is_some() && a.net == b.net) || (a.pad.is_some() && pin(a) == pin(b))
}

/// Whether the footprint that both belong to says that its pads may share an opening in the mask
fn may_bridge(layout: &Layout, a: &Opening, b: &Opening) -> bool {
    a.pad.zip(b.pad).is_some_and(|(a, b)| {
        a.footprint == b.footprint
            && layout.footprint(a.footprint).attrs.allow_soldermask_bridges
    })
}

/// The webs of solder mask narrower than `within` nm between two openings of different nets. Openings that run into
/// each other have no web, and the pads of a footprint that allows bridges in the mask need none. One below the board's own least width (`solder_mask_min_width`) is none either: KiCad
/// leaves it out of the data for the fab.
pub fn mask_webs(layout: &Layout, within: f64) -> Vec<Web<'_>> {
    let setup = layout.setup.iter();
    let least = setup
        .filter(|(name, _)| name == "solder_mask_min_width")
        .find_map(|(_, value)| value.parse::<f64>().ok())
        .map_or(0.0, |mm| mm * NM_PER_MM);
    let mut out = Vec::new();
    for side in Side::BOTH {
        let openings = openings(layout, side);
        for (i, a) in openings.iter().enumerate() {
            let around = a.bbox.grown(within.ceil() as i64);
            for b in &openings[i + 1..] {
                if b.bbox.min.x > around.max.x {
                    break;
                }
                if !b.bbox.touches(around) || is_same(a, b) || may_bridge(layout, a, b) {
                    continue;
                }
                let Some(near) = nearest(&a.copper, &b.copper) else {
                    continue;
                };
                let width = near.gap - (a.margin + b.margin) as f64;
                if width > 0.0 && width >= least && width < within {
                    out.push(Web {
                        width,
                        at: near.middle(),
                        side,
                        pads: [a.pad, b.pad],
                    });
                }
            }
        }
    }
    out
}

/// An inner corner of the board's edge: the tool that mills it stands in the corner, and leaves its own radius there
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub at: Pt,
    /// The radius that is drawn, 0 for a sharp corner, nm
    pub radius: f64,
    /// In an opening within the board, not at its outer edge
    pub cutout: bool,
}

/// A line of an outline
struct Edge {
    points: Vec<Pt>,
    /// The radius of an arc, nm
    radius: Option<f64>,
}

/// A closed outline, as its lines one after the other
struct Ring {
    edges: Vec<Edge>,
    /// A full circle has no corners
    circle: bool,
}

impl Ring {
    fn polygon(&self) -> Vec<Pt> {
        let of = |e: &Edge| e.points[..e.points.len().saturating_sub(1)].to_vec();
        self.edges.iter().flat_map(of).collect()
    }
}

/// How far `b` turns away from `a`: the cross and the dot product of the two
fn turn((ax, ay): (f64, f64), (bx, by): (f64, f64)) -> (f64, f64) {
    (ax * by - ay * bx, ax * bx + ay * by)
}

fn step(from: Pt, to: Pt) -> (f64, f64) {
    ((to.x - from.x) as f64, (to.y - from.y) as f64)
}

/// The radius of the circle through three points, nm; `None` where they are on a line
fn radius_of(a: Pt, b: Pt, c: Pt) -> Option<f64> {
    let (twice, _) = turn(step(a, b), step(a, c));
    let sides = distance(a, b) * distance(b, c) * distance(c, a);
    (twice.abs() > 1.0).then(|| sides / (2.0 * twice.abs()))
}

fn edge_of(shape: &Shape) -> Edge {
    let (points, closed) = shape_points(&shape.geom);
    let mut points: Vec<Pt> = points.into_iter().map(|[x, y]| pt_mm(x, y)).collect();
    if closed && points.first() != points.last() {
        points.extend(points.first().copied());
    }
    let radius = match shape.geom {
        Geom::Arc { start, mid, end } => radius_of(start, mid, end),
        _ => None,
    };
    Edge { points, radius }
}

/// The closed outlines of the board. `None` where a line of them leads nowhere, or there are too many.
fn rings(layout: &Layout) -> Option<Vec<Ring>> {
    let mut out = Vec::new();
    let mut open: Vec<Edge> = Vec::new();
    for shape in layout.outline() {
        let edge = edge_of(shape);
        match shape.geom {
            Geom::Circle { .. } => out.push(Ring {
                edges: vec![edge],
                circle: true,
            }),
            Geom::Rect(..) | Geom::Poly(_) => {
                let sides = edge.points.windows(2).filter(|p| p[0] != p[1]);
                let sides = sides.map(|p| Edge {
                    points: p.to_vec(),
                    radius: None,
                });
                out.push(Ring {
                    edges: sides.collect(),
                    circle: false,
                });
            }
            _ if edge.points.len() > 1 => open.push(edge),
            _ => {}
        }
        if open.len() > OUTLINE_MAX {
            return None;
        }
    }
    while let Some(first) = open.pop() {
        let start = *first.points.first()?;
        let mut end = *first.points.last()?;
        let mut edges = vec![first];
        while distance(end, start) > JOIN_NM || edges.len() < 2 {
            let meets = |p: Option<&Pt>| p.is_some_and(|p| distance(*p, end) <= JOIN_NM);
            let next = open
                .iter()
                .position(|e| meets(e.points.first()) || meets(e.points.last()))?;
            let mut edge = open.swap_remove(next);
            if !meets(edge.points.first()) {
                edge.points.reverse();
            }
            end = *edge.points.last()?;
            edges.push(edge);
        }
        // A circle drawn in pieces has no corners either
        let circle = edges.iter().all(|e| e.radius.is_some());
        out.push(Ring { edges, circle });
    }
    Some(out)
}

/// The inner corners of the board's edge and of its openings, sharp ones and rounded ones. `None` where the outline
/// is not closed, so that it is open which side is board.
pub fn inner_corners(layout: &Layout) -> Option<Vec<Corner>> {
    let rings = rings(layout)?;
    let polygons: Vec<Vec<Pt>> = rings.iter().map(Ring::polygon).collect();
    let mut out = Vec::new();
    for (i, ring) in rings.iter().enumerate() {
        let Some(first) = polygons[i].first().filter(|_| !ring.circle) else {
            continue;
        };
        let around = polygons.iter().enumerate();
        let depth = around.filter(|(j, p)| *j != i && holds(p, *first)).count();
        let cutout = depth % 2 == 1;
        let next = polygons[i].iter().cycle().skip(1);
        let twice: f64 = polygons[i]
            .iter()
            .zip(next)
            .map(|(a, b)| turn(step(*first, *a), step(*first, *b)).0)
            .sum();
        // The tool is inside an opening and outside the board
        let inward = |cross: f64| (cross * twice > 0.0) == cutout && cross != 0.0;
        let next = ring.edges.iter().cycle().skip(1);
        for (edge, after) in ring.edges.iter().zip(next) {
            let n = edge.points.len();
            if let (Some(radius), Some(&start), Some(&mid), Some(&end)) = (
                edge.radius,
                edge.points.first(),
                edge.points.get(n / 2),
                edge.points.last(),
            ) && inward(turn(step(start, mid), step(mid, end)).0)
            {
                out.push(Corner {
                    at: mid,
                    radius,
                    cutout,
                });
            }
            let (Some(&[from, at]), Some(&[_, to])) = (
                edge.points.last_chunk::<2>(),
                after.points.first_chunk::<2>(),
            ) else {
                continue;
            };
            let (cross, dot) = turn(step(from, at), step(at, to));
            if inward(cross) && cross.abs().atan2(dot).to_degrees() >= CORNER_DEG {
                out.push(Corner {
                    at,
                    radius: 0.0,
                    cutout,
                });
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::layout::*;

    fn mm(v: f64) -> i64 {
        (v * NM_PER_MM).round() as i64
    }

    fn top() -> Layer {
        Layer::new("top", LayerRole::Copper(Depth::nth(0, 2).unwrap()))
    }

    fn board() -> Layout {
        let mut out = Layout::default();
        let bottom = LayerRole::Copper(Depth::nth(1, 2).unwrap());
        for (i, layer) in [top(), Layer::new("bottom", bottom)]
            .into_iter()
            .enumerate()
        {
            out.layers.push(LayerDef {
                ordinal: i as i32,
                layer,
                kind: "signal".into(),
                user_name: None,
            });
        }
        out
    }

    fn track(board: &mut Layout, net: &str, from: (f64, f64), to: (f64, f64)) {
        board.tracks.push(Track {
            layer: top(),
            start: pt_mm(from.0, from.1),
            mid: None,
            end: pt_mm(to.0, to.1),
            width: mm(0.2),
            net_name: Some(net.into()),
        });
    }

    fn edge(board: &mut Layout, geom: Geom) {
        board.graphics.push(Shape {
            layer: Layer::new("edge", LayerRole::Outline),
            geom,
            width: 0,
            filled: false,
        });
    }

    fn line(board: &mut Layout, a: (f64, f64), b: (f64, f64)) {
        edge(board, Geom::Line(pt_mm(a.0, a.1), pt_mm(b.0, b.1)));
    }

    // B runs 0.3 mm beside A, so 0.1 mm apart; the second track of A is as close to the first and is the same net
    #[test]
    fn gaps_between_nets() {
        let mut layout = board();
        track(&mut layout, "A", (0.0, 0.0), (10.0, 0.0));
        track(&mut layout, "A", (0.0, 0.3), (10.0, 0.3));
        track(&mut layout, "B", (2.0, -0.3), (8.0, -0.3));
        let copper = BoardCopper::of(&layout);
        let found = tight_gaps(&copper, top().role, 150_000.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!((found[0].near.gap - 100_000.0).abs() < 2.0);
        assert_eq!(tight_gaps(&copper, top().role, 90_000.0).len(), 0);
    }

    #[test]
    fn ring_of_a_via() {
        let mut layout = board();
        layout.vias.push(Via {
            at: pt_mm(1.0, 1.0),
            size: mm(0.5),
            drill: mm(0.3),
            layers: vec![top()],
            kind: "through".into(),
            net_name: None,
            cover: ViaCover::default(),
        });
        let found = holes(&layout);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].ring, Some(100_000.0));
        assert!(found[0].through && found[0].via && !found[0].is_slot());
    }

    // The board has one notch with two inner corners, a slot with sharp corners and one with 0.5 mm radii
    #[test]
    fn corners_that_a_tool_stands_in() {
        let mut layout = board();
        let rim = [
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 20.0),
            (12.0, 20.0),
            (12.0, 15.0),
            (8.0, 15.0),
            (8.0, 20.0),
            (0.0, 20.0),
        ];
        for (i, a) in rim.iter().enumerate() {
            line(&mut layout, *a, rim[(i + 1) % rim.len()]);
        }
        edge(&mut layout, Geom::Rect(pt_mm(2.0, 2.0), pt_mm(4.0, 4.0)));
        // A rounded opening: two straight sides with half circles of 0.5 mm at their ends
        line(&mut layout, (10.0, 5.0), (14.0, 5.0));
        line(&mut layout, (10.0, 6.0), (14.0, 6.0));
        for (x, out) in [(14.0, 14.5), (10.0, 9.5)] {
            let (start, mid, end) = (pt_mm(x, 5.0), pt_mm(out, 5.5), pt_mm(x, 6.0));
            edge(&mut layout, Geom::Arc { start, mid, end });
        }
        let found = inner_corners(&layout).unwrap();
        let count = |f: &dyn Fn(&Corner) -> bool| found.iter().filter(|c| f(c)).count();
        assert_eq!(count(&|c| !c.cutout && c.radius == 0.0), 2, "{found:?}");
        assert_eq!(count(&|c| c.cutout && c.radius == 0.0), 4, "{found:?}");
        let round = count(&|c| c.cutout && (c.radius - 500_000.0).abs() < 10.0);
        assert_eq!(round, 2, "{found:?}");
    }

    #[test]
    fn an_open_outline_says_nothing() {
        let mut layout = board();
        line(&mut layout, (0.0, 0.0), (5.0, 0.0));
        line(&mut layout, (5.0, 0.0), (5.0, 5.0));
        assert!(inner_corners(&layout).is_none());
    }
}
