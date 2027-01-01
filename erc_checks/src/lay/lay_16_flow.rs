//! How much current the copper of a net can carry from its supply to its loads (`LAY-16`): the most that flows through
//! the graph of the net when each piece of a track carries no more than its width allows, and the barrel of each via no
//! more than its copper does on the way from one layer to another

use erc_analysis::board::copper::Groups;
use erc_analysis::board::graph::{BoardCopper, NetCopper, Node, Run};
use erc_model::layout::Via;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Less current than this left on a way counts as none, A
const LEAST_AMPERES: f64 = 1e-6;

/// The question: from which nodes to which, and how much
pub(super) struct Network<'c, 'l> {
    pub board: &'c BoardCopper<'l>,
    pub copper: &'c NetCopper<'l>,
    pub from: &'c BTreeSet<usize>,
    pub to: &'c BTreeSet<usize>,
    /// A
    pub needed: f64,
    /// Narrow stretches shorter than this carry anything, nm
    pub neck: f64,
}

/// The pieces of copper that limit the current
pub(super) struct Cut {
    /// What they carry together, A
    pub amperes: f64,
    /// Pieces of tracks, by index in the net's links
    pub links: Vec<usize>,
    /// Vias, by index in the layout
    pub vias: BTreeSet<usize>,
    /// The nodes on the supply's side
    pub near: BTreeSet<usize>,
}

/// What a way from node to node leads through
#[derive(Clone, Copy)]
enum Through {
    /// By index in the net's links
    Link(usize),
    /// The barrel of a via between two layers, by index in the layout
    Barrel(usize),
}

/// A way between two nodes. The nodes are those of the net, and after them one for each layer of each via.
struct Edge {
    ends: [usize; 2],
    /// A
    capacity: f64,
    through: Through,
}

impl Edge {
    fn far(&self, node: usize) -> usize {
        self.ends[usize::from(self.ends[0] == node)]
    }
}

/// The tracks and vias that keep the needed current from the loads; `None` when it gets there
pub(super) fn carry(
    network: &Network,
    amperes: &dyn Fn(&Run) -> f64,
    barrel: &dyn Fn(&Via) -> f64,
) -> Option<Cut> {
    let edges = by_layer(network, &capacities(network, amperes), barrel);
    let count = edges.iter().flat_map(|e| e.ends).max().map_or(0, |n| n + 1);
    let mut at = vec![Vec::new(); count.max(network.copper.nodes.len())];
    for (i, edge) in edges.iter().enumerate() {
        for end in edge.ends {
            at[end].push(i);
        }
    }
    // By edge, positive towards its second end
    let mut flow = vec![0.0_f64; edges.len()];
    let mut total = 0.0;
    // Each round fills up at least one edge in one direction
    for _ in 0..=2 * edges.len() {
        let came = ways(network, &at, &edges, &flow);
        let Some(end) = network.to.iter().find(|n| came.contains_key(*n)) else {
            let near: BTreeSet<usize> = came.into_keys().collect();
            let mut cut = Cut {
                amperes: total,
                links: Vec::new(),
                vias: BTreeSet::new(),
                near,
            };
            for edge in edges.iter().filter(|e| e.capacity > 0.0) {
                let [a, b] = edge.ends;
                if cut.near.contains(&a) == cut.near.contains(&b) {
                    continue;
                }
                match edge.through {
                    Through::Link(link) => cut.links.push(link),
                    Through::Barrel(via) => {
                        cut.vias.insert(via);
                    }
                }
            }
            return Some(cut);
        };
        let mut way = Vec::new();
        let mut node = *end;
        while let Some(Some(edge)) = came.get(&node) {
            let forward = edges[*edge].ends[1] == node;
            way.push((*edge, if forward { 1.0 } else { -1.0 }));
            node = edges[*edge].far(node);
        }
        let more = way
            .iter()
            .map(|(i, sign)| edges[*i].capacity - sign * flow[*i])
            .fold(f64::INFINITY, f64::min);
        total += more;
        if total >= network.needed {
            return None;
        }
        for (i, sign) in way {
            flow[i] += sign * more;
        }
    }
    None
}

/// The nodes that more current gets to, each with the edge it came by; the supply's own have none
fn ways(
    network: &Network,
    at: &[Vec<usize>],
    edges: &[Edge],
    flow: &[f64],
) -> BTreeMap<usize, Option<usize>> {
    let mut came: BTreeMap<usize, Option<usize>> =
        network.from.iter().map(|n| (*n, None)).collect();
    let mut open: VecDeque<usize> = network.from.iter().copied().collect();
    while let Some(node) = open.pop_front() {
        for i in &at[node] {
            let edge = &edges[*i];
            let far = edge.far(node);
            let used = if edge.ends[0] == node {
                flow[*i]
            } else {
                -flow[*i]
            };
            if edge.capacity - used > LEAST_AMPERES && !came.contains_key(&far) {
                came.insert(far, Some(*i));
                if network.to.contains(&far) {
                    return came;
                }
                open.push_back(far);
            }
        }
    }
    came
}

