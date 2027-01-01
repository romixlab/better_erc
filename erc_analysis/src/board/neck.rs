//! Narrow places in a pour: how wide it is, all ways together, between where a current enters and where it leaves
//!
//! The copper of the net on the layer of the pour becomes a grid. The narrowest cut across all ways between the two
//! ends is the most that flows through it when each step from cell to cell carries its share of the width (the weights
//! that make a cut of the grid as long as the line it follows; Boykov and Kolmogorov 2003).

use super::copper::{Copper, Groups, pad_copper};
use super::distance;
use super::graph::{BoardCopper, Link, NetCopper, Node};
use draw_check::Rect;
use erc_model::layout::{LayerRole, Pt};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::f64::consts::{PI, SQRT_2};

/// How many cells the needed width has across
const CELLS_ACROSS: f64 = 8.0;

/// The fewest that still tell a neck from copper that is wide enough
const CELLS_ACROSS_MIN: f64 = 4.0;

/// The most cells along a side of the grid
const SIDE_MAX: f64 = 500.0;

/// How many short necks one after the other are looked past
const ROUNDS_MAX: usize = 16;

/// What a straight cut along the rows of cells counts for, as a share of its length; one at an angle counts for up to
/// 1.03
const STRAIGHT: f64 = PI / 8.0 * (1.0 + SQRT_2);

/// The steps from a cell to its neighbours; the second four lead back
const STEPS: [(i64, i64); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
const FORWARD: usize = STEPS.len() / 2;

/// A narrow place in a pour, with every way side by side through it
#[derive(Clone, Debug, PartialEq)]
pub struct Neck {
    pub layer: LayerRole,
    /// Each way through it: its width, nm, and where it is
    pub ways: Vec<(f64, Pt)>,
}

/// The links by which a current comes into a pour and leaves it, by index
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Through {
    pub enters: Vec<usize>,
    pub leaves: Vec<usize>,
}

/// The cells of a net's copper on one layer
struct Grid {
    corner: Pt,
    /// nm
    pitch: f64,
    columns: usize,
    copper: Vec<bool>,
}

impl Grid {
    fn at(&self, cell: usize) -> Pt {
        let middle = |i: usize| ((i as f64 + 0.5) * self.pitch) as i64;
        Pt::new(
            self.corner.x + middle(cell % self.columns),
            self.corner.y + middle(cell / self.columns),
        )
    }

    /// The neighbour of a cell in a direction, when there is copper
    fn next(&self, cell: usize, step: usize) -> Option<usize> {
        let (dx, dy) = STEPS[step];
        let x = (cell % self.columns) as i64 + dx;
        let y = (cell / self.columns) as i64 + dy;
        if x < 0 || y < 0 || x >= self.columns as i64 {
            return None;
        }
        let next = y as usize * self.columns + x as usize;
        self.copper.get(next).is_some_and(|c| *c).then_some(next)
    }

    /// The cells whose middle is in a box
    fn cells_in(&self, place: Rect) -> Vec<usize> {
        let rows = self.copper.len() / self.columns;
        let range = |from: i64, to: i64, corner: i64, count: usize| {
            let index = |v: i64| ((v - corner) as f64 / self.pitch).floor().max(0.0) as usize;
            index(from)..(index(to) + 1).min(count)
        };
        let columns = range(place.min.x, place.max.x, self.corner.x, self.columns);
        let rows = range(place.min.y, place.max.y, self.corner.y, rows);
        rows.flat_map(|y| columns.clone().map(move |x| y * self.columns + x))
            .collect()
    }

    /// The cells with copper no farther than `within` nm from a piece
    fn cells_at(&self, piece: &Copper, within: f64) -> Vec<usize> {
        let Some(around) = piece.bbox() else {
            return Vec::new();
        };
        let mut cells = self.cells_in(around.grown(within.ceil() as i64));
        cells.retain(|c| self.is_near(*c, piece, within));
        cells
    }

    fn is_near(&self, cell: usize, piece: &Copper, within: f64) -> bool {
        let gap = Copper::point(self.at(cell)).nearest(piece).map(|n| n.gap);
        gap.is_some_and(|gap| gap <= within)
    }

    /// The cells that the copper leads to within `reach` nm of `from`
    fn spread(&self, from: &[usize], reach: f64) -> Vec<bool> {
        let mut seen = vec![false; self.copper.len()];
        // The cell a place was reached from, as the way through the grid is longer than the straight one
        let mut open: VecDeque<(usize, usize)> = VecDeque::new();
        for cell in from {
            if self.copper[*cell] && !seen[*cell] {
                seen[*cell] = true;
                open.push_back((*cell, *cell));
            }
        }
        while let Some((cell, start)) = open.pop_front() {
            for next in (0..STEPS.len()).filter_map(|s| self.next(cell, s)) {
                if !seen[next] && distance(self.at(start), self.at(next)) <= reach {
                    seen[next] = true;
                    open.push_back((next, start));
                }
            }
        }
        seen
    }
}

/// How a cell was reached
#[derive(Clone, Copy, PartialEq, Eq)]
enum Came {
    Not,
    Start,
    By(u8),
}

/// The flow through a grid
struct Flow<'g> {
    grid: &'g Grid,
    enters: &'g [bool],
    leaves: &'g [bool],
    /// Cells between which anything flows: a neck looked past
    free: &'g [bool],
    /// From each cell along the steps forward, nm
    carried: Vec<f32>,
}

