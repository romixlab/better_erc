//! Any state of the product, by its causes, and the states the project names: what firmware or a person does, such as
//! sleep.
//!
//! Such a state is a set of switches like any other, and what follows from it is worked out in the same way. The project
//! may add voltages of rails that differ in it. A rail with a voltage has power: where the schematic does not tell
//! whether it is on, the voltage does. It does not switch on what the state switches off.

use super::circuit_volts::Between;
use super::evaluate::{Opened, ROUNDS_MAX, Setting, Step};
use super::{ALL_ON, Cause, Graph, Level, OFF, PowerState, PowerStates};
use crate::power_tree::{PowerTree, Span, VoltageBy};
use erc_model::{NetId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// A power state as the project gives it
#[derive(Clone, Debug, PartialEq)]
pub struct GivenState {
    pub name: String,
    /// What differs from everything on
    pub causes: BTreeSet<Cause>,
    /// The voltages of the nets that differ from those with everything on
    pub volts: BTreeMap<NetId, Span>,
    /// Where the project gives it
    pub source: Provenance,
}

impl PowerStates {
    /// Adds the states the project gives to those the checks look at, none by the name of [`ALL_ON`] or [`OFF`]
    pub fn give(&mut self, given: Vec<GivenState>, tree: &PowerTree, graph: Graph) {
        let is_own = |name: &str| [ALL_ON, OFF].contains(&name);
        for given in given.into_iter().filter(|s| !is_own(&s.name)) {
            let [state, supposed] = [false, true].map(|guess| PowerState {
                source: Some(given.source.clone()),
                ..self.worked_out(
                    given.name.clone(),
                    given.causes.clone(),
                    &given.volts,
                    (tree, graph),
                    guess,
                )
            });
            self.states.push(state);
            self.supposed.push(supposed);
        }
    }

    /// The state with these causes, whatever their combination, and the voltages stated for it. A linked board that is
    /// taken off stays so.
    pub fn state(
        &self,
        name: String,
        causes: BTreeSet<Cause>,
        volts: &BTreeMap<NetId, Span>,
        tree: &PowerTree,
        graph: Graph,
    ) -> PowerState {
        self.worked_out(name, causes, volts, (tree, graph), false)
    }

    /// [`PowerStates::state`], with `guess` what may be: everything unknown is taken as on
    fn worked_out(
        &self,
        name: String,
        mut causes: BTreeSet<Cause>,
        volts: &BTreeMap<NetId, Span>,
        (tree, graph): (&PowerTree, Graph),
        guess: bool,
    ) -> PowerState {
        causes.extend(self.absent_boards());
        let mut levels = self.levels(Setting::of(&causes, guess));
        let is_open = |net: &NetId| levels.get(net).is_none_or(|l| *l == Level::Unknown);
        let live: BTreeSet<NetId> = volts.keys().copied().filter(is_open).collect();
        if !live.is_empty() {
            levels = self.levels(Setting {
                live: &live,
                ..Setting::of(&causes, guess)
            });
        }
        let mut state = PowerState {
            name,
            causes,
            source: None,
            levels,
            volts: BTreeMap::new(),
            opened: Opened::new(),
            lost: BTreeSet::new(),
        };
        // What the project gives a voltage has power, whatever a protector before it does
        let is_on = |net: &NetId| state.levels.get(net) != Some(&Level::Off);
        let live: BTreeSet<NetId> = volts.keys().copied().filter(is_on).collect();
        // A protector that opens takes rails down, and its limit may be one of them
        for round in 1..=ROUNDS_MAX {
            let opened = self.pass_on(volts, &mut state, tree, graph);
            if opened == state.opened {
                break;
            }
            state.opened = if round == ROUNDS_MAX {
                in_doubt(&opened, &state.opened)
            } else {
                opened
            };
            state.levels = self.levels(Setting {
                live: &live,
                opened: &state.opened,
                ..Setting::of(&state.causes, guess)
            });
        }
        // A rail that is off since the last look has no voltage
        let levels = &state.levels;
        state
            .volts
            .retain(|net, _| levels.get(net) != Some(&Level::Off));
        state
    }

    /// Gives a state its voltages: those stated for it, also of the rails that take theirs from one of them through a
    /// link or a load switch. A switch with a circuit passes what it lets through in the state. Gives where a protector
    /// opens at the voltage, or may.
    fn pass_on(
        &self,
        stated: &BTreeMap<NetId, Span>,
        state: &mut PowerState,
        tree: &PowerTree,
        graph: Graph,
    ) -> Opened {
        let mut opened = Opened::new();
        if stated.is_empty() {
            return opened;
        }
        let ways: Vec<Vec<NetId>> = tree
            .voltages
            .keys()
            .filter_map(|net| from_stated(*net, stated, tree))
            .collect();
        let between = Between::new(graph.conduction);
        state.lost.clear();
        state.volts = stated.clone();
        state
            .volts
            .retain(|net, _| state.levels.get(net) != Some(&Level::Off));
        // The limit of a switch may be a rail that takes its own voltage from a stated one, so again until they agree
        for round in 1..=ROUNDS_MAX {
            let mut volts = stated.clone();
            let mut lost = BTreeSet::new();
            let mut now = Opened::new();
            for way in &ways {
                let stated = way.first().and_then(|net| stated.get(net));
                let (Some(stated), Some(last)) = (stated, way.last()) else {
                    continue;
                };
                let span = way.windows(2).try_fold(*stated, |span, step| {
                    let step = (step[0], step[1]);
                    if let Some(level) = self.opened((graph, &between), step, state, span) {
                        now.insert(step, level);
                    }
                    self.arrives((graph, &between), step, state, span)
                });
                match span {
                    Some(span) => {
                        volts.insert(*last, span);
                    }
                    None => {
                        lost.insert(*last);
                    }
                }
            }
            volts.retain(|net, _| state.levels.get(net) != Some(&Level::Off));
            let is_settled =
                between.is_empty() || (volts == state.volts && lost == state.lost && now == opened);
            if !is_settled && round == ROUNDS_MAX {
                // Switches that open and close each other: no voltage holds, and none is certain
                let nets = volts.keys().chain(state.volts.keys());
                let differs = |net: &NetId| volts.get(net) != state.volts.get(net);
                let differing: BTreeSet<NetId> = nets.copied().filter(differs).collect();
                volts.retain(|net, _| !differing.contains(net));
                lost.extend(state.lost.iter().copied().chain(differing));
                now = in_doubt(&now, &opened);
            }
            state.volts = volts;
            state.lost = lost;
            opened = now;
            if is_settled {
                break;
            }
        }
        opened
    }

    /// The causes that take a net off by themselves, else the fewest that do it together; none for a net that is off
    /// without them or that they leave on
    pub fn off_by(&self, net: NetId, causes: &BTreeSet<Cause>) -> Vec<Cause> {
        self.enough(causes, |causes| {
            let levels = self.levels(Setting::of(causes, false));
            levels.get(&net) == Some(&Level::Off)
        })
    }

    /// The causes that leave a change without effect: with them in place no net is at another level for it. None while
    /// it has an effect, and for a change that has none even by itself.
    pub fn taken_by(&self, change: &BTreeSet<Cause>, causes: &BTreeSet<Cause>) -> Vec<Cause> {
        let others: BTreeSet<Cause> = causes.difference(change).copied().collect();
        self.enough(&others, |others| {
            let both: BTreeSet<Cause> = others.union(change).copied().collect();
            let at = |causes: &BTreeSet<Cause>| self.levels(Setting::of(causes, false));
            at(others) == at(&both)
        })
    }

    /// The causes of a set that alone make `holds` true, else a smallest part of the set that does; none where the whole
    /// set does not, or none of it does as well
    fn enough(
        &self,
        causes: &BTreeSet<Cause>,
        holds: impl Fn(&BTreeSet<Cause>) -> bool,
    ) -> Vec<Cause> {
        let base = self.absent_boards();
        let with = |causes: &BTreeSet<Cause>| holds(&causes.union(&base).copied().collect());
        if !with(causes) || with(&BTreeSet::new()) {
            return Vec::new();
        }
        let alone = |cause: &Cause| with(&BTreeSet::from([*cause]));
        let singles: Vec<Cause> = causes.iter().copied().filter(alone).collect();
        if !singles.is_empty() {
            return singles;
        }
        let mut left = causes.clone();
        for cause in causes {
            let mut fewer = left.clone();
            fewer.remove(cause);
            if with(&fewer) {
                left = fewer;
            }
        }
        left.into_iter().collect()
    }
}

/// What two rounds say of the protectors, not known where they differ
fn in_doubt(now: &Opened, before: &Opened) -> Opened {
    let steps = now.keys().chain(before.keys());
    let level = |step: &Step| match (now.get(step), before.get(step)) {
        (Some(now), Some(before)) if now == before => *now,
        _ => Level::Unknown,
    };
    steps.map(|step| (*step, level(step))).collect()
}

/// The rails from one with a stated voltage to `net`, each of which passes it to the next; `None` where none does
fn from_stated(net: NetId, stated: &BTreeMap<NetId, Span>, tree: &PowerTree) -> Option<Vec<NetId>> {
    let mut way = vec![net];
    let mut seen = BTreeSet::from([net]);
    let mut at = net;
    while !stated.contains_key(&at) {
        // A rail named `+3V3A` states 3.3 V itself, and still takes what the link in front of it brings
        let mut facts = tree.voltages.get(&at).into_iter().flat_map(|f| f.iter());
        at = facts.find_map(|fact| match fact.value.1 {
            VoltageBy::Passed(from) => Some(from),
            _ => None,
        })?;
        if !seen.insert(at) {
            return None;
        }
        way.push(at);
    }
    way.reverse();
    Some(way)
}
