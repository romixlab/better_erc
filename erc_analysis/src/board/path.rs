//! The way a signal takes from one pad to another: its length through tracks, arcs, pads and vias, the layers it
//! changes, what branches off it, and the order of the parts along it

use super::distance;
use super::graph::{BoardCopper, NetCopper, Node};
use erc_model::NetId;
use erc_model::layout::{LayerRole, PadId, Pt};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The pitch of the places taken along a track, nm
pub const PITCH_NM: f64 = 100_000.0;

/// A branch shorter than this is a joint, not a branch, nm
const BRANCH_MIN_NM: f64 = 1_000.0;

/// What a path goes through the board by
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hole {
    /// By index in [`erc_model::layout::Layout::vias`]
    Via(usize),
    /// A plated hole of a part
    Pad(PadId),
}

/// One piece of a path
#[derive(Clone, Debug, PartialEq)]
pub enum Leg {
    /// Along a track
    Track {
        layer: LayerRole,
        width: i64,
        /// Places along it, with the distance from the start of the path, nm
        places: Vec<(f64, Pt)>,
    },
    /// Across a pad or a pour, by the straight line: what the current does in it is not known
    Across { node: usize, from: Pt, to: Pt },
    /// From one layer to another
    Through {
        hole: Hole,
        at: Pt,
        from: LayerRole,
        to: LayerRole,
        /// nm; `None` where the stackup does not state it
        height: Option<f64>,
        /// How far the hole goes on past the two layers, upward and downward, nm
        stubs: [Option<f64>; 2],
    },
}

/// The shortest way in copper between two pads of a net
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub net: NetId,
    pub from: PadId,
    pub to: PadId,
    /// Along the layers, from the middle of the first pad to the middle of the last, nm; the height of vias is not
    /// in it
    pub length: f64,
    pub legs: Vec<Leg>,
    /// The nodes of the net's graph it goes through, each with the distance from the start, nm
    pub nodes: Vec<(usize, f64)>,
    links: BTreeSet<usize>,
    /// It goes through a zone that counts by its outline: the copper may not be there
    pub by_outline: bool,
}

impl Path {
    /// The changes of layer, in order
    pub fn holes(&self) -> impl Iterator<Item = &Leg> {
        self.legs
            .iter()
            .filter(|l| matches!(l, Leg::Through { .. }))
    }

    /// The height of all changes of layer, nm; `None` where the stackup lacks one of them
    pub fn height(&self) -> Option<f64> {
        self.holes()
            .map(|leg| match leg {
                Leg::Through { height, .. } => *height,
                _ => Some(0.0),
            })
            .sum()
    }

    /// The stretches on one layer: consecutive tracks without a change of layer between them, as places with their
    /// distance from the start of the path
    pub fn stretches(&self) -> Vec<Stretch> {
        let mut out: Vec<Stretch> = Vec::new();
        let mut changed = None;
        for leg in &self.legs {
            match leg {
                Leg::Track { layer, places, .. } => match out.last_mut() {
                    Some(last) if changed.is_none() && last.layer == *layer => {
                        last.places.extend(places);
                    }
                    _ => out.push(Stretch {
                        layer: *layer,
                        places: places.clone(),
                        hole: changed.take(),
                    }),
                },
                Leg::Across { .. } => {}
                Leg::Through { hole, at, .. } => changed = Some((*hole, *at)),
            }
        }
        out
    }

    /// The corners and ends of the way, from the middle of the first pad to the middle of the last
    pub fn places(&self) -> Vec<Pt> {
        let mut out = Vec::new();
        for leg in &self.legs {
            match leg {
                Leg::Track { places, .. } => out.extend(places.iter().map(|(_, at)| *at)),
                Leg::Across { from, to, .. } => out.extend([*from, *to]),
                Leg::Through { at, .. } => out.push(*at),
            }
        }
        out
    }
}

