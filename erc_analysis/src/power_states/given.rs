//! Any state of the product, by its causes, and the states the project names: what firmware or a person does, such as
//! sleep.
//!
//! Such a state is a set of switches like any other, and what follows from it is worked out in the same way. The project
//! may add voltages of rails that differ in it. A rail with a voltage has power: where the schematic does not tell
//! whether it is on, the voltage does. It does not switch on what the state switches off.

use super::evaluate::{Levels, Setting};
use super::{ALL_ON, Cause, Level, OFF, PowerState, PowerStates};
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
    pub fn give(&mut self, given: Vec<GivenState>, tree: &PowerTree) {
        let is_own = |name: &str| [ALL_ON, OFF].contains(&name);
        for given in given.into_iter().filter(|s| !is_own(&s.name)) {
            let [state, supposed] = [false, true].map(|guess| PowerState {
                source: Some(given.source.clone()),
                ..self.worked_out(
                    given.name.clone(),
                    given.causes.clone(),
                    &given.volts,
                    tree,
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
    ) -> PowerState {
        self.worked_out(name, causes, volts, tree, false)
    }

    /// [`PowerStates::state`], with `guess` what may be: everything unknown is taken as on
    fn worked_out(
        &self,
        name: String,
        mut causes: BTreeSet<Cause>,
        volts: &BTreeMap<NetId, Span>,
        tree: &PowerTree,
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
        PowerState {
            name,
            causes,
            source: None,
            volts: passed_on(volts, &levels, tree),
            levels,
        }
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

/// The voltages the state gives, also of the rails that take theirs from one of them through a link or a load switch
fn passed_on(
    stated: &BTreeMap<NetId, Span>,
    levels: &Levels,
    tree: &PowerTree,
) -> BTreeMap<NetId, Span> {
    let is_off = |net: &NetId| levels.get(net) == Some(&Level::Off);
    let mut volts = stated.clone();
    for net in tree.voltages.keys() {
        let mut seen = BTreeSet::new();
        let mut at = *net;
        while seen.insert(at) && !stated.contains_key(&at) {
            // A rail named `+3V3A` states 3.3 V itself, and still takes what the link in front of it brings
            let mut facts = tree.voltages.get(&at).into_iter().flat_map(|f| f.iter());
            let front = facts.find_map(|fact| match fact.value.1 {
                VoltageBy::Passed(from) => Some(from),
                _ => None,
            });
            match front {
                Some(from) => at = from,
                None => break,
            }
        }
        if let Some(span) = stated.get(&at) {
            volts.insert(*net, *span);
        }
    }
    volts.retain(|net, _| !is_off(net));
    volts
}
