//! The copper of one net as a graph, for the checks that follow a current through it (`LAY-16`, `ANA-23`): pads, vias
//! and the filled polygons of zones conduct as one node each, tracks are cut where something touches them.

use super::copper::{Copper, Pour, Unfilled, nearest, pad_copper, pours_and_gaps};
use super::planes::is_plane;
use draw_check::Rect;
use erc_model::layout::{
    Layer, LayerRole, Layout, Pad, PadId, Pt, StackupLayer, StackupRole, Track, Via,
};
use erc_model::{Board, NetId, PinId};
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

/// Copper closer than this touches, nm
const TOUCHING_NM: f64 = 1_000.0;

/// How far apart the places are at which a track is held against the copper it runs over, nm, and the most of them
const STEP_NM: f64 = 100_000.0;
const STEPS_MAX: f64 = 2_000.0;

/// What conducts as one
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Pad(PadId),
    /// By index in [`Layout::vias`]
    Via(usize),
    /// One filled polygon of a zone, by index in [`BoardCopper::pours`]
    Pour(usize),
    /// A place on a track where another one meets it
    Spot,
    /// The end of a track that touches nothing
    End,
}

/// A piece of a track between two nodes
#[derive(Clone, Copy)]
pub struct Run<'l> {
    pub track: &'l Track,
    /// Where on the track it starts, nm from the track's start
    pub from: f64,
    /// nm
    pub length: f64,
}

impl Run<'_> {
    /// Places along it no farther apart than `pitch` nm, its corners and ends among them, each with its distance from
    /// its start
    pub fn places(&self, pitch: f64) -> Vec<(f64, Pt)> {
        let Some(line) = Line::of(self.track) else {
            return Vec::new();
        };
        let to = self.from + self.length;
        let mut stops = vec![self.from];
        let corners = line.along.iter().copied();
        stops.extend(corners.filter(|s| *s > self.from && *s < to));
        stops.push(to);
        let mut out = vec![(0.0, line.at(self.from))];
        for two in stops.windows(2) {
            let count = ((two[1] - two[0]) / pitch).ceil().max(1.0) as u32;
            out.extend((1..=count).map(|i| {
                let s = two[0] + (two[1] - two[0]) * f64::from(i) / f64::from(count);
                (s - self.from, line.at(s))
            }));
        }
        out
    }
}

/// What joins two nodes: a piece of a track, or copper on copper
#[derive(Clone, Copy)]
pub struct Link<'l> {
    pub ends: [usize; 2],
    /// Where it meets each end
    pub at: [Pt; 2],
    pub run: Option<Run<'l>>,
}

impl Link<'_> {
    /// The other end from `node`
    pub fn far(&self, node: usize) -> usize {
        self.ends[usize::from(self.ends[0] == node)]
    }

    /// Where it meets `node`
    pub fn place(&self, node: usize) -> Pt {
        self.at[usize::from(self.ends[0] != node)]
    }

    /// Along its track, nm; 0 where copper lies on copper
    pub fn length(&self) -> f64 {
        self.run.map_or(0.0, |r| r.length)
    }

    pub fn middle(&self) -> Pt {
        Rect::of(self.at[0], self.at[1]).center()
    }
}

/// What a board has of one net, by index
#[derive(Debug, Default)]
pub(super) struct Items {
    pub pads: Vec<PadId>,
    pub vias: Vec<usize>,
    pub tracks: Vec<usize>,
    pub pours: Vec<usize>,
}

/// The side of a cell of the index of tracks, nm
const CELL_NM: i64 = 2_000_000;

