//! What the page and the selector ask: the switches of each project, its named states, the rails in the state now, and
//! what a named state can say.

use super::words::{self, RailNames};
use crate::session::Query;
use better_erc::model::system::primary_name;
use better_erc::model::{NetId, natural_cmp};
use better_erc::workspace::query::{Named, Supply};
use better_erc::workspace::states::{
    NamedState, ProjectState, StateTable, SwitchKey, SwitchKind, SwitchRow,
};
use better_erc::workspace::{ProjectName, Selection, Snapshot};
use std::collections::{BTreeMap, BTreeSet};

/// Asks for the [`ProjectStates`] of each project
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct StatesQuery;

/// The switches of a project and what the state now makes of its rails
#[derive(Debug)]
pub(super) struct ProjectStates {
    pub(super) project: ProjectName,
    pub(super) state: ProjectState,
    pub(super) switches: Vec<Row>,
    pub(super) named: Vec<NamedState>,
    pub(super) rails: Vec<RailNow>,
    /// The rails, by the names the project file knows them by
    pub(super) stated: Vec<String>,
    /// The rails that a linked board names and no switch of the project stands for, with that board: the project file
    /// cannot state them
    pub(super) foreign: BTreeMap<String, String>,
    /// Every net the project file can state
    pub(super) nets: BTreeSet<String>,
    pub(super) names: RailNames,
}

/// A switch with the short names of what it takes down
#[derive(Clone, Debug)]
pub(super) struct Row {
    pub(super) key: SwitchKey,
    pub(super) label: String,
    /// The board, the source, or what drives the supply
    pub(super) item: Named,
    pub(super) is_changed: bool,
    /// The changed switches that leave this one without an effect
    pub(super) taken_by: Vec<SwitchKey>,
    pub(super) rails: Vec<Named>,
    pub(super) unsure: Vec<Named>,
    pub(super) parts: Vec<Named>,
    /// The boards that go with a detached one, without itself
    pub(super) boards: Vec<Named>,
}

/// A rail in the state now
#[derive(Clone, Debug)]
pub(super) struct RailNow {
    pub(super) net: Named,
    pub(super) volts: Option<f64>,
    pub(super) supply: Supply,
    /// Why it is off, or why that is not known; `None` when it is on
    pub(super) why: Option<String>,
}

impl Query for StatesQuery {
    type Answer = Vec<ProjectStates>;

    fn run(&self, on: &Selection) -> Self::Answer {
        let switches: BTreeMap<ProjectName, Vec<SwitchRow>> = on.switches().into_iter().collect();
        let graphs = on.power();
        let of_project = on.projects.iter().map(|selected| {
            let project = &selected.snapshot.project;
            let rows = switches.get(project).map_or(&[][..], Vec::as_slice);
            let rails = graphs.iter().filter(|g| g.project == *project);
            let rails = rails.flat_map(|g| &g.rails);
            let rails: Vec<(&Named, Option<f64>, &Supply)> =
                rails.map(|r| (&r.net, r.volts, &r.supply)).collect();
            let state = selected.state.clone();
            ProjectStates::new(&selected.snapshot, state, rows, &rails)
        });
        of_project.collect()
    }
}

impl ProjectStates {
    fn new(
        snapshot: &Snapshot,
        state: ProjectState,
        rows: &[SwitchRow],
        rails: &[(&Named, Option<f64>, &Supply)],
    ) -> Self {
        let switched = rows.iter().flat_map(|r| r.switch.rails.iter());
        let every = switched.chain(rails.iter().map(|(net, ..)| *net));
        let names = RailNames::of(every.map(|n| n.name.as_str()));
        let nets = own_nets(snapshot);
        let supplies = rows.iter().map(|r| &r.switch.key);
        let supplies = supplies.filter(|k| k.kind == SwitchKind::Supply);
        let supplies: BTreeSet<&str> = supplies.map(|k| k.name.as_str()).collect();
        let mut stated: BTreeSet<String> = supplies.iter().map(|&s| s.to_owned()).collect();
        let mut foreign = BTreeMap::new();
        for (net, ..) in rails {
            let name = primary_name(&net.name).to_owned();
            if !nets.contains(&name) && !supplies.contains(name.as_str()) {
                foreign.insert(name.clone(), net.item.board.name.clone());
            }
            stated.insert(name);
        }
        let mut stated: Vec<String> = stated.into_iter().collect();
        stated.sort_by(|a, b| natural_cmp(a, b));
        let now = rails.iter().map(|(net, volts, supply)| RailNow {
            net: Named {
                item: net.item.clone(),
                name: names.short(&net.name),
            },
            volts: *volts,
            supply: (*supply).clone(),
            why: why(net, supply, rows),
        });
        let mut now: Vec<RailNow> = now.collect();
        now.sort_by(|a, b| natural_cmp(&a.net.name, &b.net.name));
        Self {
            project: snapshot.project.clone(),
            state,
            switches: rows.iter().map(|r| Row::of(r, &names)).collect(),
            named: snapshot.named_states().to_vec(),
            rails: now,
            stated,
            foreign,
            nets,
            names,
        }
    }