/// A part of a path on one layer
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub layer: LayerRole,
    /// With the distance from the start of the path, nm
    pub places: Vec<(f64, Pt)>,
    /// The hole the path came to this layer by, and its middle; `None` for the first stretch
    pub hole: Option<(Hole, Pt)>,
}

impl Stretch {
    /// nm
    pub fn length(&self) -> f64 {
        match (self.places.first(), self.places.last()) {
            (Some(a), Some(b)) => b.0 - a.0,
            _ => 0.0,
        }
    }
}

/// Copper that leaves a path
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    /// How far along the path it leaves, nm, and where
    pub along: f64,
    pub place: Pt,
    /// To its farthest end, nm
    pub length: f64,
    pub tip: Pt,
    /// The pads on it, each with its distance from the path, nm
    pub pads: Vec<(PadId, f64)>,
    /// By index in [`erc_model::layout::Layout::vias`]
    pub vias: Vec<usize>,
    /// It reaches a pour, so its length says little
    pub poured: bool,
    /// It comes back to the path: a second way beside it, or a loop, with what hangs on that
    pub meets_again: bool,
}

impl Branch {
    /// It ends in nothing: no pad, no pour and not the path again
    pub fn is_stub(&self) -> bool {
        self.pads.is_empty() && !self.poured && !self.meets_again
    }
}

/// A pad that a path passes
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    pub pad: PadId,
    /// How far along the path, nm
    pub along: f64,
    /// How far off the path, nm: 0 for a pad it runs through
    pub off: f64,
}

/// A distance in a queue, the shortest first
#[derive(PartialEq)]
struct Far(f64);

impl Eq for Far {}

