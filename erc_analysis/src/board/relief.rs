//! Thermal relief as the copper has it: how wide the fill of a zone joins a pad, whatever the settings say. Lines
//! around the pad at growing distances are walked; the one over the least copper of the fill crosses the spokes, or
//! the narrowest place behind them.

use super::copper::{Area, Copper, Groups, measured_copper, nearest};
use super::{NM_PER_MM, distance};
use erc_model::layout::{LayerRole, Pad, Pt};
use std::f64::consts::TAU;

/// How far from the pad's copper the nearest line around it runs, from each to the next, and how many there are: up
/// to 0.95 mm, past the gap of any usual thermal relief
const LINE_FIRST_NM: f64 = 0.05 * NM_PER_MM;
const LINE_STEP_NM: f64 = 0.1 * NM_PER_MM;
const LINES: u32 = 10;

/// The distance between the places on a line, nm
const PITCH_NM: f64 = 20_000.0;

/// How much nearer to the pad than its line a place may be, nm: the places are whole nanometres
const ROUNDING_NM: f64 = 3.0;

/// A pad is joined solidly when the fill covers more than this share of every line around it
const SOLID_SHARE: f64 = 0.5;

/// The curve of the IPC-2221 charts, I = k · ΔT^0.44 · A^0.725, with I in A, ΔT in °C and A in square mils
const OUTER_K: f64 = 0.048;
const INNER_K: f64 = 0.024;
const RISE_EXPONENT: f64 = 0.44;
const AREA_EXPONENT: f64 = 0.725;
const NM_PER_MIL: f64 = 25_400.0;

/// The current that copper of this cross section carries at a rise in temperature by the charts of IPC-2221, A: a
/// long track on an outer layer, or one on an inner layer
pub fn carries(section_nm2: f64, layer: LayerRole, rise: f64) -> f64 {
    let k = if layer.side().is_some() {
        OUTER_K
    } else {
        INNER_K
    };
    let mil2 = section_nm2 / (NM_PER_MIL * NM_PER_MIL);
    k * rise.max(0.0).powf(RISE_EXPONENT) * mil2.max(0.0).powf(AREA_EXPONENT)
}

/// How a fill joins a pad
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tie {
    /// The width of all copper between the pad and the rest of the fill, nm, to about 20 µm for each spoke
    pub width: f64,
    /// In how many pieces: the spokes; 1 for a solid joint
    pub spokes: usize,
    /// The width as a share of the line around the pad
    pub share: f64,
}

impl Tie {
    /// Whether the fill reaches the pad all around, or nearly so
    pub fn is_solid(&self) -> bool {
        self.share > SOLID_SHARE
    }
}

/// The lines around a pad, each as places with the length each stands for, nm
pub struct Lines(Vec<Vec<(Pt, f64)>>);

impl Lines {
    /// `None` for a pad whose copper is not known as a whole: a shape for each layer, or one drawn with arcs
    pub fn around(pad: &Pad) -> Option<Lines> {
        let copper = measured_copper(pad).filter(|c| !c.is_empty())?;
        let lines = (0..LINES).map(|i| line(&copper, LINE_FIRST_NM + LINE_STEP_NM * f64::from(i)));
        Some(Lines(lines.collect()))
    }

    /// How a fill joins the pad; `None` where it does not
    pub fn tie(&self, fill: &Area) -> Option<Tie> {
        let held = self.0.iter().map(|places| {
            let inside: Vec<(Pt, f64)> = places
                .iter()
                .copied()
                .filter(|(at, _)| fill.holds(*at))
                .collect();
            let width: f64 = inside.iter().map(|(_, length)| length).sum();
            let whole: f64 = places.iter().map(|(_, length)| length).sum();
            (width, whole, inside)
        });
        let (width, whole, inside) = held.min_by(|a, b| a.0.total_cmp(&b.0))?;
        if width <= 0.0 {
            return None;
        }
        let share = width / whole;
        Some(Tie {
            width,
            spokes: if share > SOLID_SHARE {
                1
            } else {
                pieces(&inside)
            },
            share,
        })
    }
}

/// The line around pieces of copper at a distance from them, nm
fn line(copper: &[Copper], away: f64) -> Vec<(Pt, f64)> {
    let mut out = Vec::new();
    for piece in copper {
        let radius = piece.radius as f64 + away;
        let turns = (TAU * radius / PITCH_NM).ceil().max(1.0) as u32;
        let shifted =
            |p: Pt, x: f64, y: f64| Pt::new(p.x + x.round() as i64, p.y + y.round() as i64);
        for p in &piece.points {
            out.extend((0..turns).map(|i| {
                let angle = TAU * f64::from(i) / f64::from(turns);
                let at = shifted(*p, radius * angle.cos(), radius * angle.sin());
                (at, TAU * radius / f64::from(turns))
            }));
        }
        let closing = (piece.points.last().copied().filter(|_| piece.closed))
            .zip(piece.points.first().copied());
        let edges = piece.points.windows(2).map(|p| (p[0], p[1]));
        for (a, b) in edges.chain(closing) {
            let length = distance(a, b);
            if length == 0.0 {
                continue;
            }
            let (x, y) = ((b.x - a.x) as f64 / length, (b.y - a.y) as f64 / length);
            let count = (length / PITCH_NM).ceil().max(1.0) as u32;
            let step = length / f64::from(count);
            for i in 0..count {
                let along = step * (f64::from(i) + 0.5);
                for side in [radius, -radius] {
                    let at = shifted(a, x * along - y * side, y * along + x * side);
                    out.push((at, step));
                }
            }
        }
    }
    // What lies nearer to another part of the copper is not on the line around the whole
    out.retain(|(at, _)| {
        nearest(&[Copper::point(*at)], copper).is_some_and(|n| n.gap >= away - ROUNDING_NM)
    });
    out
}