/// The copper of a board, with what was worked out on it: the zones' copper at once, all else when it is asked for
pub struct BoardCopper<'l> {
    pub(super) layout: &'l Layout,
    /// The copper of the zones
    pub pours: Vec<Pour<'l>>,
    /// The zones that count by their outline, by net or name, and why
    pub gaps: BTreeSet<(Unfilled, &'l str)>,
    /// The copper layers from the top to the bottom
    pub layers: Vec<Layer>,
    /// The pours that can be a plane, by the rank of their layer
    on_layer: Vec<Vec<usize>>,
    by_name: OnceLock<HashMap<&'l str, Items>>,
    /// The name on the board of each schematic net with a pad, and its graph when it was asked for
    nets: OnceLock<HashMap<NetId, NetSlot<'l>>>,
    /// The tracks in each cell of each layer
    cells: OnceLock<HashMap<(LayerRole, i64, i64), Vec<usize>>>,
}

/// A net of the schematic on the board
struct NetSlot<'l> {
    name: &'l str,
    copper: OnceLock<NetCopper<'l>>,
}

impl<'l> BoardCopper<'l> {
    pub fn of(layout: &'l Layout) -> BoardCopper<'l> {
        let (pours, gaps) = pours_and_gaps(layout);
        let layers = layout.copper();
        let planes = |layer: &Layer| {
            let on = pours.iter().enumerate();
            on.filter(|(_, p)| p.layer.role == layer.role && is_plane(p))
                .map(|(i, _)| i)
                .collect()
        };
        BoardCopper {
            layout,
            on_layer: layers.iter().map(planes).collect(),
            pours,
            gaps,
            layers,
            by_name: OnceLock::new(),
            nets: OnceLock::new(),
            cells: OnceLock::new(),
        }
    }

    /// Where a copper layer lies, 0 for the top one
    pub fn rank(&self, layer: LayerRole) -> Option<usize> {
        self.layers.iter().position(|l| l.role == layer)
    }

    pub(super) fn pours_on(&self, layer: LayerRole) -> &[usize] {
        self.rank(layer).map_or(&[], |r| &self.on_layer[r])
    }

    /// What the board has of a net, by the board's name of it
    /// The layout it is the copper of
    pub fn layout(&self) -> &'l Layout {
        self.layout
    }

    /// The pads of a net, in the order of the layout
    pub fn pads_of(&self, net: NetId) -> &[PadId] {
        self.net_name(net)
            .map_or(&[], |name| &self.items(name).pads)
    }

    pub(super) fn items(&self, name: &str) -> &Items {
        static NONE: Items = Items {
            pads: Vec::new(),
            vias: Vec::new(),
            tracks: Vec::new(),
            pours: Vec::new(),
        };
        let all = self.by_name.get_or_init(|| {
            let mut out: HashMap<&'l str, Items> = HashMap::new();
            for (i, pad) in self.layout.pads.iter().enumerate() {
                if let Some(name) = pad.net_name.as_deref() {
                    out.entry(name).or_default().pads.push(PadId::from_index(i));
                }
            }
            for (i, via) in self.layout.vias.iter().enumerate() {
                if let Some(name) = via.net_name.as_deref() {
                    out.entry(name).or_default().vias.push(i);
                }
            }
            for (i, track) in self.layout.tracks.iter().enumerate() {
                if let Some(name) = track.net_name.as_deref() {
                    out.entry(name).or_default().tracks.push(i);
                }
            }
            for (i, pour) in self.pours.iter().enumerate() {
                if let Some(name) = pour.zone.net_name.as_deref() {
                    out.entry(name).or_default().pours.push(i);
                }
            }
            out
        });
        all.get(name).unwrap_or(&NONE)
    }