impl Flow<'_> {
    /// How much more flows from a cell to its neighbour `next`, nm
    fn room(&self, cell: usize, next: usize, step: usize) -> f64 {
        if self.free[cell] && self.free[next] {
            return f64::INFINITY;
        }
        let used = if step < FORWARD {
            self.carried[cell * FORWARD + step]
        } else {
            -self.carried[next * FORWARD + step - FORWARD]
        };
        self.share(step) - f64::from(used)
    }

    /// The width that one step stands for, nm
    fn share(&self, step: usize) -> f64 {
        let straight = self.grid.pitch * PI / 8.0;
        if step.is_multiple_of(2) {
            straight
        } else {
            straight / SQRT_2
        }
    }

    /// The cells more can flow to, and the first one of the far end when it gets there
    fn search(&self) -> (Vec<Came>, Option<usize>) {
        // Less than this is rounding
        let least = self.grid.pitch * 1e-3;
        let mut came = vec![Came::Not; self.grid.copper.len()];
        let mut open = VecDeque::new();
        for cell in (0..came.len()).filter(|c| self.enters[*c]) {
            came[cell] = Came::Start;
            open.push_back(cell);
        }
        while let Some(cell) = open.pop_front() {
            for step in 0..STEPS.len() {
                let Some(next) = self.grid.next(cell, step) else {
                    continue;
                };
                if came[next] != Came::Not || self.room(cell, next, step) <= least {
                    continue;
                }
                came[next] = Came::By(step as u8);
                if self.leaves[next] {
                    return (came, Some(next));
                }
                open.push_back(next);
            }
        }
        (came, None)
    }

    /// Lets flow what fits, up to `needed` nm. The cells on the near side of the narrowest cut, or `None` when all of
    /// it gets through.
    fn run(&mut self, needed: f64) -> Option<Vec<bool>> {
        let mut total = 0.0;
        while total < needed {
            let (came, end) = self.search();
            let Some(end) = end else {
                return Some(came.iter().map(|c| *c != Came::Not).collect());
            };
            let mut way = Vec::new();
            let mut cell = end;
            while let Came::By(step) = came[cell] {
                let step = usize::from(step);
                let (dx, dy) = STEPS[step];
                let before = cell as i64 - dy * self.grid.columns as i64 - dx;
                let before = before as usize;
                way.push((before, cell, step));
                cell = before;
            }
            let fits = way.iter().map(|(a, b, s)| self.room(*a, *b, *s));
            let more = fits.fold(f64::INFINITY, f64::min);
            if more.is_infinite() {
                return None;
            }
            for (from, to, step) in way {
                if step < FORWARD {
                    self.carried[from * FORWARD + step] += more as f32;
                } else {
                    self.carried[to * FORWARD + step - FORWARD] -= more as f32;
                }
            }
            total += more;
        }
        None
    }

    /// The ways that a cut goes across: the cells on its near side and its width, nm
    fn ways(&self, near: &[bool]) -> Vec<(Vec<usize>, f64)> {
        let mut edge: BTreeMap<usize, f64> = BTreeMap::new();
        for cell in (0..near.len()).filter(|c| near[*c]) {
            for step in 0..STEPS.len() {
                if self.grid.next(cell, step).is_some_and(|n| !near[n]) {
                    *edge.entry(cell).or_default() += self.share(step);
                }
            }
        }
        let cells: Vec<usize> = edge.keys().copied().collect();
        let index: BTreeMap<usize, usize> =
            cells.iter().enumerate().map(|(i, c)| (*c, i)).collect();
        let mut groups = Groups::new(cells.len());
        for (i, cell) in cells.iter().enumerate() {
            for next in (0..STEPS.len()).filter_map(|s| self.grid.next(*cell, s)) {
                if let Some(j) = index.get(&next) {
                    groups.join(i, *j);
                }
            }
        }
        let mut ways: BTreeMap<usize, (Vec<usize>, f64)> = BTreeMap::new();
        for (i, cell) in cells.iter().enumerate() {
            let way = ways.entry(groups.of(i)).or_default();
            way.0.push(*cell);
            way.1 += edge[cell] / STRAIGHT;
        }
        ways.into_values().collect()
    }
}

