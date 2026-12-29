//! The way through the wires of one net on one sheet, from where power comes in to where it is taken.
//!
//! The wires become a graph, cut where something joins them. A piece that is the only way between its two sides has a
//! direction when power comes from one side and is taken on the other. A piece of a loop has none.

use erc_model::geometry::Segment;
use erc_model::{PartId, Pt};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// A straight piece of wire that charge moves along
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// From the side of the source to the side of the loads
    pub line: Segment,
    /// How far its start is from the nearest source along the wires, nanometres
    pub before: i64,
}

/// What brings the power in at an end
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Origin {
    Part(PartId),
    /// It comes from beyond these wires: through a label, a power symbol or a sheet pin
    Beyond,
}

/// Something that the wires reach
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct End {
    pub at: Pt,
    /// Where the line of a pin meets its part, for a pin with a line
    pub root: Option<Pt>,
    pub source: Option<Origin>,
    /// Whether power is taken here
    pub is_sink: bool,
}

/// How many ends of each sort some of the wires reach
#[derive(Clone, Copy, Debug, Default)]
struct Reach {
    sources: usize,
    sinks: usize,
}

impl Reach {
    fn with(self, other: Reach) -> Reach {
        Reach {
            sources: self.sources + other.sources,
            sinks: self.sinks + other.sinks,
        }
    }

    fn without(self, part: Reach) -> Reach {
        Reach {
            sources: self.sources - part.sources,
            sinks: self.sinks - part.sinks,
        }
    }
}

/// A piece of wire between two nodes
#[derive(Clone, Copy, Debug)]
struct Step {
    edge: usize,
    to: usize,
}

#[derive(Debug, Default)]
struct Graph {
    at: Vec<Pt>,
    /// Of each node, the pieces that start there
    steps: Vec<Vec<Step>>,
    edges: usize,
    /// The ends at each node
    ends: Vec<Reach>,
    /// The nodes on the wires; the end of a pin at its part is none of them, as parts may touch there
    on_wire: BTreeMap<Pt, usize>,
}

/// The graph walked in depth from one node
#[derive(Debug)]
struct Walk {
    /// The nodes in the order they are entered
    order: Vec<usize>,
    /// Of each node, the place in `order`
    entered: Vec<Option<usize>>,
    /// Of each node, the piece it was entered by, seen from it
    back: Vec<Option<Step>>,
}

/// The pieces of `wires` with a direction. `joints` are the junctions, each of which joins the wires it lies on.
pub(super) fn runs(wires: &[Segment], joints: &[Pt], ends: &[End]) -> Vec<Run> {
    let graph = Graph::of(wires, joints, ends);
    let origins: BTreeSet<Origin> = ends.iter().filter_map(|e| e.source).collect();
    let before = graph.distances();
    let mut walk = Walk {
        order: Vec::with_capacity(graph.at.len()),
        entered: vec![None; graph.at.len()],
        back: vec![None; graph.at.len()],
    };
    let mut out = Vec::new();
    for start in 0..graph.at.len() {
        if walk.entered[start].is_none() {
            let first = walk.order.len();
            graph.walk(start, &mut walk);
            let directed = graph.directed(&walk, first, origins.len() == 1);
            out.extend(directed.into_iter().filter_map(|(from, to)| {
                let line = Segment::new(graph.at[from], graph.at[to]);
                let before = before[from]?;
                Some(Run { line, before })
            }));
        }
    }
    out
}

impl Graph {
    fn of(wires: &[Segment], joints: &[Pt], ends: &[End]) -> Graph {
        let cuts: BTreeSet<Pt> = joints
            .iter()
            .copied()
            .chain(ends.iter().map(|e| e.at))
            .collect();
        // Wires that lie on each other are one
        let mut pieces: BTreeSet<(Pt, Pt)> = BTreeSet::new();
        for wire in wires {
            let along = |p: &Pt| Segment::new(wire.a, *p).len();
            let mut points: Vec<Pt> = cuts.iter().copied().filter(|p| wire.contains(*p)).collect();
            points.extend([wire.a, wire.b]);
            points.sort_by_key(along);
            points.dedup();
            pieces.extend(points.windows(2).map(|p| (p[0].min(p[1]), p[0].max(p[1]))));
        }
        let mut graph = Graph::default();
        for (a, b) in pieces {
            let (a, b) = (graph.node(a), graph.node(b));
            graph.join(a, b);
        }
        for end in ends {
            let mut node = graph.node(end.at);
            if let Some(root) = end.root {
                let inner = graph.add(root);
                graph.join(node, inner);
                node = inner;
            }
            let own = Reach {
                sources: usize::from(end.source.is_some()),
                sinks: usize::from(end.is_sink),
            };
            graph.ends[node] = graph.ends[node].with(own);
        }
        graph
    }

    fn add(&mut self, at: Pt) -> usize {
        self.at.push(at);
        self.steps.push(Vec::new());
        self.ends.push(Reach::default());
        self.at.len() - 1
    }

    /// The node on the wires at a point
    fn node(&mut self, at: Pt) -> usize {
        if let Some(node) = self.on_wire.get(&at) {
            return *node;
        }
        let node = self.add(at);
        self.on_wire.insert(at, node);
        node
    }