    fn slot(&self, net: NetId) -> Option<&NetSlot<'l>> {
        let all = self.nets.get_or_init(|| {
            let mut out = HashMap::new();
            for pad in self.layout.pads.iter().filter(|p| p.kind != "np_thru_hole") {
                if let (Some(net), Some(name)) = (pad.net, pad.net_name.as_deref()) {
                    out.entry(net).or_insert_with(|| NetSlot {
                        name,
                        copper: OnceLock::new(),
                    });
                }
            }
            out
        });
        all.get(&net)
    }

    /// The board's name of a schematic net; `None` for a net without a pad on the board
    pub fn net_name(&self, net: NetId) -> Option<&'l str> {
        self.slot(net).map(|s| s.name)
    }

    /// The copper of a schematic net; `None` for a net without a pad on the board
    pub fn net(&self, net: NetId) -> Option<&NetCopper<'l>> {
        let slot = self.slot(net)?;
        Some(slot.copper.get_or_init(|| self.graph(net, slot.name)))
    }

    fn graph(&self, net: NetId, name: &str) -> NetCopper<'l> {
        let items = self.items(name);
        // The pads the schematic puts on the net, whatever the board calls it there
        let pads = self.layout.pads.iter().enumerate();
        let mut places: Vec<Place> = pads
            .filter(|(_, p)| p.net == Some(net) && p.kind != "np_thru_hole")
            .filter_map(|(i, pad)| Place::of(Body::Pad(PadId::from_index(i), pad)))
            .collect();
        let via = |i: &usize| Place::of(Body::Via(*i, &self.layout.vias[*i]));
        places.extend(items.vias.iter().filter_map(via));
        let pour = |i: &usize| Place::of(Body::Pour(*i, &self.pours[*i]));
        places.extend(items.pours.iter().filter_map(pour));
        let tracks = items.tracks.iter().map(|i| &self.layout.tracks[*i]);
        let lines: Vec<Line> = tracks.filter_map(Line::of).collect();
        let filled = items.pours.iter().all(|i| self.pours[*i].filled);
        NetCopper::joined(self, &places, &lines, filled)
    }

    /// The tracks of a layer whose cells a place touches
    pub(super) fn tracks_in(
        &self,
        layer: LayerRole,
        place: Rect,
    ) -> impl Iterator<Item = &'l Track> {
        let cells = self.cells.get_or_init(|| {
            let mut out: HashMap<(LayerRole, i64, i64), Vec<usize>> = HashMap::new();
            for (i, track) in self.layout.tracks.iter().enumerate() {
                if let Some(bbox) = Copper::track(track).bbox() {
                    for (x, y) in cells_of(bbox) {
                        out.entry((track.layer.role, x, y)).or_default().push(i);
                    }
                }
            }
            out
        });
        let mut found: Vec<usize> = cells_of(place)
            .filter_map(|(x, y)| cells.get(&(layer, x, y)))
            .flatten()
            .copied()
            .collect();
        found.sort_unstable();
        found.dedup();
        found.into_iter().map(|i| &self.layout.tracks[i])
    }

    /// The thickness of the copper of a layer, where the board's stackup states it, nm
    pub fn thickness(&self, layer: LayerRole) -> Option<i64> {
        let mut layers = self.layout.stackup.iter();
        layers
            .find(|l| l.role == StackupRole::Layer(layer))?
            .thickness
            .filter(|t| *t > 0)
    }

    /// What the stackup has between two copper layers, neither of them included
    fn stack_between(&self, a: LayerRole, b: LayerRole) -> Option<&'l [StackupLayer]> {
        let stack = &self.layout.stackup;
        let find = |role| {
            stack
                .iter()
                .position(|l| l.role == StackupRole::Layer(role))
        };
        let (a, b) = (find(a)?, find(b)?);
        (a != b).then(|| &stack[a.min(b) + 1..a.max(b)])
    }

    /// From the face of one copper layer to that of another, nm: all that lies between them. `None` where the
    /// stackup does not state it.
    pub fn height(&self, a: LayerRole, b: LayerRole) -> Option<f64> {
        let between = self.stack_between(a, b)?;
        let thickness = |l: &StackupLayer| l.thickness.filter(|t| *t > 0).map(|t| t as f64);
        between.iter().map(thickness).sum()
    }

    /// The permittivity between two copper layers, by the thickness of each dielectric; `None` where the stackup
    /// does not state it
    pub fn epsilon_between(&self, a: LayerRole, b: LayerRole) -> Option<f64> {
        let between = self.stack_between(a, b)?;
        let (mut whole, mut sum) = (0.0, 0.0);
        for l in between.iter().filter(|l| l.role == StackupRole::Dielectric) {
            let thickness = l.thickness.filter(|t| *t > 0)? as f64;
            whole += thickness;
            sum += thickness * l.epsilon_r.filter(|e| *e >= 1.0)?;
        }
        (whole > 0.0).then_some(sum / whole)
    }

    /// The zones that count by their outline for one reason, by net or name
    pub fn unfilled(&self, why: Unfilled) -> Vec<&'l str> {
        let of = self.gaps.iter().filter(|(of, _)| *of == why);
        of.map(|(_, name)| *name).collect()
    }
}