impl PartialOrd for Far {
    fn partial_cmp(&self, other: &Far) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Far {
    fn cmp(&self, other: &Far) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// A link walked towards one of its ends: twice its index, plus the end
fn walked(link: usize, end: usize) -> usize {
    2 * link + end
}

/// The middle of a via or a pad that a way turns in, coming by one link and leaving by another: the centrelines of its
/// tracks end there. A track that runs on over the pad keeps to its own line.
fn turn(net: &NetCopper, node: usize, came: Option<usize>, leaves: usize) -> Option<Pt> {
    if !matches!(net.nodes[node], Node::Via(_) | Node::Pad(_)) {
        return None;
    }
    let track = |link: usize| net.links[link].run.map(|r| std::ptr::from_ref(r.track));
    let on = came
        .and_then(track)
        .is_some_and(|t| track(leaves) == Some(t));
    (!on).then_some(net.at[node])
}

/// How far it is in a node from one place to another, past `turn`
fn inside(from: Pt, turn: Option<Pt>, to: Pt) -> f64 {
    turn.map_or_else(
        || distance(from, to),
        |middle| distance(from, middle) + distance(middle, to),
    )
}

/// The links of the shortest way between two nodes, each with the end it is walked towards, and its length
fn shortest(net: &NetCopper, from: usize, to: usize) -> Option<(f64, Vec<(usize, usize)>)> {
    let at = net.by_node();
    let mut best = vec![f64::INFINITY; 2 * net.links.len()];
    let mut came: Vec<Option<usize>> = vec![None; best.len()];
    let mut open = BinaryHeap::new();
    let mut step = |open: &mut BinaryHeap<_>,
                    best: &mut Vec<f64>,
                    node: usize,
                    place: Pt,
                    so_far: f64,
                    by: Option<usize>| {
        for link in &at[node] {
            let l = &net.links[*link];
            let end = usize::from(l.ends[0] == node);
            let turn = turn(net, node, by.map(|state| state / 2), *link);
            let length = so_far + inside(place, turn, l.at[1 - end]) + l.length();
            let state = walked(*link, end);
            if length < best[state] {
                best[state] = length;
                came[state] = by;
                open.push(Reverse((Far(length), state)));
            }
        }
    };
    step(&mut open, &mut best, from, net.at[from], 0.0, None);
    let mut found: Option<(f64, usize)> = None;
    while let Some(Reverse((Far(length), state))) = open.pop() {
        if found.is_some_and(|(whole, _)| whole <= length) {
            break;
        }
        if length > best[state] {
            continue;
        }
        let link = &net.links[state / 2];
        let (node, place) = (link.ends[state % 2], link.at[state % 2]);
        if node == to {
            let whole = length + distance(place, net.at[to]);
            if found.is_none_or(|(w, _)| whole < w) {
                found = Some((whole, state));
            }
            continue;
        }
        step(&mut open, &mut best, node, place, length, Some(state));
    }
    let (length, mut state) = found?;
    let mut links = vec![(state / 2, state % 2)];
    while let Some(before) = came[state] {
        links.push((before / 2, before % 2));
        state = before;
    }
    links.reverse();
    Some((length, links))
}

impl BoardCopper<'_> {
    /// The shortest way in copper between two pads of a net; `None` where no copper joins them
    pub fn path(&self, net: NetId, from: PadId, to: PadId) -> Option<Path> {
        let copper = self.net(net)?;
        let (a, b) = (copper.of_pad(from)?, copper.of_pad(to)?);
        if a == b {
            return None;
        }
        let (length, links) = shortest(copper, a, b)?;
        let mut walk = Walk {
            board: self,
            copper,
            along: 0.0,
            place: copper.at[a],
            layer: self.only_layer(copper.nodes[a]),
            hole: None,
            came: None,
            legs: Vec::new(),
        };
        let mut nodes = vec![(a, 0.0)];
        for (link, end) in &links {
            walk.follow(*link, *end);
            nodes.push((copper.links[*link].ends[*end], walk.along));
        }
        walk.across(b, copper.at[b]);
        walk.reach(self.only_layer(copper.nodes[b]));
        let by_outline = nodes
            .iter()
            .any(|(n, _)| matches!(copper.nodes[*n], Node::Pour(p) if !self.pours[p].filled));
        Some(Path {
            net,
            from,
            to,
            length,
            legs: walk.legs,
            nodes,
            links: links.into_iter().map(|(link, _)| link).collect(),
            by_outline,
        })
    }

    /// The layer of a node that is on one layer alone
    fn only_layer(&self, node: Node) -> Option<LayerRole> {
        match node {
            Node::Pour(p) => Some(self.pours[p].layer.role),
            Node::Pad(id) => {
                let pad = self.layout.pad(id);
                let mut on = self.layers.iter().filter(|l| pad.on(l.role));
                match (on.next(), on.next()) {
                    (Some(layer), None) => Some(layer.role),
                    _ => None,
                }
            }
            Node::Via(_) | Node::Spot | Node::End => None,
        }
    }

    /// The copper that leaves a path, in the order it leaves. A track that goes straight from one place of the path to
    /// another is none; one with corners on the way is there as [`Branch::meets_again`].
    pub fn branches(&self, path: &Path) -> Vec<Branch> {
        let Some(copper) = self.net(path.net) else {
            return Vec::new();
        };
        let at = copper.by_node();
        let on_path: BTreeMap<usize, f64> = path.nodes.iter().copied().collect();
        let mut seen: BTreeSet<usize> = on_path.keys().copied().collect();
        let mut out = Vec::new();
        for (node, along) in &path.nodes {
            for first in &at[*node] {
                let start = copper.links[*first].far(*node);
                if path.links.contains(first) || seen.contains(&start) {
                    continue;
                }
                let place = copper.links[*first].place(*node);
                let mut branch = Branch {
                    along: *along,
                    place,
                    length: 0.0,
                    tip: place,
                    pads: Vec::new(),
                    vias: Vec::new(),
                    poured: false,
                    meets_again: false,
                };
                let mut open =
                    BinaryHeap::from([(Reverse(Far(copper.links[*first].length())), start)]);
                while let Some((Reverse(Far(off)), at_node)) = open.pop() {
                    if !seen.insert(at_node) {
                        continue;
                    }
                    if off > branch.length {
                        (branch.length, branch.tip) = (off, copper.at[at_node]);
                    }
                    match copper.nodes[at_node] {
                        Node::Pad(id) => branch.pads.push((id, off)),
                        Node::Via(i) => branch.vias.push(i),
                        Node::Pour(_) => {
                            // Beyond a pour everything of the net hangs on it
                            branch.poured = true;
                            continue;
                        }
                        Node::Spot | Node::End => {}
                    }
                    for link in &at[at_node] {
                        let far = copper.links[*link].far(at_node);
                        let along = off + copper.links[*link].length();
                        if !seen.contains(&far) {
                            open.push((Reverse(Far(along)), far));
                        } else if link != first && on_path.contains_key(&far) {
                            // Without any track between, two pieces only lie on the same place of the path
                            branch.meets_again |= along > BRANCH_MIN_NM;
                        }
                    }
                }
                if branch.length > BRANCH_MIN_NM || !branch.pads.is_empty() || branch.poured {
                    out.push(branch);
                }
            }
        }
        out
    }

    /// The pads a path passes, from its first to its last, those on its branches included
    pub fn order(&self, path: &Path) -> Vec<Met> {
        let Some(copper) = self.net(path.net) else {
            return Vec::new();
        };
        let through = path
            .nodes
            .iter()
            .filter_map(|(n, along)| match copper.nodes[*n] {
                Node::Pad(pad) => Some(Met {
                    pad,
                    along: *along,
                    off: 0.0,
                }),
                _ => None,
            });
        let mut out: Vec<Met> = through.collect();
        for branch in self.branches(path) {
            out.extend(branch.pads.iter().map(|(pad, off)| Met {
                pad: *pad,
                along: branch.along,
                off: *off,
            }));
        }
        out.sort_by(|a, b| a.along.total_cmp(&b.along).then(a.off.total_cmp(&b.off)));
        out
    }

    /// How long a signal takes over a path, ps, by the thickness and the permittivity the stackup states: about 10 %
    /// off, as solder mask and glass weave are not in it. `None` where the stackup lacks one of them.
    pub fn delay(&self, path: &Path) -> Option<f64> {
        let mut out = 0.0;
        let mut last = None;
        for leg in &path.legs {
            out += match leg {
                Leg::Track {
                    layer,
                    width,
                    places,
                } => {
                    let per_nm = self.ps_per_nm(*layer, *width)?;
                    last = Some(per_nm);
                    let length = places.last()?.0 - places.first()?.0;
                    length * per_nm
                }
                // As fast as on the track before it
                Leg::Across { from, to, .. } => distance(*from, *to) * last.unwrap_or(0.0),
                Leg::Through {
                    from, to, height, ..
                } => (*height)? * self.epsilon_between(*from, *to)?.sqrt() * PS_PER_NM,
            };
        }
        Some(out)
    }

    /// ps for each nm of a track of this width: a microstrip on an outer layer (Hammerstad), a stripline inside
    pub(super) fn ps_per_nm(&self, layer: LayerRole, width: i64) -> Option<f64> {
        let rank = self.rank(layer)?;
        let epsilon = |other: usize| self.epsilon_between(layer, self.layers.get(other)?.role);
        let outer = rank == 0 || rank + 1 == self.layers.len();
        let effective = if outer {
            let other = if rank == 0 { 1 } else { rank - 1 };
            let er = epsilon(other)?;
            let height = self.height(layer, self.layers.get(other)?.role)?;
            let ratio = width as f64 / height.max(1.0);
            let narrow = if ratio < 1.0 {
                0.04 * (1.0 - ratio).powi(2)
            } else {
                0.0
            };
            (er + 1.0) / 2.0 + (er - 1.0) / 2.0 * ((1.0 + 12.0 / ratio).powf(-0.5) + narrow)
        } else {
            (epsilon(rank - 1)? + epsilon(rank + 1)?) / 2.0
        };
        Some(effective.sqrt() * PS_PER_NM)
    }
}

/// The time light takes for a nm, ps
pub(super) const PS_PER_NM: f64 = 1e12 / 299_792_458.0 * 1e-9;

/// A path as it is walked, link by link
struct Walk<'c, 'l> {
    board: &'c BoardCopper<'l>,
    copper: &'c NetCopper<'l>,
    along: f64,
    place: Pt,
    /// The layer it is on, once a track, a pour or a pad on one layer tells
    layer: Option<LayerRole>,
    /// The last hole since then
    hole: Option<(Hole, Pt)>,
    /// The link it came by
    came: Option<usize>,
    legs: Vec<Leg>,
}

impl Walk<'_, '_> {
    /// Straight to another place of a node
    fn across(&mut self, node: usize, to: Pt) {
        let length = distance(self.place, to);
        if length > 0.0 {
            self.legs.push(Leg::Across {
                node,
                from: self.place,
                to,
            });
        }
        self.along += length;
        self.place = to;
        self.hole = match self.copper.nodes[node] {
            Node::Via(i) => Some((Hole::Via(i), self.copper.at[node])),
            Node::Pad(id) if self.board.only_layer(Node::Pad(id)).is_none() => {
                Some((Hole::Pad(id), self.copper.at[node]))
            }
            _ => self.hole,
        };
        if let Some(layer) = self.board.only_layer(self.copper.nodes[node]) {
            self.reach(Some(layer));
        }
    }