impl<'l> BoardCopper<'l> {
    /// Whether a node of a net has copper on a layer; `false` for a place on a track
    pub fn node_is_on(&self, net: &NetCopper<'l>, node: usize, layer: LayerRole) -> bool {
        match net.nodes[node] {
            Node::Pad(id) => self.layout.pad(id).on(layer),
            Node::Via(i) => self.layout.vias[i].on(layer),
            Node::Pour(i) => self.pours[i].layer.role == layer,
            Node::Spot | Node::End => false,
        }
    }

    /// Where the whole current from the nodes `from` to the nodes `to` enters a pour and leaves it. `None` when it can
    /// go another way: past the pour, or beside it on another layer.
    pub fn through_pour(
        &self,
        net: &NetCopper<'l>,
        node: usize,
        from: &BTreeSet<usize>,
        to: &BTreeSet<usize>,
    ) -> Option<Through> {
        let Node::Pour(pour) = net.nodes[node] else {
            return None;
        };
        let layer = self.pours[pour].layer.role;
        let mut groups = Groups::new(net.nodes.len());
        let (at_pour, others): (Vec<usize>, Vec<usize>) =
            (0..net.links.len()).partition(|i| net.links[*i].ends.contains(&node));
        for link in others.iter().map(|i| &net.links[*i]) {
            groups.join(link.ends[0], link.ends[1]);
        }
        let mut side = |nodes: &BTreeSet<usize>| -> BTreeSet<usize> {
            nodes.iter().map(|n| groups.of(*n)).collect()
        };
        let (near, far) = (side(from), side(to));
        if !near.is_disjoint(&far) {
            return None;
        }
        let elsewhere = |node: usize| {
            let mut roles = self.layers.iter().map(|l| l.role).filter(|r| *r != layer);
            roles.any(|r| self.node_is_on(net, node, r))
        };
        let leaves_layer: BTreeSet<usize> = (0..net.nodes.len())
            .filter(|n| *n != node && elsewhere(*n))
            .map(|n| groups.of(n))
            .collect();
        let mut out = Through {
            enters: Vec::new(),
            leaves: Vec::new(),
        };
        let mut beside: BTreeSet<usize> = BTreeSet::new();
        for i in at_pour {
            let group = groups.of(net.links[i].far(node));
            if near.contains(&group) {
                out.enters.push(i);
            } else if far.contains(&group) {
                out.leaves.push(i);
            } else if !beside.insert(group) && leaves_layer.contains(&group) {
                return None;
            }
        }
        (!out.enters.is_empty() && !out.leaves.is_empty()).then_some(out)
    }

    /// Where a link meets a pour: the copper that the current passes there
    fn contact(&self, net: &NetCopper<'l>, link: &Link, node: usize) -> Vec<Copper> {
        let other = link.far(node);
        match (link.run, net.nodes[other]) {
            (Some(run), _) => vec![Copper {
                radius: run.track.width / 2,
                ..Copper::point(link.place(node))
            }],
            (None, Node::Pad(id)) => pad_copper(self.layout.pad(id)),
            (None, Node::Via(i)) => vec![Copper::via(&self.layout.vias[i])],
            (None, _) => vec![Copper::point(link.place(node))],
        }
    }

