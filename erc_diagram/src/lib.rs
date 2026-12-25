//! The block diagram as a picture (VIEW-9, VIEW-61): what the Blocks page of the app draws.
//!
//! A closed block is a node, an open one and a linked board a frame. A harness is a line between a row of each of its
//! blocks: the row names it and counts its signals.

mod colours;

pub use colours::{harness_color, kind_color};

use better_erc::workspace::query::{
    Block, BlockDiagram, BlockId, BlockKind, Harness, HarnessFlow, HarnessId, HarnessKind,
    SupplyTag,
};
use better_erc::workspace::{ItemRef, ProjectName};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ve_diagram::{Arrow, Diagram, Edge, EdgeId, Frame, Item, Node, Port, PortPlace, Row, Side};
use ve_theme::Tokens;

/// The width of a line with one signal, points
const WIDTH_MIN: f32 = 1.5;
/// The most a line with many signals gets, points
const WIDTH_MAX: f32 = 5.0;
/// How many rails a block lists before the row says how many there are; all are in its tooltip
const RAILS_MAX: usize = 3;

/// What of the diagrams is drawn
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shown {
    /// Supplies as lines too, beside the tags on the blocks
    pub supply_lines: bool,
    /// The kinds of harness left out
    pub hidden: BTreeSet<HarnessKind>,
    /// The blocks of other kinds are dimmed
    pub only: Option<BlockKind>,
}

impl Shown {
    /// Whether a harness of this kind is drawn as a line
    pub fn draws(&self, kind: HarnessKind) -> bool {
        !self.hidden.contains(&kind) && (kind != HarnessKind::Supply || self.supply_lines)
    }
}

/// A block or a harness of one of the diagrams
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Meaning {
    Block(ProjectName, BlockId),
    Harness(ProjectName, HarnessId),
}

/// What a node, line or frame stands for
#[derive(Debug)]
struct Stands {
    meaning: Option<Meaning>,
    /// What a click on it selects
    items: Vec<ItemRef>,
}

/// A diagram with what its items stand for
#[derive(Debug)]
pub struct BlockPicture {
    pub diagram: Diagram,
    stands: HashMap<Item, Stands>,
}

impl BlockPicture {
    /// The picture of `diagrams`, side by side
    pub fn new(diagrams: &[BlockDiagram], shown: &Shown, tokens: &Tokens) -> BlockPicture {
        let mut picture = BlockPicture {
            diagram: Diagram::new(),
            stands: HashMap::new(),
        };
        let boards: usize = diagrams.iter().map(|d| d.boards.len()).sum();
        for diagram in diagrams {
            let mut draw = Draw {
                picture: &mut picture,
                diagram,
                shown,
                tokens,
                has_boards: boards > 1,
                rows: BTreeMap::new(),
            };
            draw.all();
        }
        picture
    }

    /// What a click on an item selects
    pub fn items(&self, item: &Item) -> &[ItemRef] {
        self.stands.get(item).map_or(&[], |s| &s.items)
    }

    /// The block or harness an item stands for; `None` for the frame of a board
    pub fn meaning(&self, item: &Item) -> Option<&Meaning> {
        self.stands.get(item)?.meaning.as_ref()
    }

    /// The node that stands for one of `wanted`, else the line that does
    pub fn find(&self, wanted: impl Fn(&[ItemRef]) -> bool) -> Option<Item> {
        let nodes = self.diagram.nodes().iter();
        let nodes = nodes.map(|n| Item::Node(n.id.clone()));
        let edges = self.diagram.edges().iter();
        let edges = edges.map(|e| Item::Edge(e.id.clone()));
        nodes.chain(edges).find(|item| wanted(self.items(item)))
    }
}

/// One diagram while it is drawn
struct Draw<'a> {
    picture: &'a mut BlockPicture,
    diagram: &'a BlockDiagram,
    shown: &'a Shown,
    tokens: &'a Tokens,
    /// Whether each board gets a frame
    has_boards: bool,
    /// The row of each harness at each of its blocks, one below the other
    rows: BTreeMap<(&'a BlockId, &'a HarnessId), usize>,
}

