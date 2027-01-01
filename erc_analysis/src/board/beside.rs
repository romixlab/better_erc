//! Copper side by side: tracks that run along others, what joins a pad, how much copper lies around a place, and the
//! area of a current loop

use super::copper::{Copper, nearest, pad_copper};
use super::graph::{BoardCopper, Node};
use super::{NM_PER_MM, distance};
use draw_check::{Rect, Segment};
use erc_model::NetId;
use erc_model::layout::{LayerRole, PadId, Pt, Track};
use std::collections::BTreeMap;

/// Two tracks run along each other up to this angle between them, as its sine: 15°
pub(super) const PARALLEL_SINE: f64 = 0.26;

/// The pitch of the places looked at along a track, nm
const PITCH_NM: f64 = 200_000.0;

/// How many places a side of a loop or of an area is looked at, at most
const GRID_MAX: f64 = 200.0;

/// Tracks of two nets that run along each other on one layer
#[derive(Clone, Debug, PartialEq)]
pub struct Along<'l> {
    /// The other net, by the name the board gives it
    pub net: &'l str,
    pub layer: LayerRole,
    /// How much of the first net's tracks run beside it, nm
    pub length: f64,
    /// Edge to edge where they are closest, nm, and where that is on the first net
    pub gap: f64,
    pub at: Pt,
}

/// What joins a pad in copper
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Joined<'l> {
    pub tracks: Vec<&'l Track>,
    /// By index in [`BoardCopper::pours`]
    pub pours: Vec<usize>,
    /// Vias in the pad or touching it, by index in [`erc_model::layout::Layout::vias`]
    pub vias: Vec<usize>,
}

/// The loop of a current through pads and the copper between them, seen from above
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    /// Inside the way of the current, mm². Of a loop that goes down to another layer and back right under itself this
    /// is small, and its height counts instead.
    pub mm2: f64,
    /// The way round, nm
    pub length: f64,
    /// It goes through a zone that counts by its outline
    pub by_outline: bool,
}

/// A point and the direction of a track there
pub(super) struct Spot {
    pub at: Pt,
    pub dir: (f64, f64),
    /// The length it stands for, nm
    pub share: f64,
}

pub(super) fn direction(s: Segment) -> Option<(f64, f64)> {
    let length = distance(s.a, s.b);
    let d = |a: i64, b: i64| (b - a) as f64 / length;
    (length > 0.0).then(|| (d(s.a.x, s.b.x), d(s.a.y, s.b.y)))
}

/// The places looked at along a track, each in the middle of its share
pub(super) fn spots(track: &Track) -> Vec<Spot> {
    let points = Copper::track(track).points;
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let edge = Segment::new(pair[0], pair[1]);
        let Some(dir) = direction(edge) else { continue };
        let length = distance(edge.a, edge.b);
        let count = (length / PITCH_NM).ceil().max(1.0);
        out.extend((0..count as u32).map(|i| {
            let along = (f64::from(i) + 0.5) * length / count;
            Spot {
                at: Pt::new(
                    edge.a.x + (dir.0 * along).round() as i64,
                    edge.a.y + (dir.1 * along).round() as i64,
                ),
                dir,
                share: length / count,
            }
        }));
    }
    out
}

