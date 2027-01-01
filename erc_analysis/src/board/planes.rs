//! The planes beside a track: which copper lies above and below it at each place, the gaps and edges it crosses, and
//! where a path changes the plane its return current flows in

use super::copper::{Pour, is_teardrop};
use super::distance;
use super::graph::BoardCopper;
use super::path::{Hole, Path, Stretch};
use erc_model::layout::{Layer, LayerRole, Pt, Via};
use std::collections::BTreeSet;
use std::fmt;

/// A layer is the plane of a stretch when its pours lie under at least this share of it
const PLANE_SHARE: f64 = 0.5;

/// Zones whose copper is not known: never filled, or filled before the copper around them changed
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotFilled {
    /// By net or name
    pub zones: Vec<String>,
}

impl fmt::Display for NotFilled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "zones not filled as the board is now: {}",
            self.zones.join(", ")
        )
    }
}

impl std::error::Error for NotFilled {}

/// The plane on one side of a stretch of a track
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    pub layer: Layer,
    /// From the track to it, nm; `None` where the stackup does not state it
    pub height: Option<f64>,
    /// The pours that lie along the stretch, in order, by index in [`BoardCopper::pours`]
    pub pours: Vec<usize>,
    /// Where the stretch has none of its copper beside it, in order
    pub breaks: Vec<Break>,
}

/// A piece of a stretch without the plane beside it. Two pours that touch without a gap between the places looked at
/// make a break without length.
#[derive(Clone, Debug, PartialEq)]
pub struct Break {
    /// From the start of the path, nm
    pub along: f64,
    /// nm, to about 0.1 mm
    pub length: f64,
    /// The middle of it on the track
    pub at: Pt,
    /// The pour before it and the one after it; `None` where the stretch begins or ends without the plane
    pub sides: [Option<usize>; 2],
}

/// What a track crosses there
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crossing {
    /// A slot or a row of openings in one pour, or a gap between two of one net
    Gap,
    /// From a pour of one net to one of another
    Split,
    /// It leaves the plane and does not come back, or starts outside it
    Edge,
}

/// The planes above and below a stretch; `None` where no layer there has one
#[derive(Clone, Debug, PartialEq)]
pub struct Beside {
    pub stretch: Stretch,
    pub above: Option<Plane>,
    pub below: Option<Plane>,
}

impl Beside {
    /// The planes, the nearer one first
    pub fn planes(&self) -> Vec<&Plane> {
        let mut out: Vec<&Plane> = self.above.iter().chain(&self.below).collect();
        out.sort_by(|a, b| {
            let height = |p: &Plane| p.height.unwrap_or(f64::INFINITY);
            height(a).total_cmp(&height(b))
        });
        out
    }

    /// Whether the plane on the other side of the track goes on where `broken` has a gap, so that the return current
    /// has a way. One more than `height_ratio_max` times as far from the track carries too little of it; a height that
    /// the stackup does not state counts as near.
    pub fn covered(&self, broken: &Plane, gap: &Break, height_ratio_max: f64) -> bool {
        let end = gap.along + gap.length;
        let is_near = |p: &Plane| match (p.height, broken.height) {
            (Some(other), Some(own)) => other <= own * height_ratio_max,
            _ => true,
        };
        let mut others = self
            .planes()
            .into_iter()
            .filter(|p| p.layer != broken.layer && is_near(p));
        others.any(|p| {
            p.breaks
                .iter()
                .all(|b| b.along > end || b.along + b.length < gap.along)
        })
    }
}

/// A change of layer after which a path runs along other planes
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub hole: Hole,
    pub at: Pt,
    /// From the start of the path, nm
    pub along: f64,
    /// The planes beside the path before and after it, the nearer first: layer, and the pour next to the hole
    pub from: Vec<(Layer, usize)>,
    pub to: Vec<(Layer, usize)>,
}

impl<'l> BoardCopper<'l> {
    /// The pour of a layer over a place, by index, teardrops left out
    pub fn pour_at(&self, layer: LayerRole, at: Pt) -> Option<usize> {
        self.pour_besides(layer, at, None)
    }

    fn pour_besides(&self, layer: LayerRole, at: Pt, own: Option<&str>) -> Option<usize> {
        self.pours_on(layer).iter().copied().find(|i| {
            let pour = &self.pours[*i];
            (own.is_none() || pour.zone.net_name.as_deref() != own) && pour.area.holds(at)
        })
    }

    /// What a break is, by the nets of the pours on its sides
    pub fn crossing(&self, gap: &Break) -> Crossing {
        let net = |i: usize| self.pours[i].zone.net_name.as_deref();
        match gap.sides {
            [Some(a), Some(b)] if net(a) == net(b) => Crossing::Gap,
            [Some(_), Some(_)] => Crossing::Split,
            _ => Crossing::Edge,
        }
    }

    /// The planes along each stretch of a path.
    ///
    /// # Errors
    ///
    /// A zone of the layers beside the path is not filled: where its copper is cannot be told.
    pub fn planes(&self, path: &Path) -> Result<Vec<Beside>, NotFilled> {
        let own = self.net_name(path.net);
        path.stretches()
            .into_iter()
            .map(|stretch| {
                let Some(rank) = self.rank(stretch.layer) else {
                    return Ok(Beside {
                        stretch,
                        above: None,
                        below: None,
                    });
                };
                let above: Vec<usize> = (0..rank).rev().collect();
                let below: Vec<usize> = (rank + 1..self.layers.len()).collect();
                Ok(Beside {
                    above: self.plane(&stretch, &above, own)?,
                    below: self.plane(&stretch, &below, own)?,
                    stretch,
                })
            })
            .collect()
    }

