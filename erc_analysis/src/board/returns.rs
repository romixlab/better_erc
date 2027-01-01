//! Where the return current of a track has to change planes, and whether the copper there lets it: the planes on both
//! sides of a hole that count, and the vias and plated holes near it that join two pours.

use super::copper::Groups;
use super::distance;
use super::graph::{BoardCopper, NetCopper, Node};
use super::path::{Hole, Path};
use super::planes::{Beside, NotFilled};
use erc_model::NetId;
use erc_model::layout::{Layer, LayerRole, Pt};

/// Of two planes beside a track the farther one carries a share of the return current that counts when it is at most
/// this many times as far away
pub const FAR_PLANE: f64 = 3.0;

/// A place where a path comes to other planes
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    /// The holes it goes through there, in order; more than one where the pieces between them are short
    pub holes: Vec<(Hole, Pt)>,
    /// The planes that count before and after it, the nearer first: layer, and the pour next to the hole by index in
    /// [`BoardCopper::pours`]
    pub from: Vec<(Layer, usize)>,
    pub to: Vec<(Layer, usize)>,
}

impl Beside {
    /// The planes that carry the return current: the nearest, and the other one where it is not much farther away.
    /// A height that the stackup does not state counts as near.
    pub fn near_planes(&self) -> Vec<&super::planes::Plane> {
        let mut planes = self.planes();
        if let Some(nearest) = planes.first().and_then(|p| p.height) {
            planes.retain(|p| p.height.is_none_or(|h| h <= nearest * FAR_PLANE));
        }
        planes
    }
}

impl BoardCopper<'_> {
    /// The places where a path leaves all planes that carried its return current and comes to others. Pieces
    /// between two holes that are shorter than `shortest` nm are passed over: the openings around the holes say more
    /// of them than the planes do. The first and the last piece count however short they are, as the signal comes from
    /// one plane and ends at the other. Left out are changes where the planes within `reach` nm of the holes cannot be
    /// told: none is there, or copper of a layer in between lies under a part of the way.
    ///
    /// # Errors
    ///
    /// As [`BoardCopper::planes`].
    pub fn turns(&self, path: &Path, shortest: f64, reach: f64) -> Result<Vec<Turn>, NotFilled> {
        let beside = self.planes(path)?;
        let own = self.net_name(path.net);
        let mut out = Vec::new();
        let mut before: Option<&Beside> = None;
        let mut holes: Vec<(Hole, Pt)> = Vec::new();
        for (i, after) in beside.iter().enumerate() {
            holes.extend(after.stretch.hole);
            let is_end = i == 0 || i + 1 == beside.len();
            if !is_end && after.stretch.length() < shortest {
                continue;
            }
            let passed = std::mem::take(&mut holes);
            let Some(last) = before.replace(after).filter(|_| !passed.is_empty()) else {
                continue;
            };
            let leaving: Vec<(f64, Pt)> = last.stretch.places.iter().rev().copied().collect();
            let (Some(from), Some(to)) = (
                self.planes_at_end(last, &leaving, reach, own),
                self.planes_at_end(after, &after.stretch.places, reach, own),
            ) else {
                continue;
            };
            let name = |pour: usize| self.pours[pour].zone.net_name.as_deref();
            let is_kept = from.iter().any(|(layer, pour)| {
                let mut other = to.iter();
                other.any(|(l, p)| l.role == layer.role && name(*p) == name(*pour))
            });
            if !is_kept {
                out.push(Turn {
                    holes: passed,
                    from,
                    to,
                });
            }
        }
        Ok(out)
    }

    /// The planes that count within `reach` nm of one end of a stretch, whose places come from that end on
    fn planes_at_end(
        &self,
        beside: &Beside,
        places: &[(f64, Pt)],
        reach: f64,
        own: Option<&str>,
    ) -> Option<Vec<(Layer, usize)>> {
        let start = places.first()?.0;
        let near: Vec<Pt> = places
            .iter()
            .take_while(|(along, _)| (along - start).abs() <= reach)
            .map(|(_, at)| *at)
            .collect();
        let under = |layer: LayerRole, at: Pt| {
            self.pour_at(layer, at)
                .filter(|i| self.pours[*i].zone.net_name.as_deref() != own)
        };
        let track = self.rank(beside.stretch.layer)?;
        let mut out = Vec::new();
        for plane in beside.near_planes() {
            let rank = self.rank(plane.layer.role)?;
            let between = &self.layers[track.min(rank) + 1..track.max(rank)];
            let is_hidden = between
                .iter()
                .any(|layer| near.iter().any(|at| under(layer.role, *at).is_some()));
            if is_hidden {
                return None;
            }
            let pour = near.iter().find_map(|at| under(plane.layer.role, *at))?;
            out.push((plane.layer.clone(), pour));
        }
        (!out.is_empty()).then_some(out)
    }

    /// The schematic net of a pour; `None` for one whose net has no pad
    pub fn net_of_pour(&self, pour: usize) -> Option<NetId> {
        let name = self.pours[pour].zone.net_name.as_deref()?;
        let mut pads = self.layout.pads.iter();
        pads.find_map(|p| p.net.filter(|_| p.net_name.as_deref() == Some(name)))
    }

    /// How far from `places` the vias and plated holes are that join two pours of a net, if need be over pours on the
    /// layers between them: to the farthest one of the closest way, nm. `None` where nothing joins them.
    pub fn joined_within(&self, net: NetId, pours: [usize; 2], places: &[Pt]) -> Option<f64> {
        let copper = self.net(net)?;
        let [from, to] = [copper.of_pour(pours[0])?, copper.of_pour(pours[1])?];
        let mut taken: Vec<bool> = copper
            .nodes
            .iter()
            .map(|n| matches!(n, Node::Pour(_)))
            .collect();
        let mut groups = Groups::new(copper.nodes.len());
        for link in &copper.links {
            let [a, b] = link.ends;
            if taken[a] && taken[b] {
                groups.join(a, b);
            }
        }
        if groups.of(from) == groups.of(to) {
            return Some(0.0);
        }
        let mut holes: Vec<(f64, usize)> = (0..copper.nodes.len())
            .filter(|n| matches!(copper.nodes[*n], Node::Via(_) | Node::Pad(_)))
            .map(|n| (to_nearest(places, copper.at[n]), n))
            .collect();
        holes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let at = copper.by_node();
        // From the closest hole on, until the two pours hang together
        for (off, node) in holes {
            taken[node] = true;
            for link in &at[node] {
                let far = copper.links[*link].far(node);
                if taken[far] {
                    groups.join(node, far);
                }
            }
            if groups.of(from) == groups.of(to) {
                return Some(off);
            }
        }
        None
    }
}

impl NetCopper<'_> {
    /// The node of a pour
    pub fn of_pour(&self, pour: usize) -> Option<usize> {
        self.nodes.iter().position(|n| *n == Node::Pour(pour))
    }
}

/// From a place to the nearest of `places`, nm
fn to_nearest(places: &[Pt], at: Pt) -> f64 {
    places
        .iter()
        .map(|p| distance(*p, at))
        .fold(f64::INFINITY, f64::min)
}
