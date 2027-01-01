//! Tracks beside the edge of their plane: how far the copper of a plane goes on to the left and the right of a track

use super::distance;
use super::graph::BoardCopper;
use super::path::PITCH_NM;
use super::planes::{Beside, Plane};
use erc_model::layout::{Layer, LayerRole, Pt};

/// How far apart the places are at which a track is looked at, nm
const SPOT_NM: f64 = 500_000.0;

/// How far apart the places are at which the ground beyond an edge is looked at, nm
const BEYOND_NM: f64 = 200_000.0;

/// What counts as the edge of a plane beside a track
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// From the middle of the track to the edge, at most, nm
    pub within: f64,
    /// How far the plane has to stay away beyond the edge, nm: less is an opening it goes around
    pub opening: f64,
}

/// A piece of a track with the edge of its plane beside it
#[derive(Clone, Debug, PartialEq)]
pub struct AtEdge {
    /// The end of the piece
    pub at: Pt,
    /// nm
    pub length: f64,
    /// From the middle of the track to the edge, nm
    pub off: f64,
    pub plane: Layer,
    /// By index in [`BoardCopper::pours`]
    pub pour: usize,
}

impl BoardCopper<'_> {
    /// The pieces of a stretch that run beside the edge of their plane. The edge is looked for at a right angle to the
    /// track, so a track that runs straight at it has none beside it. Where a second plane is near the track, its
    /// edge has to be there too. Pieces outside the plane are left out.
    pub fn along_edge(&self, beside: &Beside, look: &Look) -> Vec<AtEdge> {
        let planes = beside.near_planes();
        let places = &beside.stretch.places;
        let Some(mut last) = places.first().map(|(along, _)| *along) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, (along, at)) in places.iter().enumerate() {
            let length = along - last;
            if length < SPOT_NM {
                continue;
            }
            last = *along;
            let next = places.get(i + 1).map_or(*at, |(_, p)| *p);
            // A place is there twice where two tracks meet
            let Some(before) = places[..i].iter().rev().map(|(_, p)| *p).find(|p| p != at) else {
                continue;
            };
            let Some(across) = across(before, next) else {
                continue;
            };
            out.extend(
                self.edge_of_all(&planes, *at, across, look)
                    .map(|(plane, pour, off)| AtEdge {
                        at: *at,
                        length,
                        off,
                        plane: plane.layer.clone(),
                        pour,
                    }),
            );
        }
        out
    }

    /// The plane that goes on the farthest beside a place, when all planes there end
    fn edge_of_all<'p>(
        &self,
        planes: &[&'p Plane],
        at: Pt,
        across: (f64, f64),
        look: &Look,
    ) -> Option<(&'p Plane, usize, f64)> {
        let mut farthest: Option<(&Plane, usize, f64)> = None;
        for plane in planes {
            let layer = plane.layer.role;
            let Some(pour) = self
                .pour_at(layer, at)
                .filter(|pour| plane.pours.contains(pour))
            else {
                continue;
            };
            let sides = [across, (-across.0, -across.1)];
            let off = sides
                .iter()
                .filter_map(|way| self.edge_on(layer, pour, at, *way, look))
                .min_by(f64::total_cmp)?;
            if farthest.is_none_or(|(_, _, f)| off > f) {
                farthest = Some((*plane, pour, off));
            }
        }
        farthest
    }

    /// How far it is from a place to where the copper of a pour's net ends, one way
    fn edge_on(
        &self,
        layer: LayerRole,
        pour: usize,
        at: Pt,
        way: (f64, f64),
        look: &Look,
    ) -> Option<f64> {
        let net = self.pours[pour].zone.net_name.as_deref();
        let holds = |off: f64| {
            let p = Pt::new(
                at.x + (way.0 * off).round() as i64,
                at.y + (way.1 * off).round() as i64,
            );
            let there = self.pour_at(layer, p);
            there.is_some_and(|i| self.pours[i].zone.net_name.as_deref() == net)
        };
        let beyond = (look.opening / BEYOND_NM).ceil().max(0.0) as u32;
        let mut off = PITCH_NM;
        while off <= look.within {
            if holds(off) {
                off += PITCH_NM;
                continue;
            }
            let back = (1..=beyond)
                .map(|i| off + f64::from(i) * BEYOND_NM)
                .find(|o| holds(*o));
            match back {
                Some(again) => off = again + PITCH_NM,
                None => return Some(off - PITCH_NM / 2.0),
            }
        }
        None
    }
}

/// A step of one nm at a right angle to the way from one place to another
fn across(from: Pt, to: Pt) -> Option<(f64, f64)> {
    let length = distance(from, to);
    let (dx, dy) = ((to.x - from.x) as f64, (to.y - from.y) as f64);
    (length > 0.0).then(|| (-dy / length, dx / length))
}
