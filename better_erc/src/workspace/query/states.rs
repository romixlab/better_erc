//! Where the switches of the product stand, and the rails in several states side by side.

use super::{On, Selection, Supply};
use crate::workspace::ProjectName;
use crate::workspace::states::{
    OFF, ProjectState, StateError, StateTable, StateTableRow, Switch, SwitchKey, SwitchKind,
    SwitchRow, SwitchSet,
};
use erc_model::{BoardId, NetId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

/// A net of a table by one of the nets it joins, which is the same in every state
type NetPlace = (BoardId, NetId);

impl Selection {
    /// The switches of each selected project and where they stand in its state
    pub fn switches(&self) -> Vec<(ProjectName, Vec<SwitchRow>)> {
        let projects = self.projects.iter();
        let rows = projects.map(|selected| {
            let snapshot = &selected.snapshot;
            let switches = snapshot.switches().iter();
            let rows = switches.map(|switch| SwitchRow {
                switch: switch.clone(),
                is_changed: selected.state.changed.contains(&switch.key),
                taken_by: selected.taken_by(switch),
            });
            (snapshot.project.clone(), rows.collect())
        });
        rows.collect()
    }

    /// The selection with a project in another state than the chosen one, for a look at it
    ///
    /// # Errors
    ///
    /// The project is not selected, or has no such state or switch.
    pub fn in_state(
        &self,
        project: &ProjectName,
        state: &ProjectState,
    ) -> Result<Selection, StateError> {
        let mut out = self.clone();
        let mut projects = out.projects.iter_mut();
        let selected = projects.find(|s| s.snapshot.project == *project);
        let selected = selected.ok_or_else(|| StateError::NoProject(project.clone()))?;
        let state = match &state.name {
            Some(name) => selected.snapshot.choose(name)?,
            None => selected.snapshot.state_of(&state.changed)?,
        };
        *selected = selected.in_state(state);
        Ok(out)
    }

    /// The supply of every rail of each circuit in Off, in All on and in every state the project names
    pub fn state_tables(&self) -> Vec<StateTable> {
        let mut tables = Vec::new();
        for selected in &self.projects {
            let snapshot = &selected.snapshot;
            let states = selected.every_state();
            let each = states.iter().map(|state| selected.in_state(state.clone()));
            let each: Vec<_> = each.collect();
            let all_on = selected.in_state(ProjectState::default());
            for on in all_on.circuits() {
                let rails = on.circuit.analyses.power.rails.keys();
                let mut rows: Vec<StateTableRow> = Vec::new();
                for net in rails {
                    let places = on.circuit.members(*net);
                    let columns = each.iter().map(|s| column(s.circuits(), places));
                    let (supplies, volts) = columns.unzip();
                    rows.push(StateTableRow {
                        net: on.net(*net),
                        supplies,
                        volts,
                    });
                }
                rows.sort_by(|a, b| natural_cmp(&a.net.name, &b.net.name));
                tables.push(StateTable {
                    project: snapshot.project.clone(),
                    board: on.circuit.on().name.clone(),
                    states: states.clone(),
                    rails: rows,
                });
            }
        }
        tables
    }
}

/// The supply and the voltage of the net at one of `places` in a state; none where all of its boards are taken off
fn column<'a>(
    circuits: impl Iterator<Item = On<'a>>,
    places: &[NetPlace],
) -> (Option<Supply>, Option<f64>) {
    for on in circuits {
        let mut nets = places.iter().filter_map(|(b, n)| on.circuit.net(*b, *n));
        if let Some(net) = nets.next() {
            let supply = on.supply(net);
            // A rail without power has no voltage to show
            let is_off = matches!(supply, Some(Supply::Off { .. }));
            let volts = on.voltage(net).filter(|_| !is_off);
            return (supply, volts.map(|(span, _)| span.nominal));
        }
    }
    (None, None)
}

/// A net in one state of the product
#[derive(Clone, Debug, PartialEq)]
pub struct NetInState {
    pub state: ProjectState,
    /// `None` for a net that no power reaches, and where its boards are taken off
    pub supply: Option<Supply>,
    pub volts: Option<f64>,
}

impl super::Selected {
    /// Off, All on and every state the project names
    fn every_state(&self) -> Vec<ProjectState> {
        let named = self.snapshot.named_states().iter().map(|s| s.name.as_str());
        let mut states = vec![ProjectState::default()];
        for name in std::iter::once(OFF).chain(named) {
            states.extend(self.snapshot.choose(name));
        }
        // Off is worked out second and shown first
        if states.len() > 1 {
            states.swap(0, 1);
        }
        states
    }

    /// The net at one of `places` in each state
    pub(super) fn net_in_states(&self, places: &[NetPlace]) -> Vec<NetInState> {
        let states = self.every_state().into_iter();
        let each = states.map(|state| {
            let (supply, volts) = column(self.in_state(state.clone()).circuits(), places);
            NetInState {
                state,
                supply,
                volts,
            }
        });
        each.collect()
    }

    /// The changed switches that leave `switch` without effect in the state
    fn taken_by(&self, switch: &Switch) -> Vec<SwitchKey> {
        let key = &switch.key;
        let others: SwitchSet = self
            .state
            .changed
            .iter()
            .filter(|k| *k != key)
            .cloned()
            .collect();
        if others.is_empty() {
            return Vec::new();
        }
        let boards = others.iter().filter(|k| k.kind == SwitchKind::Board);
        let is_on = |board: &SwitchKey| {
            let gone = self
                .snapshot
                .product
                .gone(&SwitchSet::from([board.clone()]));
            match key.kind {
                SwitchKind::Board => gone.contains(&key.name),
                _ => gone.contains(&switch.item.item.board.name),
            }
        };
        let taken: Vec<SwitchKey> = boards.filter(|board| is_on(board)).cloned().collect();
        if !taken.is_empty() || key.kind == SwitchKind::Board {
            return taken;
        }
        let product = &self.snapshot.product;
        let linked = product.linked(product.gone(&others));
        let mut by: Option<BTreeSet<SwitchKey>> = None;
        // Several boards without links: without effect on each of those that have the switch
        for circuit in product.without(&linked.detached).iter() {
            let switches = circuit.switchboard(&linked);
            let Some(cause) = switches.cause(key) else {
                continue;
            };
            let causes = switches.causes(&others);
            let states = &circuit.analyses.power_states;
            let here = states.taken_by(&BTreeSet::from([cause]), &causes);
            if here.is_empty() {
                return Vec::new();
            }
            let here = here.into_iter().filter_map(|c| switches.key(c));
            by.get_or_insert_default().extend(here);
        }
        by.unwrap_or_default().into_iter().collect()
    }
}

/// The switches that alone take a rail down, the one that takes the fewest others along first
pub(super) fn that_switch_off<'a>(
    switches: &'a [Switch],
    rail: &crate::workspace::ItemRef,
) -> Vec<&'a Switch> {
    let takes = |switch: &&Switch| switch.rails.iter().any(|r| r.item == *rail);
    let mut found: BTreeMap<usize, Vec<&Switch>> = BTreeMap::new();
    for switch in switches.iter().filter(takes) {
        found.entry(switch.rails.len()).or_default().push(switch);
    }
    found.into_values().flatten().collect()
}
