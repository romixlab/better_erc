//! How near a track comes to what disturbs it: another net's copper on its own layer or through the board, or a part
//! above it, with no plane between; how far apart two pads are along the copper; how much copper a net has

use super::copper::{Copper, nearest, pad_copper, pads_gap};
use super::graph::BoardCopper;
use super::planes::{NotFilled, pour_name};
use super::{NM_PER_MM, distance};
use draw_check::Rect;
use erc_model::NetId;
use erc_model::layout::{LayerRole, PadId, Pt, Side, Track};
use std::collections::BTreeMap;
use std::ops::Range;

/// The pitch of the places looked at along a track, nm
const PITCH_NM: f64 = 200_000.0;

/// Tracks of one net close to the copper of another, or under a part
#[derive(Clone, Debug, PartialEq)]
pub struct Close {
    /// The layer of the tracks
    pub layer: LayerRole,
    /// The layer of the other copper, or of the part
    pub other: LayerRole,
    /// How much of the tracks is close, nm
    pub length: f64,
    /// Seen from above, from edge to edge where they are closest, nm; 0 where one lies over the other
    pub gap: f64,
    /// Where that is on the tracks
    pub at: Pt,
}

/// The middle of each piece of a track, no longer than the pitch, with the length of the piece
fn middles(track: &Track) -> Vec<(Pt, f64)> {
    let points = Copper::track(track).points;
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = distance(a, b);
        if length <= 0.0 {
            continue;
        }
        let count = (length / PITCH_NM).ceil().max(1.0);
        let along = |from: i64, to: i64, share: f64| from + ((to - from) as f64 * share) as i64;
        out.extend((0..count as u32).map(|i| {
            let share = (f64::from(i) + 0.5) / count;
            let at = Pt::new(along(a.x, b.x, share), along(a.y, b.y, share));
            (at, length / count)
        }));
    }
    out
}