impl<'l> BoardCopper<'l> {
    /// The tracks of other nets on the same layer that run along the tracks of a net with no more than `within` nm
    /// between their edges, by net and layer
    pub fn along(&self, net: NetId, within: f64) -> Vec<Along<'l>> {
        let Some(own) = self.net_name(net) else {
            return Vec::new();
        };
        let mut found: BTreeMap<(&'l str, LayerRole), Along<'l>> = BTreeMap::new();
        let mine = self
            .items(own)
            .tracks
            .iter()
            .map(|i| &self.layout.tracks[*i]);
        for track in mine {
            let Some(bbox) = Copper::track(track).bbox() else {
                continue;
            };
            let near = bbox.grown(within.max(0.0).ceil() as i64);
            let others: Vec<(&'l Track, &'l str, Copper)> = self
                .tracks_in(track.layer.role, near)
                .filter_map(|t| Some((t, t.net_name.as_deref()?)))
                .filter(|(_, name)| !name.is_empty() && *name != own)
                .map(|(t, name)| (t, name, Copper::track(t)))
                .collect();
            for spot in spots(track) {
                // The closest track of each net at this place
                let mut here: BTreeMap<&'l str, f64> = BTreeMap::new();
                for (t, name, copper) in &others {
                    let edges = copper.points.windows(2).map(|p| Segment::new(p[0], p[1]));
                    for edge in edges {
                        let gap = edge.distance_to(spot.at) - (track.width + t.width) as f64 / 2.0;
                        let along = direction(edge).is_some_and(|d| {
                            (d.0 * spot.dir.1 - d.1 * spot.dir.0).abs() <= PARALLEL_SINE
                        });
                        if gap <= within && along {
                            let least = here.entry(name).or_insert(gap);
                            *least = least.min(gap);
                        }
                    }
                }
                for (name, gap) in here {
                    let layer = track.layer.role;
                    let entry = found.entry((name, layer)).or_insert(Along {
                        net: name,
                        layer,
                        length: 0.0,
                        gap,
                        at: spot.at,
                    });
                    entry.length += spot.share;
                    if gap < entry.gap {
                        (entry.gap, entry.at) = (gap, spot.at);
                    }
                }
            }
        }
        found.into_values().collect()
    }

    /// What joins a pad; empty for one without a net
    pub fn joined(&self, pad: PadId) -> Joined<'l> {
        let mut out = Joined::default();
        let copper = self.layout.pad(pad).net.and_then(|net| self.net(net));
        let Some((copper, node)) = copper.and_then(|c| Some((c, c.of_pad(pad)?))) else {
            return out;
        };
        for link in copper.links.iter().filter(|l| l.ends.contains(&node)) {
            if let Some(run) = &link.run {
                out.tracks.push(run.track);
                continue;
            }
            match copper.nodes[link.far(node)] {
                Node::Pour(i) => out.pours.push(i),
                Node::Via(i) => out.vias.push(i),
                Node::Pad(_) | Node::Spot | Node::End => {}
            }
        }
        out.pours.sort_unstable();
        out.pours.dedup();
        out.vias.sort_unstable();
        out.vias.dedup();
        out
    }

    /// The copper of a net on a layer within `radius` nm of a place, mm², to about 2 %: pours, tracks and pads
    pub fn copper_around(&self, net: NetId, layer: LayerRole, at: Pt, radius: f64) -> f64 {
        let Some(name) = self.net_name(net) else {
            return 0.0;
        };
        let items = self.items(name);
        let reach = Rect::of(at, at).grown(radius.ceil() as i64);
        let tracks = items.tracks.iter().map(|i| &self.layout.tracks[*i]);
        let mut pieces: Vec<Copper> = tracks
            .filter(|t| t.layer.role == layer)
            .map(Copper::track)
            .collect();
        let pads = items.pads.iter().map(|id| self.layout.pad(*id));
        pieces.extend(pads.filter(|p| p.on(layer)).flat_map(pad_copper));
        pieces.retain(|c| c.bbox().is_some_and(|b| b.touches(reach)));
        let pours: Vec<usize> = items
            .pours
            .iter()
            .copied()
            .filter(|i| self.pours[*i].layer.role == layer)
            .collect();
        let steps = (GRID_MAX / 2.0) as i64;
        let pitch = radius / steps as f64;
        let mut held = 0_u32;
        for x in -steps..steps {
            for y in -steps..steps {
                let (dx, dy) = ((x as f64 + 0.5) * pitch, (y as f64 + 0.5) * pitch);
                if dx.hypot(dy) > radius {
                    continue;
                }
                let p = Pt::new(at.x + dx.round() as i64, at.y + dy.round() as i64);
                let point = [Copper::point(p)];
                let in_pour = pours.iter().any(|i| self.pours[*i].area.holds(p));
                if in_pour || nearest(&point, &pieces).is_some_and(|n| n.gap <= 0.0) {
                    held += 1;
                }
            }
        }
        f64::from(held) * (pitch / NM_PER_MM).powi(2)
    }

    /// The loop of a current that passes these pads in order and returns to the first: along the copper between two
    /// pads of one net, straight through a part between two others. `None` where no copper joins two pads of one net.
    pub fn loop_through(&self, pads: &[PadId]) -> Option<Loop> {
        let mut way: Vec<Pt> = Vec::new();
        let (mut length, mut by_outline) = (0.0, false);
        for (i, from) in pads.iter().enumerate() {
            let to = pads[(i + 1) % pads.len()];
            let (a, b) = (self.layout.pad(*from), self.layout.pad(to));
            way.push(a.at);
            match a.net.filter(|net| b.net == Some(*net)) {
                Some(net) => {
                    let path = self.path(net, *from, to)?;
                    way.extend(path.places());
                    length += path.length;
                    by_outline |= path.by_outline;
                }
                None => length += distance(a.at, b.at),
            }
        }
        Some(Loop {
            mm2: enclosed_mm2(&way)?,
            length,
            by_outline,
        })
    }
}