    /// The switches of a kind that `text` finds by a name of theirs or of a rail they take down
    pub(super) fn of_kind<'a>(
        &'a self,
        kind: SwitchKind,
        text: &'a str,
    ) -> impl Iterator<Item = &'a Row> {
        let rows = self.switches.iter().filter(move |r| r.key.kind == kind);
        rows.filter(move |r| r.is_found(text))
    }
}

impl Row {
    fn of(row: &SwitchRow, names: &RailNames) -> Self {
        let switch = &row.switch;
        let others = switch.boards.iter().filter(|b| b.item != switch.item.item);
        Self {
            key: switch.key.clone(),
            label: names.label(switch),
            item: switch.item.clone(),
            is_changed: row.is_changed,
            taken_by: row.taken_by.clone(),
            rails: names.all(&switch.rails),
            unsure: names.all(&switch.unsure),
            parts: switch.parts.clone(),
            boards: others.cloned().collect(),
        }
    }

    fn is_found(&self, text: &str) -> bool {
        has(&self.label, text)
            || has(&self.key.name, text)
            || self.rails.iter().any(|r| has(&r.name, text))
    }
}

/// Whether `name` has the text a person filters by
pub(super) fn has(name: &str, text: &str) -> bool {
    let text = text.trim().to_lowercase();
    text.is_empty() || name.to_lowercase().contains(&text)
}

/// Every net of the project's own boards, by its name there
fn own_nets(snapshot: &Snapshot) -> BTreeSet<String> {
    let mut nets = BTreeSet::new();
    for circuit in snapshot.circuits.iter() {
        for (i, net) in circuit.on().nets.iter().enumerate() {
            let first = circuit.members(NetId::from_index(i)).first();
            if first.is_some_and(|(board, _)| snapshot.is_own(*board)) {
                nets.insert(primary_name(&net.name).to_owned());
            }
        }
    }
    nets
}

/// Why a rail is not on: a switch of its own, one further up, or what the supply says
fn why(net: &Named, supply: &Supply, rows: &[SwitchRow]) -> Option<String> {
    match supply {
        Supply::On => None,
        Supply::Unknown { reason, .. } => Some(reason.clone()),
        Supply::Off { reason, by, .. } if by.is_empty() => Some(reason.clone()),
        Supply::Off { by, .. } => {
            let mut its = rows.iter().filter(|r| by.contains(&r.switch.key));
            let is_itself = its.any(|r| r.switch.own.iter().any(|own| own.item == net.item));
            let by = words::all_changed(by);
            Some(if is_itself {
                format!("Switched off itself: {by}")
            } else {
                format!("Because of {by}")
            })
        }
    }
}

/// Asks for the rails in Off, in All on and in every named state. It works out each of these states, so only the page
/// asks it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct TablesQuery;

impl Query for TablesQuery {
    type Answer = Vec<StateTable>;

    fn run(&self, on: &Selection) -> Self::Answer {
        let mut tables = on.state_tables();
        for table in &mut tables {
            let names = RailNames::of(table.rails.iter().map(|r| r.net.name.as_str()));
            for row in &mut table.rails {
                row.net.name = names.short(&row.net.name);
            }
        }
        tables
    }
}