    fn join(&mut self, a: usize, b: usize) {
        let edge = self.edges;
        self.edges += 1;
        self.steps[a].push(Step { edge, to: b });
        self.steps[b].push(Step { edge, to: a });
    }

    fn length(&self, a: usize, b: usize) -> i64 {
        let (a, b) = (self.at[a], self.at[b]);
        ((a.x - b.x) as f64).hypot((a.y - b.y) as f64).round() as i64
    }

    /// How far each node is from the nearest source, nanometres; `None` where no source is joined to it
    fn distances(&self) -> Vec<Option<i64>> {
        let mut out = vec![None; self.at.len()];
        let sources = (0..self.at.len()).filter(|n| self.ends[*n].sources > 0);
        let mut open: BinaryHeap<Reverse<(i64, usize)>> =
            sources.map(|n| Reverse((0, n))).collect();
        while let Some(Reverse((far, node))) = open.pop() {
            if out[node].is_some() {
                continue;
            }
            out[node] = Some(far);
            let next = self.steps[node].iter().filter(|s| out[s.to].is_none());
            open.extend(next.map(|s| Reverse((far + self.length(node, s.to), s.to))));
        }
        out
    }

    /// Enters every node that is joined to `start`
    fn walk(&self, start: usize, walk: &mut Walk) {
        walk.entered[start] = Some(walk.order.len());
        walk.order.push(start);
        let mut open = vec![(start, 0)];
        while let Some((node, next)) = open.pop() {
            let Some(step) = self.steps[node].get(next).copied() else {
                continue;
            };
            open.push((node, next + 1));
            if walk.entered[step.to].is_none() {
                walk.entered[step.to] = Some(walk.order.len());
                walk.order.push(step.to);
                walk.back[step.to] = Some(Step {
                    edge: step.edge,
                    to: node,
                });
                open.push((step.to, 0));
            }
        }
    }

    /// The pieces with a direction among the nodes entered from place `first` on, each from its source to its load.
    ///
    /// A piece in no loop parts the nodes in two sides. With one origin, power goes to the side that takes it. With
    /// several, no more is said of a piece that has them on both sides.
    fn directed(&self, walk: &Walk, first: usize, is_single: bool) -> Vec<(usize, usize)> {
        let own = &walk.order[first..];
        let place = |node: usize| walk.entered[node].unwrap_or(usize::MAX);
        // The earliest place that the nodes behind each one reach without the piece it was entered by
        let mut earliest: Vec<usize> = (0..self.at.len()).map(place).collect();
        let mut behind = self.ends.clone();
        for node in own.iter().rev().copied() {
            let back = walk.back[node].map(|s| s.edge);
            for step in self.steps[node].iter().filter(|s| Some(s.edge) != back) {
                let is_behind = walk.back[step.to].is_some_and(|s| s.edge == step.edge);
                let there = if is_behind {
                    behind[node] = behind[node].with(behind[step.to]);
                    earliest[step.to]
                } else {
                    place(step.to)
                };
                earliest[node] = earliest[node].min(there);
            }
        }
        let Some(all) = own.first().map(|start| behind[*start]) else {
            return Vec::new();
        };
        let pieces = own.iter().copied().filter_map(|node| {
            let back = walk.back[node]?;
            if earliest[node] != place(node) {
                return None;
            }
            let (far, near) = (behind[node], all.without(behind[node]));
            let outward = near.sources > 0 && far.sinks > 0;
            let inward = far.sources > 0 && near.sinks > 0;
            let is_told = is_single || near.sources == 0 || far.sources == 0;
            match (outward, inward) {
                (true, false) if is_told => Some((back.to, node)),
                (false, true) if is_told => Some((node, back.to)),
                _ => None,
            }
        });
        pieces.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i64, y: i64) -> Pt {
        Pt::new(x, y)
    }

    fn wire(a: (i64, i64), b: (i64, i64)) -> Segment {
        Segment::new(at(a.0, a.1), at(b.0, b.1))
    }

    fn source(part: usize, x: i64, y: i64) -> End {
        End {
            at: at(x, y),
            root: None,
            source: Some(Origin::Part(PartId::from_index(part))),
            is_sink: false,
        }
    }

    fn label(x: i64, y: i64) -> End {
        End {
            source: Some(Origin::Beyond),
            ..source(0, x, y)
        }
    }

    fn sink(x: i64, y: i64) -> End {
        End {
            source: None,
            is_sink: true,
            ..source(0, x, y)
        }
    }

    /// A pin that nothing is known to go into, such as that of a pull-up
    fn idle(x: i64, y: i64) -> End {
        End {
            source: None,
            ..source(0, x, y)
        }
    }

    /// A run's start, its end and how far the start is from the source
    type Seen = ((i64, i64), (i64, i64), i64);

    /// Each run, in order
    fn found(wires: &[Segment], joints: &[Pt], ends: &[End]) -> Vec<Seen> {
        let runs = runs(wires, joints, ends).into_iter();
        let mut out: Vec<_> = runs
            .map(|r| {
                let (a, b) = (r.line.a, r.line.b);
                ((a.x, a.y), (b.x, b.y), r.before)
            })
            .collect();
        out.sort_unstable();
        out
    }