    /// It is on this layer now, through the last hole when it was on another
    fn reach(&mut self, layer: Option<LayerRole>) {
        let Some(to) = layer else {
            return;
        };
        if let (Some(from), Some((hole, at))) = (self.layer, self.hole)
            && from != to
        {
            self.legs.push(Leg::Through {
                hole,
                at,
                from,
                to,
                height: self.board.height(from, to),
                stubs: self.board.past(hole, from, to),
            });
        }
        self.layer = Some(to);
        self.hole = None;
    }

    fn follow(&mut self, link: usize, end: usize) {
        let l = &self.copper.links[link];
        let node = l.ends[1 - end];
        if let Some(middle) = turn(self.copper, node, self.came, link) {
            self.across(node, middle);
        }
        self.across(node, l.at[1 - end]);
        self.came = Some(link);
        let Some(run) = &l.run else {
            self.place = l.at[end];
            return;
        };
        self.reach(Some(run.track.layer.role));
        let mut places = run.places(PITCH_NM);
        if end == 0 {
            places.reverse();
            for (along, _) in &mut places {
                *along = run.length - *along;
            }
        }
        let start = self.along;
        self.legs.push(Leg::Track {
            layer: run.track.layer.role,
            width: run.track.width,
            places: places.into_iter().map(|(s, p)| (start + s, p)).collect(),
        });
        self.along += run.length;
        self.place = l.at[end];
    }
}

impl BoardCopper<'_> {
    /// How far a hole goes on above and below the two layers a path uses, nm
    fn past(&self, hole: Hole, from: LayerRole, to: LayerRole) -> [Option<f64>; 2] {
        let (first, last) = match hole {
            Hole::Via(i) => {
                let via = &self.layout.vias[i];
                let ranks = || via.layers.iter().filter_map(|l| self.rank(l.role));
                (ranks().min(), ranks().max())
            }
            Hole::Pad(_) => (Some(0), self.layers.len().checked_sub(1)),
        };
        let (Some(first), Some(last), Some(a), Some(b)) =
            (first, last, self.rank(from), self.rank(to))
        else {
            return [None, None];
        };
        let between = |x: usize, y: usize| {
            if x >= y {
                Some(0.0)
            } else {
                self.height(self.layers[x].role, self.layers[y].role)
            }
        };
        [between(first, a.min(b)), between(a.max(b), last)]
    }
}
