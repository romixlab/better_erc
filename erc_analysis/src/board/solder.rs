//! What the solder needs at a pad: the openings in the solder mask and the stencil over it, whether paste comes out of
//! an opening of the stencil, and how much of the pad's edge copper leaves over, which draws its heat away

use super::NM_PER_MM;
use super::copper::{Copper, is_teardrop, nearest, pad_copper, pad_outlines};
use super::graph::BoardCopper;
use crate::outline::{Margins, shape_points};
use draw_check::Rect;
use erc_model::layout::{
    Footprint, LayerKind, LayerRole, Layout, Pad, PadId, Pt, Shape, Side, pt_mm,
};
use erc_model::paste::{PasteDefaults, paste_margin};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, SQRT_2};

/// How far off the edge of a pad the copper that leaves it is looked for, nm: less than any gap around a pad
const OFF_EDGE_NM: f64 = 25_000.0;

/// How far apart the places along the edge of a pad are, nm
const EDGE_PITCH_NM: f64 = 10_000.0;

/// The corner radius of a rounded pad that states none, as a share of its smaller side
const CORNER_RATIO: f64 = 0.25;

/// Whether a pad makes an opening of its own in the mask or the stencil of a side: it is on that layer, and no
/// negative margin closes the opening. A custom shape always makes one: its size is not known here.
pub fn opens(layout: &Layout, pad: &Pad, kind: LayerKind, side: Side) -> bool {
    if !pad.on_side(kind, side) {
        return false;
    }
    if pad.shape == "custom" || !pad.has(LayerKind::Copper) {
        return true;
    }
    let settings = &layout.footprint(pad.footprint).settings;
    let size = [pad.size.x, pad.size.y].map(|v| v as f64 / NM_PER_MM);
    let grow = match kind {
        LayerKind::Mask => {
            let own = pad.solder_mask_margin.or(settings.solder_mask_margin);
            let board = Margins::of_setup(&layout.setup).mask;
            [own.map_or(board, |v| v as f64 / NM_PER_MM); 2]
        }
        LayerKind::Paste => paste_margin(pad, settings, PasteDefaults::of_setup(&layout.setup)),
        _ => [0.0; 2],
    };
    size.iter().zip(grow).all(|(s, g)| s + 2.0 * g > 1e-9)
}

/// All that is open in the mask or the stencil of one side: the pads on that layer, and the shapes and zones drawn on
/// it. Margins do not count, so an opening is at least as large as here, unless a margin makes it smaller.
pub struct Openings {
    pieces: Vec<(Rect, Copper)>,
}

impl Openings {
    pub fn of(layout: &Layout, kind: LayerKind, side: Side) -> Openings {
        let role = LayerRole::on(kind, side);
        let pads = layout.pads.iter();
        let mut pieces: Vec<Copper> = pads
            .filter(|p| opens(layout, p, kind, side))
            .flat_map(pad_copper)
            .collect();
        let brought = layout.footprints.iter().flat_map(|f| &f.graphics);
        let drawn = layout.graphics.iter().chain(brought);
        pieces.extend(drawn.filter(|s| s.layer.role == role).map(area_of));
        let zones = layout.all_zones();
        pieces.extend(
            zones
                .filter(|z| z.on(role) && !z.is_rule_area())
                .map(|z| Copper::area(z.outline.clone())),
        );
        Openings {
            pieces: pieces
                .into_iter()
                .filter_map(|c| Some((c.bbox()?, c)))
                .collect(),
        }
    }

    /// Whether any of them lies over a part of a pad or touches it
    pub fn over(&self, pad: &Pad) -> bool {
        let copper = pad_copper(pad);
        let Some(bbox) = super::copper::bbox(&copper) else {
            return false;
        };
        self.pieces
            .iter()
            .filter(|(b, _)| b.touches(bbox))
            .any(|(_, c)| copper.iter().any(|p| touches(p, c)))
    }
}

fn touches(a: &Copper, b: &Copper) -> bool {
    a.nearest(b).is_some_and(|n| n.gap <= 0.0)
}

/// What a drawn shape covers: its inside when it is filled, else the line alone
fn area_of(shape: &Shape) -> Copper {
    let (points, closed) = shape_points(&shape.geom);
    let mut points: Vec<Pt> = points.into_iter().map(|[x, y]| pt_mm(x, y)).collect();
    let filled = closed && shape.filled;
    if closed
        && !filled
        && let Some(first) = points.first().copied()
    {
        points.push(first);
    }
    Copper {
        points,
        radius: shape.width / 2,
        closed: filled,
    }
}