    #[test]
    fn charge_goes_from_the_source_to_the_load_however_the_wire_is_drawn() {
        for wire in [wire((0, 0), (10, 0)), wire((10, 0), (0, 0))] {
            let runs = found(&[wire], &[], &[source(1, 0, 0), sink(10, 0)]);
            assert_eq!(runs, [((0, 0), (10, 0), 0)]);
        }
    }

    #[test]
    fn a_branch_moves_only_where_a_load_is_behind_it() {
        let wires = [
            wire((0, 0), (20, 0)),
            wire((10, 0), (10, 5)),
            wire((15, 0), (15, 5)),
        ];
        let joints = [at(10, 0), at(15, 0)];
        let ends = [source(1, 0, 0), idle(10, 5), sink(15, 5), sink(20, 0)];
        let expected = [
            ((0, 0), (10, 0), 0),
            ((10, 0), (15, 0), 10),
            ((15, 0), (15, 5), 15),
            ((15, 0), (20, 0), 15),
        ];
        assert_eq!(found(&wires, &joints, &ends), expected);
    }

    #[test]
    fn wires_that_cross_without_a_junction_are_not_joined() {
        let wires = [wire((0, 0), (20, 0)), wire((10, -5), (10, 5))];
        let ends = [source(1, 0, 0), sink(20, 0), sink(10, 5)];
        assert_eq!(found(&wires, &[], &ends), [((0, 0), (20, 0), 0)]);
    }

    #[test]
    fn a_loop_stands_still_and_the_wires_to_and_from_it_move() {
        let wires = [
            wire((0, 0), (10, 0)),
            wire((10, 0), (20, 0)),
            wire((10, 0), (10, 5)),
            wire((10, 5), (20, 5)),
            wire((20, 5), (20, 0)),
            wire((20, 0), (30, 0)),
        ];
        let ends = [source(1, 0, 0), sink(30, 0)];
        let expected = [((0, 0), (10, 0), 0), ((20, 0), (30, 0), 20)];
        assert_eq!(found(&wires, &[], &ends), expected);
    }

    #[test]
    fn between_two_sources_nothing_moves() {
        let wires = [wire((0, 0), (10, 0)), wire((10, 0), (20, 0))];
        let ends = [source(1, 0, 0), source(2, 10, 0), sink(20, 0)];
        assert_eq!(found(&wires, &[], &ends), [((10, 0), (20, 0), 0)]);
        let ends = [source(1, 0, 0), source(2, 20, 0), sink(10, 0)];
        let runs = found(&wires, &[], &ends);
        assert_eq!(runs, [((0, 0), (10, 0), 0), ((20, 0), (10, 0), 0)]);
        let ends = [source(1, 0, 0), sink(0, 0), source(2, 20, 0), sink(20, 0)];
        assert!(found(&wires, &[], &ends).is_empty());
    }

    #[test]
    fn two_pins_of_one_source_go_the_same_way() {
        let wires = [wire((0, 0), (10, 0)), wire((10, 0), (20, 0))];
        let ends = [source(1, 0, 0), source(1, 10, 0), sink(20, 0)];
        let expected = [((0, 0), (10, 0), 0), ((10, 0), (20, 0), 0)];
        assert_eq!(found(&wires, &[], &ends), expected);
    }

    #[test]
    fn a_label_is_a_source_like_a_pin() {
        let ends = [label(0, 0), sink(10, 0)];
        let runs = found(&[wire((0, 0), (10, 0))], &[], &ends);
        assert_eq!(runs, [((0, 0), (10, 0), 0)]);
    }

    #[test]
    fn the_line_of_a_pin_is_part_of_the_way() {
        let from = End {
            root: Some(at(-3, 0)),
            ..source(1, 0, 0)
        };
        let to = End {
            root: Some(at(13, 0)),
            ..sink(10, 0)
        };
        let expected = [
            ((-3, 0), (0, 0), 0),
            ((0, 0), (10, 0), 3),
            ((10, 0), (13, 0), 13),
        ];
        let runs = found(&[wire((0, 0), (10, 0))], &[], &[from, to]);
        assert_eq!(runs, expected);
    }

    #[test]
    fn wires_on_each_other_and_empty_ones_are_no_loop() {
        let wires = [
            wire((0, 0), (10, 0)),
            wire((10, 0), (0, 0)),
            wire((5, 0), (5, 0)),
        ];
        let runs = found(&wires, &[], &[source(1, 0, 0), sink(10, 0)]);
        assert_eq!(runs, [((0, 0), (10, 0), 0)]);
    }

    #[test]
    fn without_a_source_or_without_a_load_nothing_moves() {
        let wires = [wire((0, 0), (10, 0))];
        assert!(found(&wires, &[], &[idle(0, 0), sink(10, 0)]).is_empty());
        assert!(found(&wires, &[], &[source(1, 0, 0), idle(10, 0)]).is_empty());
        assert!(found(&[], &[], &[]).is_empty());
    }
}