/// The links of a net with each via taken apart by layer: what meets it on one layer goes on there freely, and through
/// its barrel to the others
fn by_layer(network: &Network, capacity: &[f64], barrel: &dyn Fn(&Via) -> f64) -> Vec<Edge> {
    let (board, copper) = (network.board, network.copper);
    let layout = board.layout();
    let on = |node: usize, rank: usize| board.node_is_on(copper, node, board.layers[rank].role);
    let all = 0..board.layers.len();
    let mut edges = Vec::new();
    // The first node of each via's layers, by its own node
    let mut apart: BTreeMap<usize, usize> = BTreeMap::new();
    let mut count = copper.nodes.len();
    for (node, what) in copper.nodes.iter().enumerate() {
        let Node::Via(via) = *what else {
            continue;
        };
        apart.insert(node, count);
        let ranks: Vec<usize> = all.clone().filter(|r| on(node, *r)).collect();
        edges.extend(ranks.windows(2).map(|pair| Edge {
            ends: [count + pair[0], count + pair[1]],
            capacity: barrel(&layout.vias[via]),
            through: Through::Barrel(via),
        }));
        count += board.layers.len();
    }
    // A place on a track is on the layer of its tracks
    let mut of_spot: BTreeMap<usize, usize> = BTreeMap::new();
    for link in &copper.links {
        let rank = link.run.and_then(|r| board.rank(r.track.layer.role));
        for end in link.ends {
            if let (Some(rank), Node::Spot | Node::End) = (rank, copper.nodes[end]) {
                of_spot.insert(end, rank);
            }
        }
    }
    for (i, link) in copper.links.iter().enumerate() {
        let edge = |ends: [usize; 2]| Edge {
            ends,
            capacity: capacity[i],
            through: Through::Link(i),
        };
        if !link.ends.iter().any(|n| apart.contains_key(n)) {
            edges.push(edge(link.ends));
            continue;
        }
        let known = match link.run {
            Some(run) => board.rank(run.track.layer.role),
            None => link.ends.iter().find_map(|n| of_spot.get(n).copied()),
        };
        let shared = |rank: &usize| {
            let is_open = |n: usize| matches!(copper.nodes[n], Node::Spot | Node::End);
            link.ends.iter().all(|n| is_open(*n) || on(*n, *rank))
        };
        let ranks: Vec<usize> = match known {
            Some(rank) => vec![rank],
            None => all.clone().filter(shared).collect(),
        };
        edges.extend(ranks.into_iter().map(|rank| {
            edge(
                link.ends
                    .map(|n| apart.get(&n).map_or(n, |first| first + rank)),
            )
        }));
    }
    edges
}

/// What each link carries, A: nothing where it leads nowhere, anything where no track limits it or the narrow stretch
/// is a neck
fn capacities(network: &Network, amperes: &dyn Fn(&Run) -> f64) -> Vec<f64> {
    let copper = network.copper;
    let live = through(network);
    let mut out: Vec<f64> = copper
        .links
        .iter()
        .zip(&live)
        .map(|(link, live)| match &link.run {
            _ if !live => 0.0,
            Some(run) => amperes(run),
            None => f64::INFINITY,
        })
        .collect();
    let narrow: Vec<usize> = (0..out.len())
        .filter(|i| out[*i] > 0.0 && out[*i] < network.needed)
        .collect();
    let is_spot = |node: usize| copper.nodes[node] == Node::Spot;
    // The narrow tracks that go on in one another make up one stretch
    let mut stretches = Groups::new(copper.nodes.len());
    let bare = (0..out.len()).filter(|i| live[*i] && copper.links[*i].run.is_none());
    for i in narrow.iter().copied().chain(bare) {
        let [a, b] = copper.links[i].ends;
        if is_spot(a) && is_spot(b) {
            stretches.join(a, b);
        }
    }
    let mut lengths: BTreeMap<usize, f64> = BTreeMap::new();
    let mut of_link = Vec::new();
    for i in narrow {
        let link = &copper.links[i];
        let length = link.run.map_or(0.0, |r| r.length);
        // One between two pads, vias or pours is a stretch of its own
        let stretch = link
            .ends
            .into_iter()
            .find(|n| is_spot(*n))
            .map_or_else(|| copper.nodes.len() + i, |spot| stretches.of(spot));
        *lengths.entry(stretch).or_default() += length;
        of_link.push((i, stretch));
    }
    for (i, stretch) in of_link {
        if lengths[&stretch] < network.neck {
            out[i] = f64::INFINITY;
        }
    }
    out
}

/// Which links are on a way through the net, and not on a branch that ends at a pad without a load or at nothing
fn through(network: &Network) -> Vec<bool> {
    let copper = network.copper;
    let at = copper.by_node();
    let mut live = vec![true; copper.links.len()];
    let mut left: Vec<usize> = at.iter().map(Vec::len).collect();
    let mut open: Vec<usize> = (0..left.len()).collect();
    while let Some(node) = open.pop() {
        if left[node] != 1 || network.from.contains(&node) || network.to.contains(&node) {
            continue;
        }
        let Some(link) = at[node].iter().copied().find(|i| live[*i]) else {
            continue;
        };
        live[link] = false;
        let far = copper.links[link].far(node);
        left[node] -= 1;
        left[far] -= 1;
        open.push(far);
    }
    live
}
