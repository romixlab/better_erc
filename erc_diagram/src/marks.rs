//! What of the picture is selected, and what stands out around it while the rest is dimmed.

use crate::{BlockPicture, Meaning};
use better_erc::workspace::ItemRef;
use std::collections::{BTreeMap, BTreeSet};
use ve_diagram::{Diagram, FrameId, Item, NodeId};

/// Something of the picture that can be selected
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    Item(Item),
    /// One of [`BlockPicture::minor`], by its place there
    Minor(usize),
}

/// A line of little weight that shows because of a box at one of its ends
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// Into [`BlockPicture::minor`]
    pub minor: usize,
    /// Whether the box is where the line starts, so its name belongs to the other end
    pub is_from: bool,
}

/// The picture around a selection
#[derive(Debug)]
pub struct Standout {
    /// The diagram with the rest dimmed
    pub diagram: Diagram,
    pub minor: Vec<Reach>,
}

impl BlockPicture {
    /// What a mark selects
    pub fn items_of(&self, mark: &Mark) -> &[ItemRef] {
        match mark {
            Mark::Item(item) => self.items(item),
            Mark::Minor(at) => self.minor.get(*at).map_or(&[], |m| &m.items),
        }
    }

    /// The block, sheet or harness a mark stands for
    pub fn meaning_of(&self, mark: &Mark) -> Option<&Meaning> {
        match mark {
            Mark::Item(item) => self.meaning(item),
            Mark::Minor(at) => self.minor.get(*at).map(|m| &m.meaning),
        }
    }

    /// The box or line to mark for a selection: `chosen` while its items are selected, else what stands for exactly
    /// these items, else for one of them
    pub fn marked(&self, chosen: Option<&Meaning>, selection: &BTreeSet<ItemRef>) -> Option<Mark> {
        if selection.is_empty() {
            return None;
        }
        let is_in =
            |items: &[ItemRef]| !items.is_empty() && items.iter().all(|i| selection.contains(i));
        let clicked = chosen.and_then(|chosen| {
            let is_it = |mark: &Mark| self.meaning_of(mark) == Some(chosen);
            self.marks().find(is_it)
        });
        clicked
            .filter(|mark| is_in(self.items_of(mark)))
            .or_else(|| {
                let is_all = |items: &[ItemRef]| items.len() == selection.len() && is_in(items);
                self.marks().find(|mark| is_all(self.items_of(mark)))
            })
            .or_else(|| {
                let has = |items: &[ItemRef]| items.iter().any(|i| selection.contains(i));
                let minor = || self.minor.iter().position(|m| has(&m.items));
                let item = self.find(has).map(Mark::Item);
                item.or_else(|| minor().map(Mark::Minor))
            })
    }

    /// Everything that can be marked: boxes, frames, lines
    fn marks(&self) -> impl Iterator<Item = Mark> {
        let items = self.nodes().chain(self.frames()).chain(self.edges());
        let minor = (0..self.minor.len()).map(Mark::Minor);
        items.map(Mark::Item).chain(minor)
    }

    /// The picture with what belongs to the selection, marked at `mark`, as it was and the rest dimmed: a box or
    /// frame stands with all it is joined to, a net with every line that carries it
    pub fn around(&self, mark: &Mark, selection: &BTreeSet<ItemRef>) -> Standout {
        let is_selected = |items: &[ItemRef]| items.iter().any(|i| selection.contains(i));
        let own: BTreeSet<NodeId> = match mark {
            Mark::Item(Item::Node(node)) => {
                let nodes = self.diagram.nodes().iter().map(|n| &n.id);
                let nodes = nodes.filter(|n| is_selected(self.items(&Item::Node((*n).clone()))));
                nodes.chain([node]).cloned().collect()
            }
            Mark::Item(Item::Frame(frame)) => self.inside(frame),
            Mark::Item(Item::Edge(_)) | Mark::Minor(_) => BTreeSet::new(),
        };
        let is_frame = matches!(mark, Mark::Item(Item::Frame(_)));
        let mut lit = own.clone();
        let mut diagram = Diagram::new();
        let is_net = matches!(mark, Mark::Item(Item::Edge(_)) | Mark::Minor(_));
        let mut edges = self.diagram.edges().to_vec();
        for edge in &mut edges {
            let (from, to) = (&edge.id.from.node, &edge.id.to.node);
            let is_lit = match is_net {
                true => is_selected(self.items(&Item::Edge(edge.id.clone()))),
                false => own.contains(from) || own.contains(to),
            };
            if is_lit {
                lit.extend([from.clone(), to.clone()]);
            }
            edge.dimmed |= !is_lit;
        }
        let mut minor = match is_frame {
            true => self.leaving(&own),
            false => self.reaches(&own),
        };
        if is_net {
            let on_it = self.minor.iter().enumerate();
            let on_it = on_it.filter(|(_, m)| is_selected(&m.items));
            let reach = |(minor, _)| Reach {
                minor,
                is_from: true,
            };
            minor.extend(on_it.map(reach));
        }
        for reach in &minor {
            let line = &self.minor[reach.minor];
            lit.extend([line.from.clone(), line.to.clone()]);
        }
        for frame in self.diagram.frames() {
            diagram.frame(frame.clone());
        }
        for node in self.diagram.nodes() {
            let is_dimmed = node.dimmed || !lit.contains(&node.id);
            diagram.node(node.clone().dimmed(is_dimmed));
        }
        for edge in edges {
            diagram.edge(edge);
        }
        Standout { diagram, minor }
    }

    /// The lines of little weight at a box, or that leave a frame; none at another line
    pub fn minor_at(&self, item: &Item) -> Vec<Reach> {
        match item {
            Item::Node(node) => self.reaches(&[node.clone()].into()),
            Item::Frame(frame) => self.leaving(&self.inside(frame)),
            Item::Edge(_) => Vec::new(),
        }
    }

    /// The lines from a node in `own` to one that is not: those between two of them would be a web
    fn leaving(&self, own: &BTreeSet<NodeId>) -> Vec<Reach> {
        let mut reaches = self.reaches(own);
        reaches.retain(|reach| {
            let line = &self.minor[reach.minor];
            own.contains(&line.from) != own.contains(&line.to)
        });
        reaches
    }

    fn reaches(&self, own: &BTreeSet<NodeId>) -> Vec<Reach> {
        let lines = self.minor.iter().enumerate();
        let reaches = lines.filter_map(|(minor, line)| {
            let is_from = own.contains(&line.from);
            (is_from || own.contains(&line.to)).then_some(Reach { minor, is_from })
        });
        reaches.collect()
    }

    /// The nodes in a frame and in those within it
    fn inside(&self, frame: &FrameId) -> BTreeSet<NodeId> {
        let parents: BTreeMap<&FrameId, &FrameId> = { self.diagram.frames().iter() }
            .filter_map(|f| Some((&f.id, f.parent.as_ref()?)))
            .collect();
        let is_in = |own: &FrameId| {
            let mut chain = std::iter::successors(Some(own), |f| parents.get(f).copied());
            chain.any(|f| f == frame)
        };
        let nodes = self.diagram.nodes().iter();
        let nodes = nodes.filter(|n| n.frame.as_ref().is_some_and(is_in));
        nodes.map(|n| n.id.clone()).collect()
    }
}
