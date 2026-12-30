//! The block diagram as a picture (VIEW-9, VIEW-61): what the Blocks page of the app draws.
//!
//! A closed block is a node, an open one and a linked board a frame. A harness is a line between a row of each of its
//! blocks: the row names it and counts its signals.
//!
//! | File | What it has |
//! |---|---|
//! | `sheets` | the frame of each sheet at the functions level, and which of them are folded to a box |
//! | `lines` | which harnesses are one line, and which have little weight |
//! | `draw` | the nodes, frames and edges |
//! | `marks` | what of the picture is selected, and what stands out around it |
//! | `words` | titles and tooltips |

mod colours;
mod draw;
mod lines;
mod marks;
mod sheets;
mod words;

pub use colours::{harness_color, kind_color};
pub use marks::{Mark, Reach, Standout};
pub use sheets::{SheetBlocks, UNFOLDED_BLOCKS_MAX, sheets};

use better_erc::workspace::query::{BlockDiagram, BlockId, BlockKind, HarnessId, HarnessKind};
use better_erc::workspace::{ItemRef, ProjectName};
use egui::Color32;
use serde::{Deserialize, Serialize};
use sheets::Folds;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ve_diagram::{Arrow, Diagram, Item, NodeId};
use ve_theme::Tokens;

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
    /// The harnesses of little weight as lines all the time, not only those of the selected block
    pub minor_lines: bool,
    /// The sheets that a person folded to a box (`true`) or shows with their blocks; the others follow
    /// [`UNFOLDED_BLOCKS_MAX`]
    pub folds: BTreeMap<ItemRef, bool>,
}

impl Shown {
    /// Whether a harness of this kind is drawn as a line
    pub fn draws(&self, kind: HarnessKind) -> bool {
        !self.hidden.contains(&kind) && (kind != HarnessKind::Supply || self.supply_lines)
    }
}

/// How many lines of little weight there are, whether they are drawn or wait for a selection
pub fn count_minor(diagrams: &[BlockDiagram], shown: &Shown) -> usize {
    let mut sheets = sheets(diagrams, shown);
    let mut count = 0;
    for diagram in diagrams {
        let (own, others) = sheets
            .into_iter()
            .partition(|s| s.project == &diagram.project);
        sheets = others;
        let folds = Folds::new(diagram, own);
        let drawn = diagram.harnesses.iter().filter(|h| shown.draws(h.kind));
        let lines = lines::lines(drawn, &folds);
        count += lines.iter().filter(|l| l.is_minor()).count();
    }
    count
}

/// What an item of the picture stands for
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Meaning {
    Block(ProjectName, BlockId),
    /// The frame of a sheet, or the box it is folded to
    Sheet(ProjectName, ItemRef),
    /// The harnesses drawn as one line
    Harnesses(ProjectName, Vec<HarnessId>),
}

/// What a node, line or frame stands for
#[derive(Debug)]
struct Stands {
    meaning: Option<Meaning>,
    /// What a click on it selects
    items: Vec<ItemRef>,
    /// What else is in it: the parts of a block, and all that is on a folded sheet
    holds: Vec<ItemRef>,
}

/// A line of little weight. It is no edge of the diagram, so it takes no room there and shows without moving anything.
#[derive(Debug)]
pub struct Minor {
    pub meaning: Meaning,
    pub from: NodeId,
    pub to: NodeId,
    pub arrow: Arrow,
    pub name: String,
    pub tooltip: String,
    pub color: Color32,
    pub width: f32,
    /// What a click on it selects
    pub items: Vec<ItemRef>,
}

/// A diagram with what its items stand for
#[derive(Debug)]
pub struct BlockPicture {
    pub diagram: Diagram,
    stands: HashMap<Item, Stands>,
    minor: Vec<Minor>,
}

impl BlockPicture {
    /// The picture of `diagrams`, side by side
    pub fn new(diagrams: &[BlockDiagram], shown: &Shown, tokens: &Tokens) -> BlockPicture {
        BlockPicture::with_boards(diagrams, shown, tokens, &|_| None)
    }

    /// The same, where the frame of a board and its title have the colour that `board_color` gives it
    pub fn with_boards(
        diagrams: &[BlockDiagram],
        shown: &Shown,
        tokens: &Tokens,
        board_color: &dyn Fn(&ItemRef) -> Option<Color32>,
    ) -> BlockPicture {
        let mut picture = BlockPicture {
            diagram: Diagram::new(),
            stands: HashMap::new(),
            minor: Vec::new(),
        };
        draw::draw(&mut picture, diagrams, shown, (tokens, board_color));
        picture
    }

    /// What a click on an item selects
    pub fn items(&self, item: &Item) -> &[ItemRef] {
        self.stands.get(item).map_or(&[], |s| &s.items)
    }

    /// The block, sheet or harness an item stands for; `None` for the frame of a board
    pub fn meaning(&self, item: &Item) -> Option<&Meaning> {
        self.stands.get(item)?.meaning.as_ref()
    }

    /// The lines of little weight, which are not in the diagram
    pub fn minor(&self) -> &[Minor] {
        &self.minor
    }

    /// The node that stands for one of `wanted`, else the frame, the node that holds one, or the line
    pub fn find(&self, wanted: impl Fn(&[ItemRef]) -> bool) -> Option<Item> {
        let of = |item: &Item| wanted(self.items(item));
        let holds = |item: &Item| self.stands.get(item).is_some_and(|s| wanted(&s.holds));
        let node = self.nodes().find(of);
        node.or_else(|| self.frames().find(of))
            .or_else(|| self.nodes().find(holds))
            .or_else(|| self.edges().find(of))
    }

    fn nodes(&self) -> impl Iterator<Item = Item> {
        let nodes = self.diagram.nodes().iter();
        nodes.map(|n| Item::Node(n.id.clone()))
    }

    fn frames(&self) -> impl Iterator<Item = Item> {
        let frames = self.diagram.frames().iter();
        frames.map(|f| Item::Frame(f.id.clone()))
    }

    fn edges(&self) -> impl Iterator<Item = Item> {
        let edges = self.diagram.edges().iter();
        edges.map(|e| Item::Edge(e.id.clone()))
    }
}