/// The area a closed way goes round, mm², by the places with a winding number other than 0: a way that crosses itself
/// does not cancel out
fn enclosed_mm2(way: &[Pt]) -> Option<f64> {
    let bbox = Rect::around(way.iter().copied())?;
    let side = bbox.width().max(bbox.height()) as f64;
    if side <= 0.0 {
        return Some(0.0);
    }
    let pitch = side / GRID_MAX;
    let (columns, rows) = (
        (bbox.width() as f64 / pitch).ceil() as i64,
        (bbox.height() as f64 / pitch).ceil() as i64,
    );
    let edges: Vec<(Pt, Pt)> = way
        .iter()
        .copied()
        .zip(way.iter().copied().cycle().skip(1))
        .collect();
    let mut inside = 0_u32;
    for row in 0..rows {
        let y = bbox.min.y as f64 + (row as f64 + 0.5) * pitch;
        // Where the way crosses this row, and which way it goes there
        let mut crossed: Vec<(f64, i32)> = edges
            .iter()
            .filter(|(a, b)| (a.y as f64 > y) != (b.y as f64 > y))
            .map(|(a, b)| {
                let share = (y - a.y as f64) / (b.y - a.y) as f64;
                let x = a.x as f64 + share * (b.x - a.x) as f64;
                (x, if b.y > a.y { 1 } else { -1 })
            })
            .collect();
        crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut next, mut winding) = (0, 0);
        for column in 0..columns {
            let x = bbox.min.x as f64 + (column as f64 + 0.5) * pitch;
            while let Some((_, turn)) = crossed.get(next).filter(|c| c.0 <= x) {
                winding += turn;
                next += 1;
            }
            inside += u32::from(winding != 0);
        }
    }
    Some(f64::from(inside) * (pitch / NM_PER_MM).powi(2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::pt_mm;

    #[test]
    fn areas_of_loops() {
        let square = [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)].map(|(x, y)| pt_mm(x, y));
        let area = enclosed_mm2(&square).unwrap();
        assert!((area - 12.0).abs() < 0.3, "{area}");
        // An eight: both halves count
        let eight = [(0.0, 0.0), (4.0, 4.0), (4.0, 0.0), (0.0, 4.0)].map(|(x, y)| pt_mm(x, y));
        let area = enclosed_mm2(&eight).unwrap();
        assert!((area - 8.0).abs() < 0.3, "{area}");
        assert_eq!(enclosed_mm2(&[pt_mm(1.0, 1.0), pt_mm(1.0, 1.0)]), Some(0.0));
    }
}
