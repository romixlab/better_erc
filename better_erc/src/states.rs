//! The states of a product and the switches they are made of (NET-29), the library side of `berc states`: what a
//! design has, and named states written to its project file.
//!
//! The checks run in the listed states: Off, All on, and those the project file names.

mod text;

use crate::workspace::states::{
    ALL_ON, NamedState, OFF, StateError, Switch, SwitchKey, SwitchSet, describe,
};
use crate::workspace::{OpenSpec, ProjectName, Snapshot, query::Named};
use erc_checks::project_file::StateDef;
use erc_checks::project_file::edit::{Edit, EditError};
use erc_checks::project_file::nets::NetVoltage;
use erc_checks::{CheckError, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// The version of the JSON shape; a reader tolerates fields it does not know
pub const SCHEMA_VERSION: u32 = 1;

/// The check that names the switches no listed state changes
const MISSING: &str = "SEQ-10";

/// An opened design with its switches and states
#[derive(Debug)]
pub struct States(Snapshot);

/// What `berc states` shows
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatesReport {
    pub schema: u32,
    /// The design's main file
    pub design: String,
    /// The states the checks run in: Off, All on, then the project's own by name
    pub states: Vec<StateEntry>,
    /// The linked boards, the sources, the supplies
    pub switches: Vec<SwitchEntry>,
    /// The switches that no listed state changes, in words, one line a board
    pub missing: Vec<String>,
}

/// A listed state
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StateEntry {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The switches that are changed in it
    pub changed: SwitchSet,
    /// The rails with another voltage than usual
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub voltages: BTreeMap<String, NetVoltage>,
    /// What its table names that the design does not have
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

/// A switch and what it takes down by itself, by name
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SwitchEntry {
    pub key: SwitchKey,
    /// The rails a supply switches together, else the name of the board or part
    pub label: String,
    /// The board, the part, or the pin that drives the supply
    pub item: String,
    /// Every rail that is off once it is changed
    pub rails: Vec<String>,
    /// The rails that may be off then: nothing tells
    pub unsure: Vec<String>,
    /// The parts without a supply then
    pub parts: Vec<String>,
    /// The boards that go with a detached board
    pub boards: Vec<String>,
}

/// What a named state is to become; what is not given stays as the project file has it
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StateChange {
    /// The switches that are changed in the state
    pub switches: Option<SwitchSet>,
    /// The rails with another voltage
    pub voltages: Option<BTreeMap<String, NetVoltage>>,
    pub description: Option<String>,
}

/// Why a state was not shown or written
#[derive(Debug)]
pub enum StatesError {
    /// The design did not open
    Check(CheckError),
    /// The design has not what the state names
    State(StateError),
    /// What the state names wrong, a message each
    Wrong { name: String, problems: Vec<String> },
    /// A new state without a switch or a voltage would be All on
    Empty(String),
    /// Every project has this state, and the project file cannot name it
    Own(String),
    /// The project file was not written
    Edit(EditError),
}

impl fmt::Display for StatesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Check(e) => write!(f, "{e}"),
            Self::State(e) => write!(f, "{e}"),
            Self::Wrong { name, problems } => write!(f, "state {name}: {}", problems.join("; ")),
            Self::Empty(name) => {
                write!(
                    f,
                    "state {name} would be {ALL_ON}: give a switch or a voltage"
                )
            }
            Self::Own(name) => write!(f, "every project has the state {name}, always the same"),
            Self::Edit(e) => write!(f, "the project file is unchanged: {e}"),
        }
    }
}

impl std::error::Error for StatesError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Check(e) => Some(e),
            Self::State(e) => Some(e),
            Self::Edit(e) => Some(e),
            Self::Wrong { .. } | Self::Empty(_) | Self::Own(_) => None,
        }
    }
}

/// The product of an opened design with the parts that `variant` fits, and only the check of its states run
pub(crate) fn snapshot(project: Project, variant: Option<&str>) -> Result<Snapshot, CheckError> {
    let name = ProjectName::new(&project.main).expect("a design has a main file");
    let mut spec = OpenSpec::new(project.dir.join(&project.main));
    spec.check.run.variant = variant.map(str::to_owned);
    spec.check.run.only = vec![MISSING.to_owned()];
    let snapshot = Snapshot::of(&name, project, &spec);
    match &snapshot.run {
        Ok(_) => Ok(snapshot),
        Err(_) => {
            let error = snapshot.run.expect_err("it is an error");
            Err(std::sync::Arc::into_inner(error).expect("nothing else holds it"))
        }
    }
}

impl States {
    /// Opens the design at `path`, with the parts that `variant` fits
    ///
    /// # Errors
    ///
    /// The design does not open, or has no such variant.
    pub fn open(path: &Path, variant: Option<&str>) -> Result<Self, StatesError> {
        let project = Project::open(path).map_err(StatesError::Check)?;
        Self::of(project, variant)
    }

