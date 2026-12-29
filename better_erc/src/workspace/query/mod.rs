//! What the views ask of a workspace: a [`Selection`] of boards and its queries, each with plain data for an answer.
//!
//! | View | Query |
//! |---|---|
//! | Findings | [`Selection::findings`] |
//! | Nets | [`Selection::nets`], one with its pins: [`Selection::net`] |
//! | Parts | [`Selection::parts`], one with its fields and pins: [`Selection::part`] |
//! | Links | [`Selection::links`] |
//! | Power | [`Selection::power`] |
//! | States | [`Selection::switches`], [`Selection::state_tables`], another state: [`Selection::in_state`] |
//! | I2C | [`Selection::i2c`] |
//! | Calculations | [`Selection::calculate`] |
//! | Blocks | [`Selection::blocks`] |
//! | Sheets | [`Selection::sheets`], one as drawn: [`Selection::sheet`], with the way power takes on it: [`Selection::sheet_power`] |
//! | One item in full | [`Selection::part_facts`], [`Selection::pin_facts`], [`Selection::circuit_facts`], [`Selection::net_facts`], [`Selection::sheet_facts`], [`Selection::drawn_facts`] |
//!
//! Linked boards are asked as one circuit: a net that runs over a connector is one row with its members, and a level
//! is that of the state of the product chosen for the project (NET-29): a detached board's items are in no circuit then. Every item comes as a [`Named`] or an [`ItemRef`] of its own board.
//!
//! What berc cannot tell is `None` or [`Supply::Unknown`], never a zero, an empty text or off.

mod blocks;
mod calc;
mod drawn;
mod facts;
mod findings;
mod i2c;
mod links;
mod nets;
mod outline;
mod parts;
mod power;
mod sheet_items;
mod sheet_power;
mod sheets;
mod states;
mod supply;

pub use blocks::{
    Block, BlockDiagram, BlockId, BlockKind, BlockOptions, Harness, HarnessFlow, HarnessId,
    HarnessKind, HarnessLine, Leftover, LeftoverReason, Level, SupplyTag,
};
pub use calc::CalcItem;
pub use drawn::DrawnDetail;
pub use facts::{
    BusFacts, BusMember, CircuitFacts, CircuitPicture, DrawnFacts, DriverFact, LabelFacts,
    LabelPlace, LineFacts, LineLevel, LogicLevels, NetFacts, NoCircuit, OnBoard, OutputLevel,
    PageFacts, PartFacts, PinFacts, PinSupply, PullFact, PullSide, Rating, RoleFact, SeriesFact,
    SheetFacts, SheetPinFacts, WayFact, WayState,
};
pub use findings::{
    BlockMember, FindingBlock, FindingFilter, FindingGroup, FindingRow, GroupBy, Waived, arrange,
};
pub use i2c::{I2cBusRow, I2cDeviceRow, I2cNode, I2cNodeKind, I2cPullUp};
pub use links::{LinkEnd, LinkOrientation, LinkPin, LinkRow, LinkTable};
pub use nets::{NetDetail, NetPin, NetRow};
pub use parts::{FindingCounts, PartDetail, PartPin, PartRow};
pub use power::{ConverterRow, FeedControl, FeedRow, PowerGraph, PowerSourceRow, RailRow};
pub use sheet_items::{DrawnItem, Pick, Room, SheetItem};
pub use sheet_power::{PoweredWires, Run, SheetPower};
pub(in crate::workspace) use sheets::Drawings;
pub use sheets::{SheetDrawing, SheetRow, SheetTree};
pub use states::NetInState;
pub use supply::{Supply, SwitchOff};

use super::product::{Levels, View};
use super::states::ProjectState;
use super::{Circuit, ItemRef, ProjectName, Snapshot};
use erc_checks::CheckError;
use erc_model::{BoardId, NetId, PartClass, PartId, PinId, Subject};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Which boards a view is about
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Every project with the boards linked to it
    #[default]
    Workspace,
    /// A project's own boards
    Project(ProjectName),
    /// A project's boards and those linked to them
    System(ProjectName),
    /// The board an item is on
    Board(ItemRef),
}

impl Scope {
    /// The one project it is about
    pub fn project(&self) -> Option<&ProjectName> {
        match self {
            Scope::Workspace => None,
            Scope::Project(p) | Scope::System(p) => Some(p),
            Scope::Board(item) => Some(&item.project),
        }
    }
}

/// The boards of a [`Scope`] as they were when it was asked for: its queries all answer from the same snapshots
#[derive(Clone, Debug, Default)]
pub struct Selection {
    pub scope: Scope,
    pub projects: Vec<Selected>,
}

/// The boards selected of one project
#[derive(Clone, Debug)]
pub struct Selected {
    pub snapshot: Arc<Snapshot>,
    pub boards: Vec<BoardId>,
    /// The state of the product it is looked at in
    pub state: ProjectState,
    view: Arc<View>,
}

/// Tells whether a view's rows are still right without a query; from [`Selection::key`]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SelectionKey {
    scope: Scope,
    /// The generation of each snapshot, one of its kind in a workspace, with the state chosen
    projects: Vec<(u64, ProjectState)>,
}

