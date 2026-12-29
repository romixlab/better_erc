//! The block diagram (VIEW-9): a design as black boxes with the harnesses between them (VIEW-61).
//!
//! [`Selection::blocks`] answers for each project with a [`BlockDiagram`]: the blocks as a forest, where a block that
//! is open holds others, and the harnesses between the blocks that are closed. What no block takes is a [`Leftover`]
//! with the reason.
//!
//! | File | What it says |
//! |---|---|
//! | `reduce` | which part is in which block |
//! | `serve` | which IC or connector a passive, diode or transistor serves |
//! | `own` | the blocks the project file names (VIEW-62) |
//! | `harness` | the nets between two blocks as one line, and the supplies as tags |
//! | `words` | title, kind and text of a block |

mod harness;
mod own;
mod reduce;
mod serve;
mod words;

pub use erc_checks::project_file::blocks::BlockKind;

use super::{Named, On, Selected, Selection};
use crate::lookup::NetPower;
use crate::workspace::{ItemRef, ProjectName};
use erc_analysis::buses::InterfaceKind;
use erc_model::{BoardId, PartId, Subject};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// What a block stands for when the diagram opens
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// A sheet as drawn
    #[default]
    Sheets,
    /// An IC or connector with the parts that serve it, on whatever sheets they are
    Functions,
    /// A part
    Parts,
}

impl Level {
    /// Every level, from the coarsest
    pub const ALL: [Level; 3] = [Level::Sheets, Level::Functions, Level::Parts];
}

/// Names a block of a diagram, the same in every run while the design has it.
///
/// Its text is for a saved layout and for `berc blocks --open`; nothing reads an item out of it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BlockId(String);

impl BlockId {
    /// The id with this text, as a diagram gave it
    pub fn new(text: impl Into<String>) -> BlockId {
        BlockId(text.into())
    }

    /// The text to give back to [`BlockId::new`]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a diagram shows
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlockOptions {
    /// What the blocks are at first
    pub level: Level,
    /// The blocks opened into what they hold; one that the diagram does not have is passed over
    pub open: BTreeSet<BlockId>,
}

/// The blocks of the selected boards of a project
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockDiagram {
    pub project: ProjectName,
    pub level: Level,
    /// The boards with a block, a frame each when there are several
    pub boards: Vec<Named>,
    /// A block stands before those in it
    pub blocks: Vec<Block>,
    /// The harnesses between closed blocks
    pub harnesses: Vec<Harness>,
    /// The parts that no block takes
    pub leftovers: Vec<Leftover>,
    /// What the project file says of blocks that the design does not bear out
    pub notes: Vec<String>,
}

impl BlockDiagram {
    /// The block with this id
    pub fn block(&self, id: &BlockId) -> Option<&Block> {
        self.blocks.iter().find(|b| b.id == *id)
    }

    /// The harness with this id
    pub fn harness(&self, id: &HarnessId) -> Option<&Harness> {
        self.harnesses.iter().find(|h| h.id == *id)
    }
}

/// One box of the diagram
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: BlockId,
    /// The open block it is in
    pub parent: Option<BlockId>,
    /// The board it is on
    pub board: ItemRef,
    pub kind: BlockKind,
    /// What a person calls it: a sheet's name, or the reference and value of a part
    pub title: String,
    /// What it does, in a line; `None` when nothing tells
    pub text: Option<String>,
    /// Its name in the project file, for a block of a person (VIEW-62)
    pub own_name: Option<String>,
    /// Whether it shows what it holds
    pub is_open: bool,
    /// Whether it holds more than itself
    pub can_open: bool,
    /// The sheet it stands for, or that its main part is on
    pub sheet: Option<Named>,
    /// The IC, connector or other part it is about; `None` for a sheet
    pub main: Option<Named>,
    /// The main parts of the same blocks that this one stands for, itself first; its count is on the block
    pub alike: Vec<Named>,
    /// Every part in it, also in those it holds
    pub parts: Vec<Named>,
    /// The rails it makes and takes; none on an open block
    pub supplies: Vec<SupplyTag>,
}

/// A rail at a block
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupplyTag {
    pub net: Named,
    pub volts: Option<f64>,
    /// Whether the block brings the rail up, else it takes it
    pub is_source: bool,
}