    /// The nearest of `layers` whose pours lie along most of the stretch
    fn plane(
        &self,
        stretch: &Stretch,
        layers: &[usize],
        own: Option<&str>,
    ) -> Result<Option<Plane>, NotFilled> {
        for rank in layers {
            let layer = &self.layers[*rank];
            let over: Vec<Option<usize>> = stretch
                .places
                .iter()
                .map(|(_, at)| self.pour_besides(layer.role, *at, own))
                .collect();
            let unfilled: BTreeSet<String> = over
                .iter()
                .flatten()
                .map(|i| &self.pours[*i])
                .filter(|p| !p.filled)
                .map(|p| pour_name(p).to_owned())
                .collect();
            if !unfilled.is_empty() {
                return Err(NotFilled {
                    zones: unfilled.into_iter().collect(),
                });
            }
            let covered = over.iter().flatten().count();
            if covered == 0 || (covered as f64) < PLANE_SHARE * over.len() as f64 {
                continue;
            }
            let mut pours: Vec<usize> = over.iter().flatten().copied().collect();
            pours.dedup();
            return Ok(Some(Plane {
                layer: layer.clone(),
                height: self.height(stretch.layer, layer.role),
                pours,
                breaks: breaks(&stretch.places, &over),
            }));
        }
        Ok(None)
    }

    /// Where a path changes its layer and then runs along planes of which none was beside it before.
    ///
    /// # Errors
    ///
    /// As [`BoardCopper::planes`].
    pub fn plane_changes(&self, path: &Path) -> Result<Vec<Change>, NotFilled> {
        let beside = self.planes(path)?;
        let mut out = Vec::new();
        for two in beside.windows(2) {
            let [before, after] = two else { continue };
            let Some(start) = before.stretch.places.last() else {
                continue;
            };
            let Some((hole, at)) = after.stretch.hole else {
                continue;
            };
            let last = |b: &Beside| {
                b.planes()
                    .iter()
                    .filter_map(|p| Some((p.layer.clone(), *p.pours.last()?)))
                    .collect::<Vec<_>>()
            };
            let first = |b: &Beside| {
                b.planes()
                    .iter()
                    .filter_map(|p| Some((p.layer.clone(), *p.pours.first()?)))
                    .collect::<Vec<_>>()
            };
            let (from, to) = (last(before), first(after));
            let same = from.iter().any(|(layer, pour)| {
                let net = |i: usize| self.pours[i].zone.net_name.as_deref();
                to.iter().any(|(l, p)| l == layer && net(*p) == net(*pour))
            });
            if !same {
                out.push(Change {
                    hole,
                    at,
                    along: start.0,
                    from,
                    to,
                });
            }
        }
        Ok(out)
    }

    /// The vias whose middle is within `reach` nm of a place, by index, the nearest first
    pub fn vias_near(&self, at: Pt, reach: f64) -> Vec<(usize, f64)> {
        let vias = self.layout.vias.iter().enumerate();
        let mut out: Vec<(usize, f64)> = vias
            .map(|(i, v): (usize, &Via)| (i, distance(v.at, at)))
            .filter(|(_, d)| *d <= reach)
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }

    /// From a place to the outer edge of a pour, nm; openings inside the pour are no edge
    pub fn to_edge(&self, pour: usize, at: Pt) -> f64 {
        self.pours[pour].area.to_rim(at)
    }
}

/// The net or the name of a pour's zone
pub fn pour_name<'l>(pour: &Pour<'l>) -> &'l str {
    let name = pour.zone.net_name.as_deref().or(pour.zone.name.as_deref());
    name.filter(|n| !n.is_empty()).unwrap_or("no net")
}

/// The runs of places without a pour, and the steps from one pour to another
fn breaks(places: &[(f64, Pt)], over: &[Option<usize>]) -> Vec<Break> {
    let mut out = Vec::new();
    let mut before: Option<usize> = None;
    let mut i = 0;
    while i < over.len() {
        if let Some(pour) = over[i] {
            if let Some(last) = before
                && last != pour
                && i > 0
                && over[i - 1].is_some()
            {
                out.push(Break {
                    along: places[i - 1].0,
                    length: 0.0,
                    at: places[i].1,
                    sides: [Some(last), Some(pour)],
                });
            }
            before = Some(pour);
            i += 1;
            continue;
        }
        let end = (i..over.len()).find(|j| over[*j].is_some());
        // From the last place with copper to the next one
        let from = places[i.saturating_sub(1)].0;
        let to = places[end.unwrap_or(over.len() - 1)].0;
        let middle = places.partition_point(|(s, _)| *s < (from + to) / 2.0);
        out.push(Break {
            along: from,
            length: to - from,
            at: places[middle.min(places.len() - 1)].1,
            sides: [before, end.and_then(|j| over[j])],
        });
        i = end.unwrap_or(over.len());
    }
    out
}

/// Whether a pour can be a plane
pub(super) fn is_plane(pour: &Pour) -> bool {
    !is_teardrop(pour.zone)
}
