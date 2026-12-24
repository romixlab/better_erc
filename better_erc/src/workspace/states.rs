//! The state of the product a project is looked at in (NET-29): which of its switches are changed.
//!
//! [`Snapshot::switches`](super::Snapshot::switches) lists the switches of a project and
//! [`Snapshot::named_states`](super::Snapshot::named_states) the states its project file names. The state now belongs
//! to the workspace, a [`ProjectState`]; [`Selection::switches`](super::Selection::switches) tells where each switch
//! stands in it, and [`Selection::in_state`](super::Selection::in_state) asks every query in another state without
//! choosing it.

use super::ProjectName;
use super::query::Named;
use erc_checks::project_file::StateDef;
pub use erc_checks::states::{
    ALL_ON, OFF, SwitchKey, SwitchKeyError, SwitchKind, SwitchSet, describe,
};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A switch of the product and what it takes down by itself, every other one in its usual position
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switch {
    /// Names it in a state and in what is saved
    pub key: SwitchKey,
    /// `bluepill@A`, `J1`, or the rails a supply switches (`+3V3_SD, +1V8_SD`)
    pub label: String,
    /// The board, the connector or battery, or the pin that drives the supply; the rail where only the project file
    /// tells of the supply
    pub item: Named,
    /// The rails it switches itself: those of the board or source; of a supply every rail that goes with it, those
    /// right behind the driver first
    pub own: Vec<Named>,
    /// Every rail that is off once it is changed and on otherwise, its own among them
    pub rails: Vec<Named>,
    /// The rails that may be off then: berc cannot tell
    pub unsure: Vec<Named>,
    /// The parts without a supply then; of a board, its own too
    pub parts: Vec<Named>,
    /// The boards that go with a detached board, itself first; empty for another kind
    pub boards: Vec<Named>,
}

/// A state of the product: a set of changed switches, or one the project file names
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectState {
    /// The switches not in their usual position
    pub changed: SwitchSet,
    /// Its name: [`OFF`], or one of the project file's, whose voltages hold
    pub name: Option<String>,
}

impl ProjectState {
    /// A state by its switches alone
    pub fn of(changed: SwitchSet) -> Self {
        Self {
            changed,
            name: None,
        }
    }

    /// Whether every switch is in its usual position: the state All on
    pub fn is_everything_on(&self) -> bool {
        self.changed.is_empty() && self.name.is_none()
    }
}

/// A state the project file names (`[states.NAME]`)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedState {
    pub name: String,
    /// The switches it changes, by the keys of [`Switch::key`]
    pub changed: SwitchSet,
    /// The table as the project file has it: its description, and the voltages that differ
    pub def: StateDef,
    /// What the table names that the design does not have, one message each; the rest of it holds
    pub unknown: Vec<String>,
    /// What the table says that a board does not do, such as a rail that another supply keeps on
    pub contradictions: Vec<String>,
}

impl NamedState {
    /// All that is wrong with the table, one message each
    pub fn problems(&self) -> Vec<String> {
        let all = self.unknown.iter().chain(&self.contradictions);
        all.cloned().collect()
    }
}

/// Where a switch stands in a state
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchRow {
    pub switch: Switch,
    /// Whether the state has it out of its usual position
    pub is_changed: bool,
    /// The changed switches that already take away what this one switches: it has no effect in the state. Empty while
    /// it has one.
    pub taken_by: Vec<SwitchKey>,
}

/// The supply of every rail in several states side by side, of one circuit
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StateTable {
    pub project: ProjectName,
    /// The board, or the project's board with those linked to it
    pub board: String,
    /// The states of the columns: Off, All on, then the project's named states
    pub states: Vec<ProjectState>,
    pub rails: Vec<StateTableRow>,
}

/// A rail of a [`StateTable`]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StateTableRow {
    pub net: Named,
    /// One per state; `None` where the rail's board is detached
    pub supplies: Vec<Option<super::query::Supply>>,
    /// The nominal voltage, one per state; `None` where none is known
    pub volts: Vec<Option<f64>>,
}

/// Why a state was not chosen
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateError {
    /// No project of that name has a snapshot
    NoProject(ProjectName),
    /// The project has no such switches
    NoSwitch {
        keys: Vec<SwitchKey>,
        known: Vec<SwitchKey>,
    },
    /// A text that names no switch
    NoKey(SwitchKeyError),
    /// The project has no state of that name
    NoState { name: String, known: Vec<String> },
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |keys: &[SwitchKey]| {
            let texts: Vec<String> = keys.iter().map(SwitchKey::to_string).collect();
            texts.join(", ")
        };
        match self {
            Self::NoProject(name) => write!(f, "no project {name} is loaded"),
            Self::NoSwitch { keys, known } if known.is_empty() => {
                write!(f, "no switch {}: the design has none", list(keys))
            }
            Self::NoSwitch { keys, known } => {
                write!(f, "no switch {}; the switches: {}", list(keys), list(known))
            }
            Self::NoKey(error) => write!(f, "{error}"),
            Self::NoState { name, known } => {
                write!(f, "no state {name}; the states: {}", known.join(", "))
            }
        }
    }
}

impl std::error::Error for StateError {}