/// In how many pieces places on a line hang together
fn pieces(places: &[(Pt, f64)]) -> usize {
    let mut groups = Groups::new(places.len());
    for (i, (a, _)) in places.iter().enumerate() {
        for (j, (b, _)) in places.iter().enumerate().skip(i + 1) {
            if distance(*a, *b) <= 2.0 * PITCH_NM {
                groups.join(i, j);
            }
        }
    }
    (0..places.len()).filter(|i| groups.of(*i) == *i).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::layout::{Depth, FootprintId, PadDetails};
    use erc_model::pt_mm;

    fn pad(shape: &str, size: (f64, f64)) -> Pad {
        Pad {
            footprint: FootprintId::from_index(0),
            number: "1".into(),
            kind: "thru_hole".into(),
            shape: shape.into(),
            at: pt_mm(0.0, 0.0),
            rotation: 0.0,
            size: pt_mm(size.0, size.1),
            drill: Some(pt_mm(1.0, 1.0)),
            layers: Vec::new(),
            net_name: None,
            net: None,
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

    fn fill(corners: &[(f64, f64)]) -> Area {
        Area::new(corners.iter().map(|(x, y)| pt_mm(*x, *y)).collect()).unwrap()
    }

    /// A plane of 10 by 10 mm with a square opening of 2.7 mm around the origin, joined to the rim by a slit, and
    /// four spokes of 0.5 mm that reach 0.8 mm from the middle
    fn spoked() -> Area {
        fill(&[
            (-5.0, 0.0),
            (-0.8, 0.0),
            (-0.8, 0.25),
            (-1.35, 0.25),
            (-1.35, 1.35),
            (-0.25, 1.35),
            (-0.25, 0.8),
            (0.25, 0.8),
            (0.25, 1.35),
            (1.35, 1.35),
            (1.35, 0.25),
            (0.8, 0.25),
            (0.8, -0.25),
            (1.35, -0.25),
            (1.35, -1.35),
            (0.25, -1.35),
            (0.25, -0.8),
            (-0.25, -0.8),
            (-0.25, -1.35),
            (-1.35, -1.35),
            (-1.35, -0.25),
            (-0.8, -0.25),
            (-0.8, 0.0),
            (-5.0, 0.0),
            (-5.0, 5.0),
            (5.0, 5.0),
            (5.0, -5.0),
            (-5.0, -5.0),
        ])
    }

    #[test]
    fn spokes_and_solid_joints() {
        for shape in ["circle", "rect"] {
            let lines = Lines::around(&pad(shape, (1.7, 1.7))).unwrap();
            let tie = lines.tie(&spoked()).unwrap();
            assert_eq!(tie.spokes, 4, "{shape}: {tie:?}");
            assert!((tie.width - 2.0e6).abs() < 0.12e6, "{shape}: {tie:?}");
            assert!(!tie.is_solid(), "{shape}: {tie:?}");
            let whole = fill(&[(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)]);
            assert!(lines.tie(&whole).unwrap().is_solid(), "{shape}");
            let away = fill(&[(3.0, -5.0), (5.0, -5.0), (5.0, 5.0), (3.0, 5.0)]);
            assert_eq!(lines.tie(&away), None, "{shape}");
        }
    }

    #[test]
    fn a_line_around_a_pad() {
        // 0.05 mm around an oval of 3 by 1 mm: two sides of 2 mm and a circle of 1.1 mm
        let lines = Lines::around(&pad("oval", (3.0, 1.0))).unwrap();
        let length: f64 = lines.0[0].iter().map(|(_, length)| length).sum();
        let wanted = 4.0e6 + TAU * 0.55e6;
        assert!((length - wanted).abs() < 0.1e6, "{length} {wanted}");
    }

    #[test]
    fn the_charts_of_ipc_2221() {
        // 10 mil of 35 µm copper at 10 °C: about 0.9 A outside and half of it inside
        let section = 254_000.0 * 35_000.0;
        let outer = carries(section, LayerRole::Copper(Depth::TOP), 10.0);
        assert!((0.86..0.91).contains(&outer), "{outer}");
        let inner = Depth::inner(1).expect("a first inner layer");
        let inside = carries(section, LayerRole::Copper(inner), 10.0);
        assert!((outer / inside - 2.0).abs() < 1e-9);
    }
}
