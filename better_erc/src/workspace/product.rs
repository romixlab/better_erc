//! The circuits of a design in any state of the product (NET-29): with linked boards taken off, sources absent and
//! supplies off, in whatever combination.

use super::snapshot::{self, Circuit};
use super::states::{ALL_ON, NamedState, OFF, ProjectState, StateError, SwitchKey, SwitchSet};
use erc_analysis::power_states::{Cause, PowerState};
use erc_checks::engine;
use erc_checks::project_file::{StateDef, states};
use erc_checks::states::{LinkedBoards, describe};
use erc_checks::{Config, RunOptions};
use erc_model::Design;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// How many sets of boards taken off have their circuits kept; one more and they are worked out again when asked for
const DETACHED_MAX: usize = 32;
/// How many states have their views kept
const VIEWS_MAX: usize = 64;

/// The circuits of an applied design, and those of each set of boards taken off, once they were asked for
#[derive(Debug)]
pub(crate) struct Product {
    /// With its linked boards, all attached
    design: Arc<Design>,
    opts: Arc<RunOptions>,
    /// Of the product with every board attached
    circuits: Arc<Vec<Circuit>>,
    detached: Mutex<BTreeMap<BTreeSet<String>, Arc<Vec<Circuit>>>>,
    views: Mutex<BTreeMap<ProjectState, Arc<View>>>,
}

/// The circuits in one state of the product
#[derive(Debug)]
pub(crate) struct View {
    circuits: Arc<Vec<Circuit>>,
    /// Of each circuit
    levels: Vec<Levels>,
}

/// What a circuit has in one state of the product
#[derive(Debug)]
pub(crate) struct Levels {
    pub power: PowerState,
    /// The switch behind each cause the circuit has
    pub keys: BTreeMap<Cause, SwitchKey>,
}

impl View {
    /// Each circuit with its levels
    pub(crate) fn circuits(&self) -> impl Iterator<Item = (&Circuit, &Levels)> {
        self.circuits.iter().zip(&self.levels)
    }
}

impl Product {
    pub(super) fn new(
        design: Arc<Design>,
        opts: Arc<RunOptions>,
        circuits: Arc<Vec<Circuit>>,
    ) -> Self {
        Self {
            design,
            opts,
            circuits,
            detached: Mutex::default(),
            views: Mutex::default(),
        }
    }