    /// The states of an opened design, with the parts that `variant` fits
    ///
    /// # Errors
    ///
    /// The design has no such variant.
    pub fn of(project: Project, variant: Option<&str>) -> Result<Self, StatesError> {
        snapshot(project, variant)
            .map(Self)
            .map_err(StatesError::Check)
    }

    /// The states, the switches, and what no listed state changes
    pub fn report(&self) -> StatesReport {
        let Self(snapshot) = self;
        let off = snapshot.choose(OFF).map(|state| state.changed);
        let own = |name: &str, changed: SwitchSet| StateEntry {
            name: name.to_owned(),
            description: None,
            changed,
            voltages: BTreeMap::new(),
            problems: Vec::new(),
        };
        let mut states = vec![
            own(OFF, off.unwrap_or_default()),
            own(ALL_ON, SwitchSet::new()),
        ];
        states.extend(snapshot.named_states().iter().map(StateEntry::of));
        let run = snapshot.run.iter().flat_map(|run| &run.report.findings);
        StatesReport {
            schema: SCHEMA_VERSION,
            design: snapshot.main.clone(),
            states,
            switches: snapshot.switches().iter().map(SwitchEntry::of).collect(),
            missing: run.map(|f| f.message.clone()).collect(),
        }
    }

    /// Adds the state to the project file, or changes it; gives the file's path and the state as it is there
    ///
    /// # Errors
    ///
    /// The design has not what the state names, or the file cannot be written; it is as it was then.
    pub fn set(
        &self,
        name: &str,
        change: StateChange,
    ) -> Result<(PathBuf, StateEntry), StatesError> {
        refuse_own(name)?;
        let Self(snapshot) = self;
        let mut named = snapshot.named_states().iter();
        let known = named.find(|s| s.name == name).map(|s| s.def.clone());
        let mut def = known.unwrap_or_default();
        if let Some(switches) = &change.switches {
            let StateDef {
                description,
                voltages,
                ..
            } = def;
            def = StateDef {
                description,
                voltages,
                ..StateDef::of(switches)
            };
        }
        if let Some(voltages) = change.voltages {
            def.voltages = voltages;
        }
        def.description = change.description.or(def.description);
        let state = snapshot.product.named_as(name, &def);
        if !state.unknown.is_empty() {
            let problems = state.unknown;
            let name = name.to_owned();
            return Err(StatesError::Wrong { name, problems });
        }
        if state.changed.is_empty() && def.voltages.is_empty() {
            return Err(StatesError::Empty(name.to_owned()));
        }
        // By the keys of the switches: a supply may have been given by another of its rails
        def = StateDef {
            description: def.description,
            voltages: def.voltages,
            ..StateDef::of(&state.changed)
        };
        let entry = StateEntry {
            description: def.description.clone(),
            ..StateEntry::of(&state)
        };
        let edit = Edit::State {
            name: name.to_owned(),
            state: Some(def),
        };
        let path = snapshot.edit(&[edit]).map_err(StatesError::Edit)?;
        Ok((path, entry))
    }

    /// Removes the state from the project file and gives the file's path
    ///
    /// # Errors
    ///
    /// The project file has no such state, or cannot be written.
    pub fn remove(&self, name: &str) -> Result<PathBuf, StatesError> {
        refuse_own(name)?;
        let edit = Edit::State {
            name: name.to_owned(),
            state: None,
        };
        self.0.edit(&[edit]).map_err(StatesError::Edit)
    }
}

fn refuse_own(name: &str) -> Result<(), StatesError> {
    let own = [OFF, ALL_ON];
    match own.iter().find(|own| own.eq_ignore_ascii_case(name.trim())) {
        Some(own) => Err(StatesError::Own((*own).to_owned())),
        None => Ok(()),
    }
}

impl StateEntry {
    fn of(state: &NamedState) -> Self {
        Self {
            name: state.name.clone(),
            description: state.def.description.clone(),
            changed: state.changed.clone(),
            voltages: state.def.voltages.clone(),
            problems: state.problems(),
        }
    }

    /// What the state changes, in words: `J1 absent, +3V3_SD off, VBAT 3 V to 4.2 V`
    pub fn in_words(&self) -> String {
        let volts = self.voltages.iter().map(|(net, v)| match v.is_range() {
            true => format!("{net} {} V to {} V", v.min, v.max),
            false => format!("{net} {} V", v.min),
        });
        let changed = (!self.changed.is_empty()).then(|| describe(&self.changed));
        let words: Vec<String> = changed.into_iter().chain(volts).collect();
        match words.is_empty() {
            true => "nothing changed".to_owned(),
            false => words.join(", "),
        }
    }
}

impl SwitchEntry {
    fn of(switch: &Switch) -> Self {
        let names = |all: &[Named]| all.iter().map(|n| n.name.clone()).collect();
        Self {
            key: switch.key.clone(),
            label: switch.label.clone(),
            item: switch.item.name.clone(),
            rails: names(&switch.rails),
            unsure: names(&switch.unsure),
            parts: names(&switch.parts),
            boards: names(&switch.boards),
        }
    }
}