impl<'a> Draw<'a> {
    fn all(&mut self) {
        if self.has_boards {
            for board in &self.diagram.boards {
                let id = board.item.to_string();
                let frame = Frame::new(id.as_str(), board.name.as_str());
                let item = Item::Frame(frame.id.clone());
                self.picture.diagram.frame(frame);
                self.stands(item, None, vec![board.item.clone()]);
            }
        }
        let harnesses = self.diagram.harnesses.iter();
        let harnesses: Vec<&'a Harness> = harnesses.filter(|h| self.shown.draws(h.kind)).collect();
        for block in &self.diagram.blocks {
            if block.is_open {
                self.frame(block);
            } else {
                self.node(block, &harnesses);
            }
        }
        for harness in harnesses {
            self.edge(harness);
        }
    }

    fn stands(&mut self, item: Item, meaning: Option<Meaning>, items: Vec<ItemRef>) {
        self.picture.stands.insert(item, Stands { meaning, items });
    }

    fn key(&self, block: &BlockId) -> String {
        format!("{} {block}", self.diagram.project)
    }

    /// The frame a block is in: the open block around it, else its board
    fn around(&self, block: &Block) -> Option<String> {
        let board = || self.has_boards.then(|| block.board.to_string());
        block.parent.as_ref().map(|p| self.key(p)).or_else(board)
    }

    fn meaning(&self, block: &Block) -> Option<Meaning> {
        Some(Meaning::Block(
            self.diagram.project.clone(),
            block.id.clone(),
        ))
    }

    fn frame(&mut self, block: &Block) {
        let key = self.key(&block.id);
        let mut frame = Frame::new(key.as_str(), title(block))
            .color(kind_color(block.kind, self.tokens))
            .tooltip(tooltip(block));
        if let Some(around) = self.around(block) {
            frame = frame.parent(around.as_str());
        }
        let item = Item::Frame(frame.id.clone());
        self.picture.diagram.frame(frame);
        self.stands(item, self.meaning(block), items_of(block));
    }

    fn node(&mut self, block: &'a Block, harnesses: &[&'a Harness]) {
        let key = self.key(&block.id);
        let is_other = self.shown.only.is_some_and(|kind| kind != block.kind);
        let mut node = Node::new(key.as_str(), title(block))
            .color(kind_color(block.kind, self.tokens))
            .dimmed(is_other)
            .tooltip(tooltip(block));
        if let Some(around) = self.around(block) {
            node = node.frame(around.as_str());
        }
        if let Some(text) = &block.text {
            node = node.row(Row::new(text.as_str(), ""));
        }
        for (label, is_source) in [("Makes", true), ("Takes", false)] {
            let tags: Vec<&SupplyTag> = { &block.supplies }
                .iter()
                .filter(|t| t.is_source == is_source)
                .collect();
            if !tags.is_empty() {
                let row = Row::new(label, rails(&tags));
                node = node.row(row.color(self.tokens.colors.kinds.power));
            }
        }
        for harness in harnesses {
            let side = match (harness.a == block.id, harness.b == block.id) {
                (true, _) if harness.flow == HarnessFlow::BToA => Side::Left,
                (true, _) => Side::Right,
                (_, true) if harness.flow == HarnessFlow::BToA => Side::Right,
                (_, true) => Side::Left,
                _ => continue,
            };
            let at = node.rows.len();
            self.rows.insert((&block.id, &harness.id), at);
            node = node
                .row(harness_row(harness).color(harness_color(harness.kind, self.tokens)))
                .port(Port::new(side, port(at)).at(PortPlace::Row(at)));
        }
        let item = Item::Node(node.id.clone());
        self.picture.diagram.node(node);
        self.stands(item, self.meaning(block), items_of(block));
    }

    fn edge(&mut self, harness: &'a Harness) {
        let end = |block: &'a BlockId| {
            let at = self.rows.get(&(block, &harness.id))?;
            Some((self.key(block), port(*at)))
        };
        let (Some(a), Some(b)) = (end(&harness.a), end(&harness.b)) else {
            return;
        };
        let (from, to, arrow) = match harness.flow {
            HarnessFlow::AToB => (a, b, Arrow::To),
            HarnessFlow::BToA => (b, a, Arrow::To),
            HarnessFlow::Both => (a, b, Arrow::Both),
            HarnessFlow::Unknown => (a, b, Arrow::None),
        };
        let ends = |(node, port): (String, String)| (node.as_str().into(), port);
        let edge = Edge::new::<(ve_diagram::NodeId, String), (ve_diagram::NodeId, String)>(
            ends(from),
            ends(to),
        )
        .arrow(arrow)
        .width(width(harness.count()))
        .color(harness_color(harness.kind, self.tokens))
        .tooltip(harness_tooltip(harness));
        let id: EdgeId = edge.id.clone();
        self.picture.diagram.edge(edge);
        let project = self.diagram.project.clone();
        let meaning = Meaning::Harness(project, harness.id.clone());
        self.stands(Item::Edge(id), Some(meaning), harness.items());
    }
}

