//! How far a pad is from the copper that spreads its current: the first via or pour on the way

use super::graph::{BoardCopper, Node};
use erc_model::layout::{PadId, Pt};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The first via or pour that the current of a pad reaches
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    /// A [`Node::Via`] or a [`Node::Pour`]
    pub node: Node,
    /// Where the way meets it
    pub at: Pt,
    /// Along the tracks to it, nm: 0 for one that touches the pad
    pub length: f64,
}

impl BoardCopper<'_> {
    /// The via or pour nearest to a pad along its tracks; `None` for a pad whose tracks reach neither. A pour that
    /// counts by its outline is one too: look at [`super::copper::Pour::filled`].
    pub fn to_spread(&self, pad: PadId) -> Option<Spread> {
        let copper = self.net(self.layout.pad(pad).net?)?;
        let from = copper.of_pad(pad)?;
        let at = copper.by_node();
        let mut best = vec![f64::INFINITY; copper.nodes.len()];
        best[from] = 0.0;
        // Ordered by whole nanometres; the exact length is in `best`
        let mut open = BinaryHeap::from([(Reverse(0_i64), from, copper.at[from])]);
        while let Some((Reverse(rank), node, place)) = open.pop() {
            if rank > best[node].round() as i64 {
                continue;
            }
            if matches!(copper.nodes[node], Node::Via(_) | Node::Pour(_)) {
                return Some(Spread {
                    node: copper.nodes[node],
                    at: place,
                    length: best[node],
                });
            }
            for link in &at[node] {
                let link = &copper.links[*link];
                let far = link.far(node);
                let length = best[node] + link.length();
                if length < best[far] {
                    best[far] = length;
                    open.push((Reverse(length.round() as i64), far, link.place(far)));
                }
            }
        }
        None
    }
}
