//! Tracks over each other: those of another net on a layer above or below, with no copper between that shields them

use super::beside::{PARALLEL_SINE, Spot, direction, spots};
use super::copper::Copper;
use super::graph::BoardCopper;
use draw_check::{Rect, Segment};
use erc_model::NetId;
use erc_model::layout::{LayerRole, Pt, Track};
use std::collections::BTreeMap;

/// Tracks of two nets that run along each other on two layers
#[derive(Clone, Debug, PartialEq)]
pub struct Stacked<'l> {
    /// The other net, by the name the board gives it
    pub net: &'l str,
    /// The layer of the first net's tracks, and that of the other net's
    pub layers: [LayerRole; 2],
    /// How much of the first net's tracks run along it, nm
    pub length: f64,
    /// From copper to copper through the board where they are closest, nm, and where that is on the first net
    pub gap: f64,
    pub at: Pt,
}

impl<'l> BoardCopper<'l> {
    /// The tracks of other nets on other layers that run along the tracks of a net with no more than `within` nm
    /// through the board between them, by net and layers. A pour between the two, or around the place on the other
    /// layer, ends the look: one that counts by its outline too, as its copper may be there. Layers between which
    /// the stackup states no height are left out.
    pub fn stacked(&self, net: NetId, within: f64) -> Vec<Stacked<'l>> {
        let Some(own) = self.net_name(net) else {
            return Vec::new();
        };
        let mut found: BTreeMap<(&'l str, [LayerRole; 2]), Stacked<'l>> = BTreeMap::new();
        for track in self
            .items(own)
            .tracks
            .iter()
            .map(|i| &self.layout.tracks[*i])
        {
            let (Some(rank), Some(bbox)) =
                (self.rank(track.layer.role), Copper::track(track).bbox())
            else {
                continue;
            };
            let near = bbox.grown(within.max(0.0).ceil() as i64);
            let above: Vec<usize> = (0..rank).rev().collect();
            let below: Vec<usize> = (rank + 1..self.layers.len()).collect();
            for ranks in [above, below] {
                let mut open = spots(track);
                for other in ranks.into_iter().map(|r| self.layers[r].role) {
                    let height = self.height(track.layer.role, other);
                    let Some(height) = height.filter(|h| *h <= within) else {
                        break;
                    };
                    for (spot, name, gap) in self.across(own, track, &open, other, near, height) {
                        if gap > within {
                            continue;
                        }
                        let layers = [track.layer.role, other];
                        let entry = found.entry((name, layers)).or_insert(Stacked {
                            net: name,
                            layers,
                            length: 0.0,
                            gap,
                            at: spot.at,
                        });
                        entry.length += spot.share;
                        if gap < entry.gap {
                            (entry.gap, entry.at) = (gap, spot.at);
                        }
                    }
                    open.retain(|spot| self.pour_at(other, spot.at).is_none());
                }
            }
        }
        found.into_values().collect()
    }

    /// At each place of a track the other nets with a track along it on a layer `height` nm away, each with its gap
    fn across<'s>(
        &self,
        own: &str,
        track: &Track,
        spots: &'s [Spot],
        layer: LayerRole,
        near: Rect,
        height: f64,
    ) -> Vec<(&'s Spot, &'l str, f64)> {
        let others: Vec<(&'l Track, &'l str, Copper)> = self
            .tracks_in(layer, near)
            .filter_map(|t| Some((t, t.net_name.as_deref()?)))
            .filter(|(_, name)| !name.is_empty() && *name != own)
            .map(|(t, name)| (t, name, Copper::track(t)))
            .collect();
        let mut out = Vec::new();
        for spot in spots {
            let mut here: BTreeMap<&'l str, f64> = BTreeMap::new();
            for (t, name, copper) in &others {
                for two in copper.points.windows(2) {
                    let edge = Segment::new(two[0], two[1]);
                    let is_along = direction(edge).is_some_and(|d| {
                        (d.0 * spot.dir.1 - d.1 * spot.dir.0).abs() <= PARALLEL_SINE
                    });
                    if is_along {
                        let beside =
                            edge.distance_to(spot.at) - (track.width + t.width) as f64 / 2.0;
                        let gap = beside.max(0.0).hypot(height);
                        let least = here.entry(name).or_insert(gap);
                        *least = least.min(gap);
                    }
                }
            }
            out.extend(here.into_iter().map(|(name, gap)| (spot, name, gap)));
        }
        out
    }
}