/// One opening of a stencil, mm and mm²
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aperture {
    /// Its smaller side
    pub width: f64,
    pub area: f64,
    /// The length of its wall
    pub perimeter: f64,
}

impl Aperture {
    /// The opening a pad on a paste layer makes, its margins counted; `None` for a custom shape and for a pad whose
    /// margins leave no opening
    pub fn of(layout: &Layout, pad: &Pad) -> Option<Aperture> {
        let settings = &layout.footprint(pad.footprint).settings;
        let grow = paste_margin(pad, settings, PasteDefaults::of_setup(&layout.setup));
        Aperture::shaped(pad, grow)
    }

    fn shaped(pad: &Pad, grow: [f64; 2]) -> Option<Aperture> {
        let w = pad.size.x as f64 / NM_PER_MM + 2.0 * grow[0];
        let h = pad.size.y as f64 / NM_PER_MM + 2.0 * grow[1];
        let width = w.min(h);
        if pad.shape == "custom" || width <= 1e-9 {
            return None;
        }
        // How many corners are cut and by how much, and the radius of the others
        let (cut, chamfer) = match pad.shape.as_str() {
            "chamfered_rect" => (
                pad.details.chamfer.len().min(4) as f64,
                pad.details.chamfer_ratio.unwrap_or(0.0).clamp(0.0, 0.5) * width,
            ),
            _ => (0.0, 0.0),
        };
        let radius = match pad.shape.as_str() {
            "circle" | "oval" => width / 2.0,
            "roundrect" => {
                let ratio = pad.details.roundrect_rratio.unwrap_or(CORNER_RATIO);
                ratio.clamp(0.0, 0.5) * width
            }
            "chamfered_rect" => {
                let ratio = pad.details.roundrect_rratio.unwrap_or(0.0);
                ratio.clamp(0.0, 0.5) * width
            }
            _ => 0.0,
        };
        let round = 4.0 - cut;
        Some(Aperture {
            width,
            area: w * h - cut * chamfer.powi(2) / 2.0 - round * (1.0 - FRAC_PI_4) * radius.powi(2),
            perimeter: 2.0 * (w + h)
                - cut * (2.0 - SQRT_2) * chamfer
                - round * (2.0 - FRAC_PI_2) * radius,
        })
    }

    /// The area of the opening over that of its walls in a stencil this thick, mm
    pub fn area_ratio(&self, stencil: f64) -> f64 {
        self.area / (self.perimeter * stencil)
    }

    /// The thickest stencil, mm, in which both the area ratio and the aspect ratio (width over thickness) of the
    /// opening are at least these
    pub fn thickest(&self, area_ratio: f64, aspect_ratio: f64) -> f64 {
        (self.area / (self.perimeter * area_ratio)).min(self.width / aspect_ratio)
    }
}

/// The edge of a pad, nm
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub length: f64,
    /// Over how much of it copper of the pad's net goes on: tracks, pours and other pads, each place once
    pub joined: f64,
}

impl Edge {
    /// The share of the edge that copper leaves over
    pub fn share(&self) -> f64 {
        self.joined / self.length
    }
}

impl BoardCopper<'_> {
    /// How much copper leaves a pad over its edge on a layer, teardrops left out: they end where their track goes on.
    /// `None` for a pad without a net, one with a shape per layer and one of several shapes. A zone that counts by
    /// its outline counts as if it were full.
    pub fn edge(&self, id: PadId, layer: LayerRole) -> Option<Edge> {
        let pad = self.layout().pad(id);
        let net = pad.net_name.as_deref().filter(|n| !n.is_empty())?;
        let outlines = pad_outlines(pad);
        let [outline] = outlines.as_slice() else {
            return None;
        };
        if pad.details.padstack.is_some() || !pad.primitives.is_empty() {
            return None;
        }
        let around = Rect::around(outline.iter().copied())?.grown(OFF_EDGE_NM as i64 * 2);
        let items = self.items(net);
        let mut pieces: Vec<Copper> = self
            .tracks_in(layer, around)
            .filter(|t| t.net_name.as_deref() == Some(net))
            .map(Copper::track)
            .collect();
        let pads = items.pads.iter().filter(|other| **other != id);
        let pads = pads.map(|other| self.layout().pad(*other));
        // A large net has thousands of pads: their shapes are worked out only near this one
        pieces.extend(
            pads.filter(|p| may_reach(p, around) && p.is_copper() && p.on(layer))
                .flat_map(pad_copper),
        );
        pieces.retain(|c| c.bbox().is_some_and(|b| b.touches(around)));
        let pours = items.pours.iter().map(|i| &self.pours[*i]);
        let pours: Vec<_> = pours
            .filter(|p| {
                p.layer.role == layer && !is_teardrop(p.zone) && p.area.bbox().touches(around)
            })
            .collect();
        let mut edge = Edge {
            length: 0.0,
            joined: 0.0,
        };
        for (at, share) in beside_edge(outline) {
            edge.length += share;
            let point = [Copper::point(at)];
            if pours.iter().any(|p| p.area.holds(at))
                || nearest(&point, &pieces).is_some_and(|n| n.gap <= 0.0)
            {
                edge.joined += share;
            }
        }
        (edge.length > 0.0).then_some(edge)
    }
}