/// A part that no block takes
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leftover {
    pub part: Named,
    pub reason: LeftoverReason,
}

/// Why a part is in no block
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeftoverReason {
    /// A fiducial or a mounting hole
    Mechanical,
    /// The schematic keeps it off the board
    NotOnBoard,
    /// The checked variant leaves it out
    NotFitted,
    TestPoint,
    /// It is on supplies and grounds only, and nothing says whom it serves
    OnlySupplies,
    /// These ICs on its sheet take its rail, and none of them is nearer
    EquallyNear(Vec<String>),
    /// None of its pins is on a net with another part
    Unconnected,
    /// No IC or connector is found that it serves
    ServesNothing,
    /// It is in this block, which the project file hides
    Hidden(String),
}

impl fmt::Display for LeftoverReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LeftoverReason::Mechanical => f.write_str("mechanical"),
            LeftoverReason::NotOnBoard => f.write_str("not on the board"),
            LeftoverReason::NotFitted => f.write_str("not fitted"),
            LeftoverReason::TestPoint => f.write_str("test point"),
            LeftoverReason::OnlySupplies => f.write_str("on supplies only"),
            LeftoverReason::EquallyNear(ics) => {
                write!(f, "between {}: none is nearer", ics.join(", "))
            }
            LeftoverReason::Unconnected => f.write_str("not connected"),
            LeftoverReason::ServesNothing => f.write_str("no IC or connector it serves"),
            LeftoverReason::Hidden(block) => {
                write!(f, "in {block}, which the project file hides")
            }
        }
    }
}

/// Names a harness of a diagram, the same in every run while the design has it
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HarnessId(String);

impl HarnessId {
    /// The text it is written as
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The nets that travel together between two blocks
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Harness {
    pub id: HarnessId,
    pub a: BlockId,
    pub b: BlockId,
    pub kind: HarnessKind,
    /// What to write on it: `SPI1`, `XS[0..3]`, `4 signals`
    pub name: String,
    pub flow: HarnessFlow,
    pub lines: Vec<HarnessLine>,
    /// A single plain signal that no analysis names: the page can leave it out until its block is selected
    pub is_minor: bool,
}

impl Harness {
    /// How many signals it carries, a differential pair as one; for supplies, how many of them
    pub fn count(&self) -> usize {
        let signals = self.lines.iter().filter(|l| !l.carries.is_power());
        let (halves, single): (Vec<_>, Vec<_>) = signals.partition(|l| l.pair.is_some());
        let pairs: BTreeSet<_> = halves.iter().map(|l| &l.pair).collect();
        match single.len() + pairs.len() {
            0 => self.lines.len(),
            signals => signals,
        }
    }

    /// Every net it carries with its members on all boards: what a click on it selects
    pub fn items(&self) -> Vec<ItemRef> {
        let items: BTreeSet<&ItemRef> = self.lines.iter().flat_map(|l| &l.members).collect();
        items.into_iter().cloned().collect()
    }
}

/// What a harness is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessKind {
    I2c,
    /// An interface the analyses know
    Interface(InterfaceKind),
    /// Differential pairs that are on no known interface
    Pair,
    /// Nets of one name with a run of numbers
    Bus,
    /// The other signals between two blocks
    Signals,
    Supply,
    /// A connector pair of two linked boards
    Link,
    /// Contacts of two linked boards that are a part each, as the needles of a fixture
    Contacts,
}

impl HarnessKind {
    /// The name people know it by
    pub fn name(self) -> &'static str {
        match self {
            HarnessKind::I2c => "I2C",
            HarnessKind::Interface(kind) => kind.name(),
            HarnessKind::Pair => "Differential pair",
            HarnessKind::Bus => "Bus",
            HarnessKind::Signals => "Signals",
            HarnessKind::Supply => "Supply",
            HarnessKind::Link => "Board link",
            HarnessKind::Contacts => "Contacts",
        }
    }
}

/// Which way the signals run, as the pins say it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarnessFlow {
    /// The pins do not say it
    #[default]
    Unknown,
    AToB,
    BToA,
    Both,
}

