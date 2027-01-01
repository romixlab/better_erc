//! How much track stands between a pad and what it has to reach, with pours and vias as no track at all, and the time
//! an edge takes over a way on a board without a stackup

use super::graph::{BoardCopper, Node};
use super::path::Path;
use erc_model::layout::PadId;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

/// The time a signal takes for a nm on a board whose stackup says too little, ps: a microstrip as wide as it is high
/// on FR-4 with a permittivity of 4.2 (Hammerstad), 5.8 ps for each mm. A track inside the board is slower.
pub const TYPICAL_PS_PER_NM: f64 = 5.8e-6;

/// The least track between a pad and the nearest place that was asked for
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// Along the tracks alone, nm, from the edge of the first pad: what lies in pads, vias and pours on the way is not
    /// in it, to about 0.1 mm
    pub track: f64,
    /// By index in [`super::graph::NetCopper::nodes`]
    pub node: usize,
    /// It goes through a pour
    pub poured: bool,
}

/// How long a signal takes over a way
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delay {
    pub ps: f64,
    /// The stackup says too little, so [`TYPICAL_PS_PER_NM`] stands for it
    pub typical: bool,
}

impl BoardCopper<'_> {
    /// The way with the least track from a pad to a node that `wanted` picks, the pad itself left out. `None` where no
    /// copper leads to one.
    pub fn track_to(&self, from: PadId, wanted: impl Fn(Node) -> bool) -> Option<Reach> {
        let copper = self.net(self.layout.pad(from).net?)?;
        let start = copper.of_pad(from)?;
        let at = copper.by_node();
        let mut done = vec![false; copper.nodes.len()];
        // Whole nanometres, so that the distances have an order
        let mut open = BinaryHeap::from([Reverse((0_u64, start, false))]);
        while let Some(Reverse((track, node, poured))) = open.pop() {
            if std::mem::replace(&mut done[node], true) {
                continue;
            }
            if node != start && wanted(copper.nodes[node]) {
                return Some(Reach {
                    track: track as f64,
                    node,
                    poured: poured || matches!(copper.nodes[node], Node::Pour(_)),
                });
            }
            let poured = poured || matches!(copper.nodes[node], Node::Pour(_));
            for link in &at[node] {
                let link = &copper.links[*link];
                let far = link.far(node);
                if !done[far] {
                    let length = link.length().round() as u64;
                    open.push(Reverse((track + length, far, poured)));
                }
            }
        }
        None
    }

    /// What the copper of a pad leads to without going over the pad `barrier`, the pad itself among it, by index in
    /// [`super::graph::NetCopper::nodes`]. `None` where the board has no copper of one of them, or they are on
    /// different nets.
    pub fn reached_without(&self, from: PadId, barrier: PadId) -> Option<BTreeSet<usize>> {
        let copper = self.net(self.layout.pad(from).net?)?;
        let start = copper.of_pad(from)?;
        let barrier = copper.of_pad(barrier)?;
        let at = copper.by_node();
        let mut seen = BTreeSet::from([start]);
        let mut open = vec![start];
        while let Some(node) = open.pop() {
            for link in &at[node] {
                let far = copper.links[*link].far(node);
                if far != barrier && seen.insert(far) {
                    open.push(far);
                }
            }
        }
        Some(seen)
    }

    /// How long a signal takes over a path: [`BoardCopper::delay`], and by [`TYPICAL_PS_PER_NM`] where the stackup
    /// says too little for it
    pub fn delay_or_typical(&self, path: &Path) -> Delay {
        match self.delay(path) {
            Some(ps) => Delay { ps, typical: false },
            None => Delay {
                ps: path.length * TYPICAL_PS_PER_NM,
                typical: true,
            },
        }
    }
}