fn port(row: usize) -> String {
    format!("row {row}")
}

/// The title with how many of the same the block stands for
fn title(block: &Block) -> String {
    match block.alike.len() {
        0 | 1 => block.title.clone(),
        count => format!("{count} x {}", block.title),
    }
}

fn items_of(block: &Block) -> Vec<ItemRef> {
    let main = block.alike.iter().map(|m| m.item.clone());
    let main: Vec<ItemRef> = main.collect();
    if !main.is_empty() {
        return main;
    }
    match &block.sheet {
        Some(sheet) => vec![sheet.item.clone()],
        None => block.parts.iter().map(|p| p.item.clone()).collect(),
    }
}

fn tooltip(block: &Block) -> String {
    let mut lines = vec![title(block)];
    lines.extend(block.text.clone());
    if block.alike.len() > 1 {
        let names: Vec<&str> = block.alike.iter().map(|m| &*m.name).collect();
        lines.push(names.join(", "));
    }
    lines.push(match block.parts.len() {
        1 => "1 part".to_owned(),
        count => format!("{count} parts"),
    });
    for (label, is_source) in [("Makes", true), ("Takes", false)] {
        let tags = block.supplies.iter().filter(|t| t.is_source == is_source);
        let names: Vec<&str> = tags.map(|t| bare(&t.net.name)).collect();
        if !names.is_empty() {
            lines.push(format!("{label} {}", names.join(", ")));
        }
    }
    lines.join("\n")
}

fn bare(net: &str) -> &str {
    better_erc::analysis::names::base(net)
}

fn rails(tags: &[&SupplyTag]) -> String {
    if tags.len() > RAILS_MAX {
        return format!("{} supplies", tags.len());
    }
    let names: Vec<&str> = tags.iter().map(|t| bare(&t.net.name)).collect();
    names.join(", ")
}

/// The name of a harness and how many signals it carries
fn harness_row(harness: &Harness) -> Row {
    let count = harness.count();
    let says_count = matches!(harness.kind, HarnessKind::Signals | HarnessKind::Supply);
    let value = if says_count {
        String::new()
    } else {
        count.to_string()
    };
    Row::new(harness.name.as_str(), value).tooltip(harness_tooltip(harness))
}

fn harness_tooltip(harness: &Harness) -> String {
    let mut lines = vec![format!("{}: {}", harness.kind.name(), harness.name)];
    lines.extend(harness.lines.iter().map(|line| {
        let net = bare(&line.net.name);
        match &line.signal {
            Some(signal) if signal != net => format!("{signal}: {net}"),
            _ => net.to_owned(),
        }
    }));
    lines.join("\n")
}

/// Wider with each doubling of the signals
fn width(signals: usize) -> f32 {
    let doublings = signals.max(1).ilog2();
    (WIDTH_MIN + 0.7 * doublings as f32).min(WIDTH_MAX)
}