    /// The boards of the design, those of `gone` taken off
    pub(super) fn linked(&self, gone: BTreeSet<String>) -> LinkedBoards<'_> {
        LinkedBoards {
            design: &self.design,
            detached: gone,
        }
    }

    /// The boards that are off in a state
    pub(super) fn gone(&self, changed: &SwitchSet) -> BTreeSet<String> {
        LinkedBoards::attached(&self.design).gone(changed)
    }

    /// The circuits without the boards of `gone`. The first time it analyses the boards that are left.
    pub(super) fn without(&self, gone: &BTreeSet<String>) -> Arc<Vec<Circuit>> {
        if gone.is_empty() {
            return self.circuits.clone();
        }
        let kept = || self.detached.lock().expect("nothing panics with the lock");
        if let Some(circuits) = kept().get(gone) {
            return circuits.clone();
        }
        let circuits = engine::analyse_without(&self.design, gone, &self.opts, |map, cx| {
            vec![snapshot::system_circuit(map, cx)]
        });
        let circuits = Arc::new(circuits);
        let mut kept = kept();
        if kept.len() >= DETACHED_MAX {
            kept.pop_first();
        }
        kept.insert(gone.clone(), circuits.clone());
        circuits
    }

    /// The circuits in a state of the product
    pub(crate) fn view(&self, state: &ProjectState) -> Arc<View> {
        let kept = || self.views.lock().expect("nothing panics with the lock");
        if let Some(view) = kept().get(state) {
            return view.clone();
        }
        let view = Arc::new(self.worked_out(state));
        let mut kept = kept();
        if kept.len() >= VIEWS_MAX {
            kept.pop_first();
        }
        kept.insert(state.clone(), view.clone());
        view
    }

    fn worked_out(&self, state: &ProjectState) -> View {
        let linked = self.linked(self.gone(&state.changed));
        let circuits = self.without(&linked.detached);
        let levels = circuits.iter().map(|circuit| {
            let switches = circuit.switchboard(&linked);
            // A state by its name may have voltages, and the analysis has it worked out
            let listed = state.name.as_deref().and_then(|name| circuit.listed(name));
            let power = listed
                .cloned()
                .unwrap_or_else(|| switches.state(state.label(), &state.changed, &BTreeMap::new()));
            let states = &circuit.analyses.power_states;
            let sources = states.sources.iter().map(|s| Cause::Absent(s.part));
            let supplies = states.switched.iter();
            let supplies = supplies.map(|s| Cause::SwitchedOff(s.driver));
            let causes = sources.chain(supplies).chain(power.causes.iter().copied());
            let keys = causes.filter_map(|cause| Some((cause, switches.key(cause)?)));
            Levels {
                keys: keys.collect(),
                power,
            }
        });
        View {
            levels: levels.collect(),
            circuits: circuits.clone(),
        }
    }

    /// The states the project file names, by name
    pub(crate) fn named(&self) -> Vec<NamedState> {
        self.named_in(&self.opts.config)
    }

    /// A state as the project file would have it with `def`
    pub(crate) fn named_as(&self, name: &str, def: &StateDef) -> NamedState {
        let mut config = self.opts.config.clone();
        config.states = BTreeMap::from([(name.to_owned(), def.clone())]);
        let state = self.named_in(&config).pop();
        state.unwrap_or_else(|| NamedState {
            name: name.to_owned(),
            changed: SwitchSet::new(),
            def: def.clone(),
            problems: vec!["the design has no board".to_owned()],
        })
    }

    fn named_in(&self, config: &Config) -> Vec<NamedState> {
        let linked = self.linked(BTreeSet::new());
        let circuits = self.circuits.iter();
        let mut each = circuits.map(|c| states::named(config, &c.switchboard(&linked)));
        let mut all = each.next().unwrap_or_default();
        for circuit in each {
            for (state, here) in all.iter_mut().zip(circuit) {
                state.changed.extend(here.changed);
                // A state may name what only one of several boards has
                state.problems.retain(|p| here.problems.contains(p));
            }
        }
        let named = all.into_iter().map(|state| NamedState {
            def: config.states.get(&state.name).cloned().unwrap_or_default(),
            name: state.name,
            changed: state.changed,
            problems: state.problems,
        });
        named.collect()
    }

    /// Every switch: the linked boards, the sources and the supplies, those that only a named state tells of too
    pub(crate) fn keys(&self) -> SwitchSet {
        let linked = self.linked(BTreeSet::new());
        let circuits = self.circuits.iter();
        let own = circuits.flat_map(|c| c.switchboard(&linked).keys());
        let named = self.named().into_iter().flat_map(|state| state.changed);
        own.chain(named).collect()
    }

    /// The switches changed in the state Off: every source absent
    fn off(&self) -> SwitchSet {
        let linked = self.linked(BTreeSet::new());
        let circuits = self.circuits.iter();
        circuits
            .flat_map(|c| c.switchboard(&linked).off())
            .collect()
    }

    /// The state of these switches, by its name where the project lists it. One with voltages of its own is more than
    /// its switches, so it goes by its name only when that is asked for.
    pub(super) fn state_of(&self, changed: SwitchSet, named: &[NamedState]) -> ProjectState {
        if changed.is_empty() {
            return ProjectState::default();
        }
        let mut same = named.iter().filter(|s| s.changed == changed);
        let name = match same.find(|s| s.def.voltages.is_empty()) {
            Some(state) => Some(state.name.clone()),
            None => (changed == self.off()).then(|| OFF.to_owned()),
        };
        ProjectState { changed, name }
    }

    /// The state called `name`: Off, All on, or one the project file names
    ///
    /// # Errors
    ///
    /// The project has none of that name.
    pub(super) fn choose(
        &self,
        name: &str,
        named: &[NamedState],
    ) -> Result<ProjectState, StateError> {
        if name == ALL_ON {
            return Ok(ProjectState::default());
        }
        let changed = match named.iter().find(|s| s.name == name) {
            Some(state) => state.changed.clone(),
            None if name == OFF => self.off(),
            None => {
                let own = [OFF, ALL_ON].map(str::to_owned).into_iter();
                return Err(StateError::NoState {
                    name: name.to_owned(),
                    known: own.chain(named.iter().map(|s| s.name.clone())).collect(),
                });
            }
        };
        Ok(ProjectState {
            changed,
            name: Some(name.to_owned()),
        })
    }

    /// The state that a command line gives: one name, or the switches that are changed. A supply goes by any of its
    /// rails.
    ///
    /// # Errors
    ///
    /// The project has no such state or switch.
    pub(crate) fn state_from(&self, texts: &[String]) -> Result<ProjectState, StateError> {
        if texts.is_empty() {
            return Ok(ProjectState::default());
        }
        let named = self.named();
        let keys: Result<Vec<SwitchKey>, _> = texts.iter().map(|t| t.parse()).collect();
        let keys = match (texts, keys) {
            ([one], Err(_)) => return self.choose(one, &named),
            // A state may be called like a switch
            ([one], _) if named.iter().any(|s| s.name == *one) => return self.choose(one, &named),
            (_, Ok(keys)) => keys,
            (_, Err(error)) => return Err(StateError::NoKey(error)),
        };
        let linked = self.linked(BTreeSet::new());
        let boards: Vec<_> = self
            .circuits
            .iter()
            .map(|c| c.switchboard(&linked))
            .collect();
        let mut changed = SwitchSet::new();
        let mut unknown = Vec::new();
        for key in keys {
            match boards.iter().find_map(|b| b.find(key.kind, &key.name)) {
                Some(found) => {
                    changed.insert(found);
                }
                None => unknown.push(key),
            }
        }
        if !unknown.is_empty() {
            return Err(StateError::NoSwitch {
                keys: unknown,
                known: self.keys().into_iter().collect(),
            });
        }
        Ok(self.state_of(changed, &named))
    }
}

impl ProjectState {
    /// The table of the project file for these switches
    pub fn def(&self) -> StateDef {
        StateDef::of(&self.changed)
    }

    /// The state in words: its name, else the changed switches, else `All on`
    pub fn label(&self) -> String {
        self.name.clone().unwrap_or_else(|| describe(&self.changed))
    }
}