/// A net of a harness with its ends
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HarnessLine {
    /// On the board of block `a`
    pub net: Named,
    /// On the board of block `b`, when that is another one
    pub far: Option<Named>,
    /// The net on every board it runs on
    pub members: Vec<ItemRef>,
    /// What it does on its interface (`SCK`)
    pub signal: Option<String>,
    /// The differential pair it is a half of; the two halves have the same text
    pub pair: Option<String>,
    pub carries: NetPower,
    pub flow: HarnessFlow,
    /// Its pins in block `a`
    pub a: Vec<Named>,
    /// Its pins in block `b`
    pub b: Vec<Named>,
    /// The levels its pins in block `a` signal at, V, the lowest first; empty when not known
    pub a_volts: Vec<f64>,
    /// The levels its pins in block `b` signal at, V, the lowest first; empty when not known
    pub b_volts: Vec<f64>,
}

impl HarnessLine {
    /// The pins that touch, for a net over [contacts](HarnessKind::Contacts): `TP3.1 to J2.4`
    pub fn touching(&self) -> String {
        let names = |pins: &[Named]| {
            let names: Vec<&str> = pins.iter().map(|p| p.name.as_str()).collect();
            names.join(", ")
        };
        format!("{} to {}", names(&self.a), names(&self.b))
    }
}

/// A part by its board
type At = (BoardId, PartId);

/// The selected boards that are in a circuit of the state, each with its circuit
struct Boards<'s> {
    selected: &'s Selected,
    on: BTreeMap<BoardId, On<'s>>,
}

impl<'s> Boards<'s> {
    fn of(selected: &'s Selected) -> Boards<'s> {
        let boards = selected.boards.iter();
        Boards {
            selected,
            on: boards
                .filter_map(|b| Some((*b, selected.circuit(*b)?)))
                .collect(),
        }
    }

    fn board(&self, id: BoardId) -> &'s erc_model::Board {
        self.selected.snapshot.design.board(id)
    }

    /// Every part but the virtual ones (power symbols), board by board
    fn parts(&self) -> impl Iterator<Item = At> {
        self.on.keys().flat_map(|board| {
            let parts = self.board(*board).parts.iter().enumerate();
            parts
                .filter(|(_, p)| !p.designator.starts_with('#'))
                .map(|(i, _)| (*board, PartId::from_index(i)))
        })
    }

    fn class(&self, (board, part): At) -> erc_model::PartClass {
        let on = &self.on[&board];
        let circuit = on.circuit;
        let part = circuit.part(board, part);
        part.map_or(erc_model::PartClass::Unknown, |p| {
            circuit.analyses.classes.get(p)
        })
    }

    fn named(&self, (board, part): At) -> Named {
        let designator = &self.board(board).part(part).designator;
        self.selected
            .item_named(Subject::Part(board, part), designator)
    }
}

impl Selection {
    /// The block diagram of each project. A board that the state takes off is not in it.
    pub fn blocks(&self, options: &BlockOptions) -> Vec<BlockDiagram> {
        self.projects
            .iter()
            .map(|selected| selected.block_diagram(options))
            .collect()
    }
}

impl Selected {
    fn block_diagram(&self, options: &BlockOptions) -> BlockDiagram {
        let boards = Boards::of(self);
        let own = own::Own::of(&boards);
        let reduced = reduce::reduce(&boards, &own, options);
        let mut supplies = harness::supplies(&boards, &reduced);
        let blocks = reduced.drafts.iter().enumerate().map(|(i, draft)| {
            let supplies = supplies.remove(&i).unwrap_or_default();
            words::block(&boards, &own, &reduced, draft, supplies)
        });
        let used: BTreeSet<BoardId> = reduced.drafts.iter().map(|d| d.board).collect();
        let named = |board: &BoardId| {
            self.item_named(
                Subject::Board(*board),
                &self.snapshot.design.board(*board).name,
            )
        };
        let leftovers = reduced.leftovers.iter().map(|(at, reason)| Leftover {
            part: boards.named(*at),
            reason: reason.clone(),
        });
        BlockDiagram {
            project: self.snapshot.project.clone(),
            level: options.level,
            boards: used.iter().map(named).collect(),
            blocks: blocks.collect(),
            harnesses: harness::harnesses(&boards, &reduced),
            leftovers: leftovers.collect(),
            notes: own.notes,
        }
    }
}
