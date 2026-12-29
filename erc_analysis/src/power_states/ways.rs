//! Which way power goes in one state: what brings a net its power, and what takes it on from there.
//!
//! A link that passes power both ways, such as a ferrite, is two feeds, and both are on. Only one of them is the way
//! the power goes: the one whose supply does not come from its own far end.

use super::evaluate::Setting;
use super::{Cause, Feed, Level, PowerSource, PowerState, PowerStates};
use erc_model::NetId;
use std::collections::BTreeSet;

/// The ways of the power in one state, from [`PowerStates::ways`]
#[derive(Clone, Debug)]
pub struct PowerWays<'a> {
    /// The connectors and batteries that are there
    sources: Vec<&'a PowerSource>,
    /// The feeds that pass power, from a net that is on to one that is on
    passing: Vec<&'a Feed>,
    /// The nets that are on though no source here reaches them: the project says so
    stated: BTreeSet<NetId>,
}

/// What brings a net its power
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origins<'a> {
    /// The connectors and batteries on the net itself
    pub sources: Vec<&'a PowerSource>,
    /// The feeds into the net, each with a supply that does not come from the net
    pub feeds: Vec<&'a Feed>,
}

impl PowerStates {
    /// Which way power goes in a state
    pub fn ways(&self, state: &PowerState) -> PowerWays<'_> {
        let setting = Setting {
            opened: &state.opened,
            ..Setting::of(&state.causes, false)
        };
        let is_there = |s: &&PowerSource| !state.causes.contains(&Cause::Absent(s.part));
        let passes = |f: &&Feed| {
            let levels = &state.levels;
            state.is_on(f.from)
                && state.is_on(f.to)
                && self.condition(f, levels, levels, setting) == Level::On
        };
        let mut ways = PowerWays {
            sources: self.brought().filter(is_there).collect(),
            passing: self.feeds.iter().filter(passes).collect(),
            stated: BTreeSet::new(),
        };
        let reached = ways.reached(None);
        let stated = state.volts.keys().copied();
        ways.stated = stated
            .filter(|net| state.is_on(*net) && !reached.contains(net))
            .collect();
        ways
    }
}

impl<'a> PowerWays<'a> {
    /// What brings a net its power; nothing for a net that is not on, and where no source is known
    pub fn origins(&self, net: NetId) -> Origins<'a> {
        let reached = self.reached(Some(net));
        let sources = self.sources.iter().copied();
        let feeds = self.passing.iter().copied();
        Origins {
            sources: sources.filter(|s| s.nets.contains(&net)).collect(),
            feeds: feeds
                .filter(|f| f.to == net && reached.contains(&f.from))
                .collect(),
        }
    }

    /// The feeds that take power on from a net, each to a net that is not where the power comes from
    pub fn onward(&self, net: NetId) -> Vec<&'a Feed> {
        let feeds = self.passing.iter().copied();
        feeds
            .filter(|f| f.from == net && self.reached(Some(f.to)).contains(&net))
            .collect()
    }

    /// The nets that power reaches without passing through `around`
    fn reached(&self, around: Option<NetId>) -> BTreeSet<NetId> {
        let is_open = |net: &NetId| Some(*net) != around;
        let brought = self.sources.iter().flat_map(|s| &s.nets);
        let start = brought.chain(&self.stated).copied().filter(is_open);
        let mut reached: BTreeSet<NetId> = start.collect();
        let mut open: Vec<NetId> = reached.iter().copied().collect();
        while let Some(net) = open.pop() {
            for feed in self.passing.iter().filter(|f| f.from == net) {
                if is_open(&feed.to) && reached.insert(feed.to) {
                    open.push(feed.to);
                }
            }
        }
        reached
    }
}