    /// The copper of a net on a layer as a grid over the box of a pour; `None` where a zone waits for its fill, or the
    /// pour is too large to see a neck in it
    fn grid(&self, name: &str, pour: usize, needed: f64) -> Option<Grid> {
        let (layer, bbox) = (self.pours[pour].layer.role, self.pours[pour].area.bbox());
        let side = bbox.width().max(bbox.height()) as f64;
        let pitch = (needed / CELLS_ACROSS).max(side / SIDE_MAX);
        if pitch <= 0.0 || needed / pitch < CELLS_ACROSS_MIN {
            return None;
        }
        let items = self.items(name);
        let pours = items.pours.iter().map(|i| &self.pours[*i]);
        let pours: Vec<_> = pours.filter(|p| p.layer.role == layer).collect();
        if pours.iter().any(|p| !p.filled) {
            return None;
        }
        let count = |length: i64| (length as f64 / pitch).ceil().max(1.0) as usize;
        let (columns, rows) = (count(bbox.width()), count(bbox.height()));
        let mut grid = Grid {
            corner: bbox.min,
            pitch,
            columns,
            copper: vec![false; columns * rows],
        };
        for cell in 0..grid.copper.len() {
            let at = grid.at(cell);
            grid.copper[cell] = pours.iter().any(|p| p.area.holds(at));
        }
        let tracks = items.tracks.iter().map(|i| &self.layout.tracks[*i]);
        let mut pieces: Vec<Copper> = tracks
            .filter(|t| t.layer.role == layer)
            .map(Copper::track)
            .collect();
        let pads = items.pads.iter().map(|id| self.layout.pad(*id));
        pieces.extend(pads.filter(|p| p.on(layer)).flat_map(pad_copper));
        let vias = items.vias.iter().map(|i| &self.layout.vias[*i]);
        pieces.extend(vias.filter(|v| v.on(layer)).map(Copper::via));
        // Half a cell more, so that a track thinner than a cell is not lost between two rows
        let half = pitch / 2.0;
        for piece in &pieces {
            let Some(around) = piece.bbox() else {
                continue;
            };
            for cell in grid.cells_in(around.grown(half.ceil() as i64)) {
                grid.copper[cell] |= grid.is_near(cell, piece, half);
            }
        }
        Some(grid)
    }

    /// The first narrow place longer than `short` nm where all ways through a pour together are less than `needed` nm
    /// wide. One within `short` of where the current enters or leaves does not count. `None` when there is none, and
    /// where the pour cannot tell: it waits for its fill, or is too large for the width looked for.
    pub fn neck(
        &self,
        net: &NetCopper<'l>,
        node: usize,
        through: &Through,
        needed: f64,
        short: f64,
    ) -> Option<Neck> {
        let Node::Pour(pour) = net.nodes[node] else {
            return None;
        };
        let name = self.pours[pour].zone.net_name.as_deref()?;
        let grid = self.grid(name, pour, needed)?;
        let ends = |links: &[usize]| {
            let contacts = links
                .iter()
                .flat_map(|i| self.contact(net, &net.links[*i], node));
            let cells: Vec<usize> = contacts
                .flat_map(|c| grid.cells_at(&c, grid.pitch))
                .collect();
            (!cells.is_empty()).then(|| grid.spread(&cells, short))
        };
        let (enters, leaves) = (ends(&through.enters)?, ends(&through.leaves)?);
        if enters.iter().zip(&leaves).any(|(a, b)| *a && *b) {
            return None;
        }
        let mut free = vec![false; grid.copper.len()];
        for round in 0..ROUNDS_MAX {
            let mut flow = Flow {
                grid: &grid,
                enters: &enters,
                leaves: &leaves,
                free: &free,
                carried: vec![0.0; grid.copper.len() * FORWARD],
            };
            // One cell less, as the edge of the copper is known to half a cell on each side
            let near = flow.run((needed - grid.pitch) * STRAIGHT)?;
            let ways = flow.ways(&near);
            if ways.is_empty() {
                // The copper of the pour does not lead from one end to the other: the grid lost a thin piece
                return None;
            }
            let cells: Vec<usize> = ways.iter().flat_map(|(cells, _)| cells).copied().collect();
            let goes_on = |cell: &usize| {
                let mut around = (0..STEPS.len()).filter_map(|s| grid.next(*cell, s));
                free[*cell] || around.any(|n| free[n])
            };
            if round > 0 && cells.iter().any(goes_on) {
                let middle = |cells: &[usize]| grid.at(cells[cells.len() / 2]);
                let ways = ways.iter().map(|(cells, width)| (*width, middle(cells)));
                return Some(Neck {
                    layer: self.pours[pour].layer.role,
                    ways: ways.collect(),
                });
            }
            for (free, more) in free.iter_mut().zip(grid.spread(&cells, short)) {
                *free |= more;
            }
        }
        None
    }
}