/// An item with the name to show for it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    pub item: ItemRef,
    /// `U1`, `U1.3`, a linked board's with the board (`sensor/U1`), or a net's name with all its members
    /// (`+3V3 = sensor/+3V3`)
    pub name: String,
}

impl Selection {
    pub(super) fn new(scope: &Scope, loaded: Vec<(Arc<Snapshot>, ProjectState)>) -> Selection {
        let projects = loaded.into_iter().filter_map(|(snapshot, state)| {
            let count = match scope {
                Scope::Project(_) => snapshot.own_boards,
                _ => snapshot.design.boards.len(),
            };
            let boards = match scope {
                Scope::Board(item) => vec![snapshot.board_of(item)?],
                _ => (0..count).map(BoardId::from_index).collect(),
            };
            Some(Selected {
                view: snapshot.product.view(&state),
                snapshot,
                boards,
                state,
            })
        });
        Selection {
            scope: scope.clone(),
            projects: projects.collect(),
        }
    }

    /// Everything of one design in a state, without a workspace around it
    pub(crate) fn of_product(snapshot: Snapshot, state: ProjectState) -> Selection {
        Selection::new(&Scope::Workspace, vec![(Arc::new(snapshot), state)])
    }

    /// What the answers rest on: while it is equal, every query gives the same rows
    pub fn key(&self) -> SelectionKey {
        let projects = self.projects.iter();
        SelectionKey {
            scope: self.scope.clone(),
            projects: projects
                .map(|s| (s.snapshot.generation, s.state.clone()))
                .collect(),
        }
    }

    /// The selected projects whose checks could not run, and why: their findings are not known
    pub fn not_checked(&self) -> Vec<(ProjectName, Arc<CheckError>)> {
        let failed = self.projects.iter().filter_map(|s| {
            let error = s.snapshot.run.as_ref().err()?;
            Some((s.snapshot.project.clone(), error.clone()))
        });
        failed.collect()
    }

    /// The selected project of an item, with the item's ids there
    fn find(&self, item: &ItemRef) -> Option<(&Selected, Subject)> {
        self.projects
            .iter()
            .find_map(|s| Some((s, s.snapshot.resolve(item)?)))
            .filter(|(s, subject)| s.boards.contains(&subject.board()))
    }
}

impl Selected {
    /// The circuits of the state with a selected board, each with what a row needs of it
    fn circuits(&self) -> impl Iterator<Item = On<'_>> {
        let on = |circuit: &Circuit| self.boards.iter().any(|b| circuit.has(*b));
        let circuits = self.view.circuits().filter(move |(c, _)| on(c));
        circuits.map(|(circuit, levels)| On {
            selected: self,
            circuit,
            levels,
        })
    }

    /// The circuit of the state a board is in; `None` for a board that is taken off
    fn circuit(&self, board: BoardId) -> Option<On<'_>> {
        let (circuit, levels) = self.view.circuits().find(|(c, _)| c.has(board))?;
        Some(On {
            selected: self,
            circuit,
            levels,
        })
    }

    /// The same boards in another state
    fn in_state(&self, state: ProjectState) -> Self {
        Self {
            snapshot: self.snapshot.clone(),
            boards: self.boards.clone(),
            view: self.snapshot.product.view(&state),
            state,
        }
    }
}

/// A circuit of a selected project, in the state of the product it is looked at in
#[derive(Clone, Copy)]
struct On<'s> {
    selected: &'s Selected,
    circuit: &'s Circuit,
    levels: &'s Levels,
}

impl On<'_> {
    /// The item behind an item of the circuit
    fn item(&self, subject: Subject) -> ItemRef {
        self.selected.snapshot.item_of(self.circuit, subject)
    }

    /// Whether the item behind an item of the circuit is on a selected board
    fn selects(&self, subject: Subject) -> bool {
        let board = self.circuit.origin(subject).board();
        self.selected.boards.contains(&board)
    }

    /// Whether a net is, in whole or in part, on a selected board
    fn selects_net(&self, net: NetId) -> bool {
        let mut members = self.circuit.members(net).iter();
        members.any(|(b, _)| self.selected.boards.contains(b))
    }

    fn part(&self, part: PartId) -> Named {
        self.selected.snapshot.named_part(self.circuit, part)
    }

    /// The designator in the circuit: that of a linked board's part has the board in front
    fn designator(&self, part: PartId) -> &str {
        &self.circuit.on().part(part).designator
    }

    fn pin(&self, pin: PinId) -> Named {
        self.selected.snapshot.named_pin(self.circuit, pin)
    }

    fn net(&self, net: NetId) -> Named {
        self.selected.snapshot.named_net(self.circuit, net)
    }

    /// The class of a part in words; `None` when nothing tells it
    fn class(&self, part: PartId) -> Option<String> {
        let class = self.circuit.analyses.classes.get(part);
        (class != PartClass::Unknown).then(|| class.describe())
    }
}

/// A text of the schematic; `None` for an empty one and for KiCad's `~`
fn stated(text: &str) -> Option<String> {
    (!matches!(text.trim(), "" | "~")).then(|| text.to_owned())
}