/// The cells a place touches
fn cells_of(place: Rect) -> impl Iterator<Item = (i64, i64)> {
    let cell = |v: i64| v.div_euclid(CELL_NM);
    let (low, high) = (place.min, place.max);
    (cell(low.x)..=cell(high.x))
        .flat_map(move |x| (cell(low.y)..=cell(high.y)).map(move |y| (x, y)))
}

/// The pairs of boxes that touch, each pair once and in order
fn touching(boxes: &[Rect]) -> Vec<(usize, usize)> {
    let mut by_left: Vec<usize> = (0..boxes.len()).collect();
    by_left.sort_by_key(|i| boxes[*i].min.x);
    let mut out = Vec::new();
    for (k, i) in by_left.iter().enumerate() {
        let near = by_left[k + 1..]
            .iter()
            .take_while(|j| boxes[**j].min.x <= boxes[*i].max.x);
        let pairs = near.filter(|j| boxes[*i].touches(boxes[**j]));
        out.extend(pairs.map(|j| (*i.min(j), *i.max(j))));
    }
    out.sort_unstable();
    out
}

/// The copper of a net and what joins it
pub struct NetCopper<'l> {
    layout: &'l Layout,
    pub nodes: Vec<Node>,
    /// Where each node is: the middle of a pad or a via, a place on a track, the middle of the box of a pour
    pub at: Vec<Pt>,
    pub links: Vec<Link<'l>>,
    /// No zone of the net waits for its fill, so what the graph joins is joined
    pub filled: bool,
}