/// Whether the copper of a pad may touch a place, by its middle and size alone. Of a pad with drawn shapes or a shape
/// per layer the size does not say how far it reaches.
fn may_reach(pad: &Pad, place: Rect) -> bool {
    let offset = pad.details.drill_offset.unwrap_or_default();
    let reach = pad.size.x + pad.size.y + offset.x.abs() + offset.y.abs();
    pad.details.padstack.is_some()
        || !pad.primitives.is_empty()
        || place.grown(reach).contains(pad.at)
}

/// Places just outside an outline, each with the length of the edge it stands for, nm
fn beside_edge(outline: &[Pt]) -> Vec<(Pt, f64)> {
    let mut out = Vec::new();
    let next = outline.iter().cycle().skip(1);
    for (a, b) in outline.iter().zip(next) {
        let length = super::distance(*a, *b);
        if length <= 0.0 {
            continue;
        }
        let (x, y) = ((b.x - a.x) as f64 / length, (b.y - a.y) as f64 / length);
        let count = (length / EDGE_PITCH_NM).ceil().max(1.0) as u32;
        for i in 0..count {
            let along = (f64::from(i) + 0.5) * length / f64::from(count);
            let off = |turn: f64| {
                Pt::new(
                    a.x + (x * along - y * turn).round() as i64,
                    a.y + (y * along + x * turn).round() as i64,
                )
            };
            let at = off(OFF_EDGE_NM);
            let at = if super::holds(outline, at) {
                off(-OFF_EDGE_NM)
            } else {
                at
            };
            out.push((at, length / f64::from(count)));
        }
    }
    out
}