impl BoardCopper<'_> {
    /// Whether a plane lies between two layers at a place: a filled pour of none of the nets `but`. Copper on the two
    /// layers themselves is not between them.
    ///
    /// # Errors
    ///
    /// The zone that would be the plane is not filled.
    pub fn screened(
        &self,
        a: LayerRole,
        b: LayerRole,
        at: Pt,
        but: &[&str],
    ) -> Result<bool, NotFilled> {
        let (Some(a), Some(b)) = (self.rank(a), self.rank(b)) else {
            return Ok(false);
        };
        self.poured(a.min(b) + 1..a.max(b), at, but)
    }

    /// Whether a filled pour of none of the nets `but` is at a place on one of the layers with these ranks
    fn poured(&self, ranks: Range<usize>, at: Pt, but: &[&str]) -> Result<bool, NotFilled> {
        let mut unfilled = None;
        for layer in self.layers.iter().take(ranks.end).skip(ranks.start) {
            let pours = self.pours_on(layer.role).iter().map(|i| &self.pours[*i]);
            for pour in pours {
                let net = pour.zone.net_name.as_deref().unwrap_or_default();
                if but.contains(&net) || !pour.area.holds(at) {
                    continue;
                }
                if pour.filled {
                    return Ok(true);
                }
                unfilled = Some(pour_name(pour).to_owned());
            }
        }
        unfilled.map_or(Ok(false), |zone| Err(NotFilled { zones: vec![zone] }))
    }

    /// The tracks of `net` that have copper of `other` within `within` nm of their edge, seen from above, on their own
    /// layer or on another one with no plane between, by the two layers
    ///
    /// # Errors
    ///
    /// A zone that could be a plane between them, or one of `other`, is not filled.
    pub fn close_to(&self, net: NetId, other: NetId, within: f64) -> Result<Vec<Close>, NotFilled> {
        let (Some(own), Some(name)) = (self.net_name(net), self.net_name(other)) else {
            return Ok(Vec::new());
        };
        let items = self.items(name);
        let mut out = Vec::new();
        for layer in &self.layers {
            let tracks = items.tracks.iter().map(|i| &self.layout.tracks[*i]);
            let mut pieces: Vec<Copper> = tracks
                .filter(|t| t.layer.role == layer.role)
                .map(Copper::track)
                .collect();
            let pads = items.pads.iter().map(|id| self.layout.pad(*id));
            pieces.extend(pads.filter(|p| p.on(layer.role)).flat_map(pad_copper));
            let vias = items.vias.iter().map(|i| &self.layout.vias[*i]);
            pieces.extend(vias.filter(|v| v.on(layer.role)).map(Copper::via));
            let pours = items.pours.iter().map(|i| &self.pours[*i]);
            let pours: Vec<_> = pours.filter(|p| p.layer.role == layer.role).collect();
            if let Some(pour) = pours.iter().find(|p| !p.filled) {
                let zones = vec![pour_name(pour).to_owned()];
                return Err(NotFilled { zones });
            }
            let gap = |at: Pt, half: f64| {
                let point = Copper::point(at);
                let of_piece = nearest(std::slice::from_ref(&point), &pieces).map(|n| n.gap);
                let of_pour = pours.iter().filter_map(|p| {
                    let near = p.area.nearest(&point, within + half)?;
                    Some(near.gap)
                });
                let least = of_piece.into_iter().chain(of_pour).min_by(f64::total_cmp)?;
                Some((least - half).max(0.0))
            };
            let shielded = |on: LayerRole, at: Pt| self.screened(on, layer.role, at, &[own, name]);
            out.extend(self.stretches_near(own, layer.role, within, &gap, &shielded)?);
        }
        Ok(out)
    }

    /// The tracks of `net` under `cover`, the outline of a part on `side` of the board, with no plane between. A pour
    /// on the part's own layer is between the part and the tracks on the other layers; one of the nets `noisy` is no
    /// shield.
    ///
    /// # Errors
    ///
    /// A zone that could be a plane between them is not filled.
    pub fn under(
        &self,
        net: NetId,
        cover: &Copper,
        side: Side,
        noisy: &[NetId],
    ) -> Result<Vec<Close>, NotFilled> {
        let Some(own) = self.net_name(net) else {
            return Ok(Vec::new());
        };
        let outer = self
            .layers
            .iter()
            .find(|l| l.role.side() == Some(side))
            .map(|l| l.role);
        let Some(outer) = outer else {
            return Ok(Vec::new());
        };
        let gap = |at: Pt, _: f64| Some(Copper::point(at).nearest(cover)?.gap.max(0.0));
        let noisy = noisy.iter().filter_map(|n| self.net_name(*n));
        let but: Vec<&str> = noisy.chain([own]).collect();
        let shielded = |on: LayerRole, at: Pt| {
            let (Some(part), Some(track)) = (self.rank(outer), self.rank(on)) else {
                return Ok(false);
            };
            let between = if part <= track {
                part..track
            } else {
                track + 1..part + 1
            };
            self.poured(between, at, &but)
        };
        self.stretches_near(own, outer, 0.0, &gap, &shielded)
    }

    /// The tracks of the net `own` whose places have `gap` at most `within` and are not shielded from the layer
    /// `other`. `gap` takes a place and half the width of the track there, `shielded` the layer of the track and the
    /// place.
    fn stretches_near(
        &self,
        own: &str,
        other: LayerRole,
        within: f64,
        gap: &dyn Fn(Pt, f64) -> Option<f64>,
        shielded: &dyn Fn(LayerRole, Pt) -> Result<bool, NotFilled>,
    ) -> Result<Vec<Close>, NotFilled> {
        let mut found: BTreeMap<LayerRole, Close> = BTreeMap::new();
        for track in self
            .items(own)
            .tracks
            .iter()
            .map(|i| &self.layout.tracks[*i])
        {
            let layer = track.layer.role;
            for (at, share) in middles(track) {
                let Some(gap) = gap(at, track.width as f64 / 2.0).filter(|g| *g <= within) else {
                    continue;
                };
                if shielded(layer, at)? {
                    continue;
                }
                let entry = found.entry(layer).or_insert(Close {
                    layer,
                    other,
                    length: 0.0,
                    gap,
                    at,
                });
                entry.length += share;
                if gap < entry.gap {
                    (entry.gap, entry.at) = (gap, at);
                }
            }
        }
        Ok(found.into_values().collect())
    }

    /// From the edge of one pad to the edge of another along the copper that joins them, nm. Where none joins them, or
    /// a zone on the way is not filled, and wherever the copper is shorter by the corners it cuts: straight.
    pub fn reach(&self, from: PadId, to: PadId) -> f64 {
        let (a, b) = (self.layout.pad(from), self.layout.pad(to));
        let gap = pads_gap(a, b).max(0.0);
        let Some(net) = a.net.filter(|net| b.net == Some(*net)) else {
            return gap;
        };
        let inside = distance(a.at, b.at) - gap;
        self.path(net, from, to)
            .filter(|p| !p.by_outline)
            .map_or(gap, |p| (p.length - inside).max(gap))
    }

    /// The copper of a net on all layers together, mm², to about 2 %; `None` where one of its zones is not filled, or
    /// it has no copper
    pub fn net_mm2(&self, net: NetId) -> Option<f64> {
        let items = self.items(self.net_name(net)?);
        if items.pours.iter().any(|i| !self.pours[*i].filled) {
            return None;
        }
        let tracks = items.tracks.iter().map(|i| &self.layout.tracks[*i]);
        let pads = items.pads.iter().map(|id| self.layout.pad(*id));
        let pieces = tracks.map(Copper::track).chain(pads.flat_map(pad_copper));
        let boxes = pieces.filter_map(|c| c.bbox());
        let pours = items.pours.iter().map(|i| self.pours[*i].area.bbox());
        let whole = boxes.chain(pours).reduce(Rect::union)?;
        let middle = whole.center();
        let radius = distance(middle, whole.max) + NM_PER_MM / 10.0;
        let layers = self.layers.iter();
        Some(
            layers
                .map(|l| self.copper_around(net, l.role, middle, radius))
                .sum(),
        )
    }
}