impl<'l> NetCopper<'l> {
    fn joined(
        board: &BoardCopper<'l>,
        places: &[Place<'_, 'l>],
        lines: &[Line<'l>],
        filled: bool,
    ) -> NetCopper<'l> {
        let mut out = NetCopper {
            layout: board.layout,
            nodes: places.iter().map(Place::node).collect(),
            at: places.iter().map(Place::middle).collect(),
            links: Vec::new(),
            filled,
        };
        let boxes: Vec<Rect> = places.iter().map(|p| p.bbox).collect();
        for (i, j) in touching(&boxes) {
            let (a, b) = (&places[i], &places[j]);
            let mut layers = board.layers.iter();
            if layers.any(|l| a.is_on(l.role) && b.is_on(l.role))
                && let Some(at) = a.joint(b)
            {
                out.links.push(Link {
                    ends: [i, j],
                    at: [at, at],
                    run: None,
                });
            }
        }
        // The places along each track where a node touches it
        let mut cuts: Vec<Vec<(f64, usize)>> = lines
            .iter()
            .map(|line| {
                let near = places
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.is_on(line.track.layer.role) && p.bbox.touches(line.bbox));
                near.flat_map(|(i, p)| line.contacts(p).into_iter().map(move |s| (s, i)))
                    .collect()
            })
            .collect();
        let boxes: Vec<Rect> = lines.iter().map(|l| l.bbox).collect();
        for (i, j) in touching(&boxes) {
            let (a, b) = (&lines[i], &lines[j]);
            if a.track.layer.role != b.track.layer.role {
                continue;
            }
            for (on_a, on_b) in a.meets(b) {
                cuts[i].push((on_a, out.nodes.len()));
                cuts[j].push((on_b, out.nodes.len()));
                out.nodes.push(Node::Spot);
                out.at.push(a.at(on_a));
            }
        }
        for (line, mut cuts) in lines.iter().zip(cuts) {
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            // An end that reaches past the last copper it touches by more than its round tip
            let tip = (line.copper.radius as f64).max(TOUCHING_NM);
            if let (Some(first), Some(last)) = (cuts.first().copied(), cuts.last().copied()) {
                for (end, off) in [(0.0, first.0), (line.length(), line.length() - last.0)] {
                    if off > tip {
                        cuts.push((end, out.nodes.len()));
                        out.nodes.push(Node::End);
                        out.at.push(line.at(end));
                    }
                }
                cuts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            }
            for pair in cuts.windows(2) {
                let [(from, a), (to, b)] = [pair[0], pair[1]];
                if a != b {
                    let length = to - from;
                    out.links.push(Link {
                        ends: [a, b],
                        at: [line.at(from), line.at(to)],
                        run: (length > 0.0).then_some(Run {
                            track: line.track,
                            from,
                            length,
                        }),
                    });
                }
            }
        }
        out
    }

    /// The node of a pad
    pub fn of_pad(&self, pad: PadId) -> Option<usize> {
        self.nodes.iter().position(|n| *n == Node::Pad(pad))
    }

    /// The nodes of a pin's pads
    pub fn of_pin(&self, board: &Board, pin: PinId) -> Vec<usize> {
        let p = board.pin(pin);
        let is_pin = |id: PadId| {
            let pad = self.layout.pad(id);
            pad.number == p.number && self.layout.footprint(pad.footprint).part == Some(p.part)
        };
        (0..self.nodes.len())
            .filter(|i| matches!(self.nodes[*i], Node::Pad(id) if is_pin(id)))
            .collect()
    }

    /// The links at each node, by index
    pub fn by_node(&self) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); self.nodes.len()];
        for (i, link) in self.links.iter().enumerate() {
            for end in link.ends {
                out[end].push(i);
            }
        }
        out
    }

    /// The nodes that hang together with any of `from`
    pub fn reached(&self, from: &[usize]) -> BTreeSet<usize> {
        let at = self.by_node();
        let mut seen: BTreeSet<usize> = from.iter().copied().collect();
        let mut open: Vec<usize> = from.to_vec();
        while let Some(node) = open.pop() {
            for link in &at[node] {
                let far = self.links[*link].far(node);
                if seen.insert(far) {
                    open.push(far);
                }
            }
        }
        seen
    }
}