/// The pads of a footprint whose openings in the stencil of a side touch another opening of the footprint: together
/// they print as one of another shape
pub fn merged_openings(layout: &Layout, f: &Footprint, side: Side) -> Vec<PadId> {
    let open: Vec<(PadId, Vec<Copper>)> = f
        .pads
        .iter()
        .map(|id| (*id, layout.pad(*id)))
        .filter(|(_, p)| opens(layout, p, LayerKind::Paste, side))
        .map(|(id, p)| (id, pad_copper(p)))
        .collect();
    let meets = |a: &[Copper], b: &[Copper]| nearest(a, b).is_some_and(|n| n.gap <= 0.0);
    open.iter()
        .filter(|(id, own)| {
            open.iter()
                .any(|(other, copper)| other != id && meets(own, copper))
        })
        .map(|(id, _)| *id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::NetId;
    use erc_model::layer::kicad;
    use erc_model::layout::{
        FootprintId, FootprintSettings, Geom, PadDetails, Track, Zone, ZoneFill,
    };

    /// A pad of 1 by 0.5 mm about 0,0
    fn pad(shape: &str, layers: &[&str]) -> Pad {
        Pad {
            footprint: FootprintId(0),
            number: "1".into(),
            kind: "smd".into(),
            shape: shape.into(),
            at: pt_mm(0.0, 0.0),
            rotation: 0.0,
            size: pt_mm(1.0, 0.5),
            drill: None,
            layers: kicad::layer_sets(layers),
            net_name: Some("/A".into()),
            net: Some(NetId(0)),
            property: None,
            pin_function: None,
            pin_type: None,
            solder_mask_margin: None,
            solder_paste_margin: None,
            solder_paste_ratio: None,
            zone_connect: None,
            primitives: Vec::new(),
            details: PadDetails::default(),
        }
    }

    fn layout(pads: Vec<Pad>) -> Layout {
        let footprint = Footprint {
            reference: "R1".into(),
            part: None,
            schematic_path: None,
            lib_id: String::new(),
            value: String::new(),
            side: Side::Front,
            at: pt_mm(0.0, 0.0),
            rotation: 0.0,
            attrs: Default::default(),
            fields: Vec::new(),
            pads: (0..pads.len()).map(PadId::from_index).collect(),
            graphics: Vec::new(),
            texts: Vec::new(),
            net_tie_pad_groups: Vec::new(),
            models: Vec::new(),
            settings: FootprintSettings::default(),
            zones: Vec::new(),
        };
        Layout {
            footprints: vec![footprint],
            pads,
            ..Layout::default()
        }
    }

    const MASK: LayerKind = LayerKind::Mask;
    const FRONT: Side = Side::Front;

    #[test]
    fn a_margin_can_close_an_opening() {
        let open = pad("rect", &["F.Cu", "F.Mask"]);
        let mut closed = open.clone();
        closed.solder_mask_margin = Some(-250_000);
        let board = layout(vec![open, closed, pad("rect", &["F.Cu"])]);
        let of = |i: usize| opens(&board, &board.pads[i], MASK, FRONT);
        assert_eq!([0, 1, 2].map(of), [true, false, false]);
        assert!(!opens(&board, &board.pads[0], MASK, Side::Back));
    }

    #[test]
    fn openings_drawn_over_a_pad() {
        let bare = pad("rect", &["F.Cu"]);
        let mut board = layout(vec![bare.clone()]);
        assert!(!Openings::of(&board, MASK, FRONT).over(&bare));
        let rect = |from: (f64, f64), to: (f64, f64), filled| Shape {
            layer: kicad::layer("F.Mask"),
            geom: Geom::Rect(pt_mm(from.0, from.1), pt_mm(to.0, to.1)),
            width: 0,
            filled,
        };
        // Beside the pad, and a line around it
        board.graphics = vec![
            rect((2.0, 0.0), (3.0, 1.0), true),
            rect((-2.0, -2.0), (2.0, 2.0), false),
        ];
        assert!(!Openings::of(&board, MASK, FRONT).over(&bare));
        board.graphics = vec![rect((-2.0, -2.0), (2.0, 2.0), true)];
        assert!(Openings::of(&board, MASK, FRONT).over(&bare));
        assert!(!Openings::of(&board, MASK, Side::Back).over(&bare));
    }

    #[test]
    fn ratios_of_an_opening() {
        let of = |shape: &str, size: (f64, f64)| {
            let mut p = pad(shape, &["F.Paste"]);
            p.size = pt_mm(size.0, size.1);
            Aperture::shaped(&p, [0.0; 2]).unwrap()
        };
        // The opening of TI SLUA271, section 4.3: 0.23 by 0.8 mm in a stencil of 0.125 mm
        let lead = of("rect", (0.23, 0.8));
        assert!((lead.area_ratio(0.125) - 0.715).abs() < 0.001);
        assert!(lead.thickest(0.66, 1.5) > 0.125);
        // A circle and a square of one width have one area ratio: a quarter of the width over the thickness
        for shape in ["rect", "circle"] {
            let ball = of(shape, (0.25, 0.25));
            assert!((ball.area_ratio(0.1) - 0.625).abs() < 1e-9, "{shape}");
            assert!((ball.thickest(0.66, 1.5) - 0.0947).abs() < 1e-4);
        }
        // Of a long slit the aspect ratio decides
        assert!((of("rect", (0.15, 9.0)).thickest(0.66, 1.5) - 0.1).abs() < 1e-9);
        let oval = of("oval", (2.0, 1.0));
        assert!((oval.area - (1.0 + FRAC_PI_4)).abs() < 1e-9);
        assert!((oval.perimeter - (2.0 + 2.0 * FRAC_PI_2)).abs() < 1e-9);
        let mut closed = pad("rect", &["F.Cu", "F.Paste"]);
        closed.solder_paste_ratio = Some(-0.5);
        let board = layout(vec![closed, pad("custom", &["F.Paste"])]);
        assert!(board.pads.iter().all(|p| Aperture::of(&board, p).is_none()));
    }

    #[test]
    fn openings_that_touch_are_one() {
        let mut beside = pad("rect", &["F.Paste"]);
        beside.at = pt_mm(1.0, 0.0);
        let mut apart = pad("rect", &["F.Paste"]);
        apart.at = pt_mm(3.0, 0.0);
        let board = layout(vec![pad("rect", &["F.Paste"]), beside, apart]);
        let merged = merged_openings(&board, &board.footprints[0], FRONT);
        assert_eq!(merged, [PadId(0), PadId(1)]);
    }

    #[test]
    fn copper_that_leaves_a_pad() {
        let top = kicad::role("F.Cu");
        let mut board = layout(vec![pad("rect", &["F.Cu"])]);
        board.tracks.push(Track {
            layer: kicad::layer("F.Cu"),
            start: pt_mm(0.0, 0.0),
            mid: None,
            end: pt_mm(3.0, 0.0),
            width: 200_000,
            net_name: Some("/A".into()),
        });
        let edge = BoardCopper::of(&board).edge(PadId(0), top).unwrap();
        assert!((edge.length - 3e6).abs() < 1.0, "{edge:?}");
        assert!((edge.joined - 2e5).abs() < 2.1e4, "{edge:?}");
        // A pour over the right half of the pad: the track inside it is not counted again
        let corners = [(0.0, -5.0), (5.0, -5.0), (5.0, 5.0), (0.0, 5.0)];
        let corners = corners.map(|(x, y)| pt_mm(x, y));
        board.zones.push(Zone {
            name: None,
            net_name: Some("/A".into()),
            layers: kicad::layer_sets(&["F.Cu"]),
            outline: corners.to_vec(),
            priority: 0,
            connect_pads: "solid".into(),
            clearance: None,
            min_thickness: None,
            thermal_gap: None,
            thermal_bridge_width: None,
            keepout: Vec::new(),
            filled: true,
            fills: ZoneFill::new(kicad::layer("F.Cu"), &corners)
                .into_iter()
                .collect(),
        });
        let edge = BoardCopper::of(&board).edge(PadId(0), top).unwrap();
        assert!((edge.share() - 0.5).abs() < 0.01, "{edge:?}");
        let back = BoardCopper::of(&board).edge(PadId(0), kicad::role("B.Cu"));
        assert!(back.is_some_and(|e| e.joined == 0.0));
    }

    #[test]
    fn another_pad_or_net_beside_a_pad() {
        let top = kicad::role("F.Cu");
        let joined = |change: &dyn Fn(&mut Pad)| {
            let mut other = pad("rect", &["F.Cu"]);
            change(&mut other);
            let board = layout(vec![pad("rect", &["F.Cu"]), other]);
            BoardCopper::of(&board).edge(PadId(0), top).unwrap().joined
        };
        // It touches the right end of the pad, 0.5 mm long; then it is turned, its middle 0.75 mm off
        assert!((joined(&|p| p.at = pt_mm(1.0, 0.0)) - 5e5).abs() < 4e4);
        let turned = |p: &mut Pad| {
            p.at = pt_mm(0.0, 0.75);
            p.rotation = 90.0;
        };
        assert!((joined(&turned) - 5e5).abs() < 4e4);
        // Its shape is 2 mm off its middle and reaches the pad from there
        let offset = |p: &mut Pad| {
            p.at = pt_mm(3.0, 0.0);
            p.details.drill_offset = Some(pt_mm(-2.0, 0.0));
        };
        assert!((joined(&offset) - 5e5).abs() < 4e4);
        assert_eq!(joined(&|p| p.at = pt_mm(5.0, 0.0)), 0.0);
        let mut board = layout(vec![pad("rect", &["F.Cu"])]);
        board.tracks.push(Track {
            layer: kicad::layer("F.Cu"),
            start: pt_mm(0.0, 0.0),
            mid: None,
            end: pt_mm(3.0, 0.0),
            width: 200_000,
            net_name: Some("/B".into()),
        });
        let edge = BoardCopper::of(&board).edge(PadId(0), top).unwrap();
        assert_eq!(edge.joined, 0.0, "a track of another net");
    }

    /// Four spokes of 0.5 mm leave little of the edge of an 0402 pad free
    #[test]
    fn wide_spokes_on_a_small_pad() {
        let mut small = pad("rect", &["F.Cu"]);
        small.size = pt_mm(0.56, 0.62);
        let mut board = layout(vec![small]);
        for end in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            board.tracks.push(Track {
                layer: kicad::layer("F.Cu"),
                start: pt_mm(0.0, 0.0),
                mid: None,
                end: pt_mm(end.0, end.1),
                width: 500_000,
                net_name: Some("/A".into()),
            });
        }
        let edge = BoardCopper::of(&board)
            .edge(PadId(0), kicad::role("F.Cu"))
            .unwrap();
        assert!((edge.share() - 0.85).abs() < 0.04, "{edge:?}");
    }
}