/// A pad, a via or a pour
enum Body<'p, 'l> {
    Pad(PadId, &'l Pad),
    Via(usize, &'l Via),
    Pour(usize, &'p Pour<'l>),
}

struct Place<'p, 'l> {
    body: Body<'p, 'l>,
    /// Its pieces; empty for a pour, which has an area
    copper: Vec<Copper>,
    bbox: Rect,
}

impl<'p, 'l> Place<'p, 'l> {
    /// `None` for a pad without copper
    fn of(body: Body<'p, 'l>) -> Option<Place<'p, 'l>> {
        let copper = match &body {
            Body::Pad(_, pad) => pad_copper(pad),
            Body::Via(_, via) => vec![Copper::via(via)],
            Body::Pour(..) => Vec::new(),
        };
        let bbox = match &body {
            Body::Pour(_, pour) => pour.area.bbox(),
            _ => super::copper::bbox(&copper)?,
        };
        Some(Place { body, copper, bbox })
    }

    fn node(&self) -> Node {
        match self.body {
            Body::Pad(id, _) => Node::Pad(id),
            Body::Via(i, _) => Node::Via(i),
            Body::Pour(i, _) => Node::Pour(i),
        }
    }

    fn middle(&self) -> Pt {
        match self.body {
            Body::Pad(_, pad) => pad.at,
            Body::Via(_, via) => via.at,
            Body::Pour(..) => self.bbox.center(),
        }
    }

    fn is_on(&self, layer: LayerRole) -> bool {
        match self.body {
            Body::Pad(_, pad) => pad.on(layer),
            Body::Via(_, via) => via.on(layer),
            Body::Pour(_, pour) => pour.layer.role == layer,
        }
    }

    /// Where the two touch, when they do: at the middle of a pad or via on a pour
    fn joint(&self, other: &Place) -> Option<Pt> {
        let on_pour = |pour: &Pour, item: &Place, at: Pt| {
            let near = pour.area.nearest_of(&item.copper, TOUCHING_NM);
            near.map(|_| at)
        };
        match (&self.body, &other.body) {
            (Body::Pour(_, a), Body::Pour(_, b)) => a
                .area
                .nearest_area(&b.area, TOUCHING_NM, &|_| true)
                .map(|n| n.middle()),
            (Body::Pour(_, pour), Body::Pad(_, pad)) => on_pour(pour, other, pad.at),
            (Body::Pour(_, pour), Body::Via(_, via)) => on_pour(pour, other, via.at),
            (Body::Pad(_, pad), Body::Pour(_, pour)) => on_pour(pour, self, pad.at),
            (Body::Via(_, via), Body::Pour(_, pour)) => on_pour(pour, self, via.at),
            _ => nearest(&self.copper, &other.copper)
                .filter(|n| n.gap <= TOUCHING_NM)
                .map(|n| n.middle()),
        }
    }

    /// Whether a point lies in its copper
    fn holds(&self, at: Pt) -> bool {
        if !self.bbox.contains(at) {
            return false;
        }
        let point = Copper {
            points: vec![at],
            radius: 0,
            closed: false,
        };
        match self.body {
            Body::Pour(_, pour) => pour.area.holds(at),
            _ => nearest(&[point], &self.copper).is_some_and(|n| n.gap <= 0.0),
        }
    }

    /// Where on its centreline a track touches it, when it does
    fn meets(&self, track: &Copper) -> Option<Pt> {
        let near = match self.body {
            Body::Pour(_, pour) => pour.area.nearest(track, TOUCHING_NM),
            _ => nearest(std::slice::from_ref(track), &self.copper),
        };
        near.filter(|n| n.gap <= TOUCHING_NM).map(|n| n.from)
    }
}

/// A track with the distance along it of each corner of its centreline
struct Line<'l> {
    track: &'l Track,
    copper: Copper,
    along: Vec<f64>,
    bbox: Rect,
}

impl<'l> Line<'l> {
    fn of(track: &'l Track) -> Option<Line<'l>> {
        let copper = Copper::track(track);
        let bbox = copper.bbox()?;
        let mut along = vec![0.0];
        let mut so_far = 0.0;
        for pair in copper.points.windows(2) {
            so_far += super::distance(pair[0], pair[1]);
            along.push(so_far);
        }
        Some(Line {
            track,
            copper,
            along,
            bbox,
        })
    }

    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// The point so far along the centreline, nm
    fn at(&self, along: f64) -> Pt {
        let points = &self.copper.points;
        let last = points.len() - 1;
        let i = self.along.partition_point(|s| *s < along).clamp(1, last);
        let (a, b) = (points[i - 1], points[i]);
        let piece = self.along[i] - self.along[i - 1];
        let share = if piece > 0.0 {
            ((along - self.along[i - 1]) / piece).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let between = |a: i64, b: i64| a + ((b - a) as f64 * share).round() as i64;
        Pt::new(between(a.x, b.x), between(a.y, b.y))
    }

    /// How far along the centreline the place nearest to `p` is, nm
    fn along(&self, p: Pt) -> f64 {
        let pieces = self.copper.points.windows(2).zip(&self.along);
        let nearest = pieces.map(|(ends, start)| {
            let (a, b) = (ends[0], ends[1]);
            let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
            let length = dx.hypot(dy);
            let along = if length > 0.0 {
                (((p.x - a.x) as f64 * dx + (p.y - a.y) as f64 * dy) / length).clamp(0.0, length)
            } else {
                0.0
            };
            (super::distance(self.at(start + along), p), start + along)
        });
        nearest
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |(_, along)| along)
    }

    /// Where it enters and leaves a node's copper, or where its edge only touches it, nm along it
    fn contacts(&self, place: &Place) -> Vec<f64> {
        let steps = (self.length() / STEP_NM).ceil().clamp(1.0, STEPS_MAX) as u32;
        let samples: Vec<(f64, bool)> = (0..=steps)
            .map(|i| {
                let along = self.length() * f64::from(i) / f64::from(steps);
                (along, place.holds(self.at(along)))
            })
            .collect();
        let held = |i: usize| samples.get(i).is_some_and(|s| s.1);
        let mut out: Vec<f64> = samples
            .iter()
            .enumerate()
            .filter(|(i, s)| s.1 && (*i == 0 || !held(i - 1) || !held(i + 1)))
            .map(|(_, s)| s.0)
            .collect();
        if out.is_empty() {
            out.extend(place.meets(&self.copper).map(|at| self.along(at)));
        }
        out
    }

    /// Where the two tracks meet, nm along each: at the ends that lie in the other one, else where they cross
    fn meets(&self, other: &Line) -> Vec<(f64, f64)> {
        let end_in = |of: &Line, onto: &Line, end: f64| {
            let p = of.at(end);
            let along = onto.along(p);
            let reach = onto.copper.radius as f64 + TOUCHING_NM;
            (super::distance(onto.at(along), p) <= reach).then_some(along)
        };
        let mut out = Vec::new();
        for end in [0.0, self.length()] {
            out.extend(end_in(self, other, end).map(|along| (end, along)));
        }
        for end in [0.0, other.length()] {
            out.extend(end_in(other, self, end).map(|along| (along, end)));
        }
        if out.is_empty() {
            let near = self.copper.nearest(&other.copper);
            let near = near.filter(|n| n.gap <= TOUCHING_NM);
            out.extend(near.map(|n| (self.along(n.from), other.along(n.to))));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::pt_mm;

    fn track(ends: [(f64, f64); 2]) -> Track {
        Track {
            layer: erc_model::layer::kicad::layer("F.Cu"),
            start: pt_mm(ends[0].0, ends[0].1),
            mid: None,
            end: pt_mm(ends[1].0, ends[1].1),
            width: 200_000,
            net_name: None,
        }
    }

    #[test]
    fn places_along_a_track() {
        let level = track([(0.0, 0.0), (10.0, 0.0)]);
        let line = Line::of(&level).unwrap();
        assert_eq!(line.at(4e6), pt_mm(4.0, 0.0));
        assert_eq!(line.at(99e6), pt_mm(10.0, 0.0));
        assert!((line.along(pt_mm(3.0, 5.0)) - 3e6).abs() < 1.0);
        // A branch off the middle, a crossing, and one that stays away
        let branch = track([(5.0, 0.0), (5.0, 4.0)]);
        assert_eq!(line.meets(&Line::of(&branch).unwrap()), [(5e6, 0.0)]);
        let across = track([(2.0, -1.0), (2.0, 1.0)]);
        let met = line.meets(&Line::of(&across).unwrap());
        assert!(met.len() == 1 && (met[0].0 - 2e6).abs() < 1.0, "{met:?}");
        let away = track([(0.0, 1.0), (10.0, 1.0)]);
        assert!(line.meets(&Line::of(&away).unwrap()).is_empty());
    }

    #[test]
    fn where_a_track_enters_and_leaves() {
        let level = track([(0.0, 0.0), (10.0, 0.0)]);
        let via = Via {
            at: pt_mm(4.0, 0.0),
            size: 1_000_000,
            drill: 400_000,
            layers: ["F.Cu", "B.Cu"]
                .map(erc_model::layer::kicad::layer)
                .to_vec(),
            kind: "through".into(),
            cover: Default::default(),
            net_name: None,
        };
        let place = Place::of(Body::Via(0, &via)).unwrap();
        let met = Line::of(&level).unwrap().contacts(&place);
        assert_eq!(met.len(), 2, "{met:?}");
        assert!((met[0] - 3.5e6).abs() < 2e5 && (met[1] - 4.5e6).abs() < 2e5);
    }
}
