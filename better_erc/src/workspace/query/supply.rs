//! Why a net has its supply or not in a state of the product, and which switches take it away.

use super::states::that_switch_off;
use super::{Named, On};
use crate::workspace::ItemRef;
use crate::workspace::states::{SwitchKey, SwitchKind};
use erc_analysis::power_states::{Cause, Control, Feed, Level, OffWhile, PowerState, Switched};
use erc_model::{NetId, Subject};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Whether a net has its supply in the chosen state
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "is")]
pub enum Supply {
    On,
    Off {
        /// Why, in words (`J1 is absent`, `U1.12 (PA3) switches off U5.3 (EN)`)
        reason: String,
        /// What the reason comes from: a pin that switches, a part that is absent, a rail
        causes: Vec<Named>,
        /// The changed switches that take it away, each by itself or, where none does, together. Empty when it is
        /// off with everything on too.
        by: Vec<SwitchKey>,
    },
    Unknown {
        /// Why berc cannot tell (`what switches U3 is not known: ...`)
        reason: String,
        /// The part or rail in doubt; empty when no source is known
        causes: Vec<Named>,
    },
}

/// How a rail that is on with everything on can be switched off
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "is")]
pub enum SwitchOff {
    /// By each of these switches, the one that takes the fewest other rails along first; never empty
    Possible { switches: Vec<SwitchKey> },
    /// By none, and why
    Impossible { reason: String },
}

/// A reason in words with the items it comes from
type Why = (String, Vec<Named>);

impl On<'_> {
    /// The level of a net in a state; `None` for a net that is no rail and that power reaches in no state
    fn level_in(&self, state: &PowerState, net: NetId) -> Option<Level> {
        if self.circuit.analyses.power.is_rail(net) {
            return Some(state.level(net).unwrap_or(Level::Unknown));
        }
        // The analysis follows signals through series parts too, and has them off
        let live = |s: &PowerState| s.level(net).is_some_and(|level| level != Level::Off);
        let listed = self.circuit.resting().into_iter();
        let mut states = listed.chain(self.circuit.states()).chain([state]);
        states.any(live).then(|| state.level(net)).flatten()
    }

    /// The level of a net in the chosen state
    pub(super) fn level(&self, net: NetId) -> Option<Level> {
        self.level_in(&self.levels.power, net)
    }

    /// [`On::level`] with the reason for one that is not on
    pub(super) fn supply(&self, net: NetId) -> Option<Supply> {
        let state = &self.levels.power;
        Some(match self.level(net)? {
            Level::On => Supply::On,
            Level::Off => self.off(net),
            Level::Unknown => {
                let (reason, causes) = self.why_unknown(state, net);
                Supply::Unknown { reason, causes }
            }
        })
    }

    /// The switches that take a rail down
    pub(super) fn switch_off(&self, net: NetId) -> SwitchOff {
        let switches = that_switch_off(self.selected.snapshot.switches(), &self.whole_net(net));
        if !switches.is_empty() {
            let switches = switches.into_iter().map(|s| s.key.clone()).collect();
            return SwitchOff::Possible { switches };
        }
        let Some(all_on) = self.circuit.resting() else {
            return SwitchOff::Impossible {
                reason: "no state is known".to_owned(),
            };
        };
        let reason = match self.level_in(all_on, net) {
            Some(Level::On) if self.circuit.analyses.power.is_rail(net) => self.why_always(net),
            Some(Level::On) => "it is no rail, and the switches are those of rails".to_owned(),
            Some(Level::Off) => {
                let held = self.held_off(all_on, net);
                let why = held.map_or_else(no_source, |(why, _)| why);
                format!("it is off with everything on: {why}")
            }
            Some(Level::Unknown) | None => self.why_unknown(all_on, net).0,
        };
        SwitchOff::Impossible { reason }
    }

    /// The item of a net with every board attached: the switches name their rails by it
    fn whole_net(&self, net: NetId) -> ItemRef {
        let snapshot = &self.selected.snapshot;
        let member = self.circuit.members(net).first();
        let whole = member.and_then(|(board, net)| {
            let circuit = snapshot.circuit(*board)?;
            Some(snapshot.named_net(circuit, circuit.net(*board, *net)?).item)
        });
        whole.unwrap_or_else(|| self.item(Subject::Net(self.circuit.board, net)))
    }

    fn feeds(&self) -> &[Feed] {
        &self.circuit.analyses.power_states.feeds
    }

    /// The nets a net's supply rests on, itself among them
    fn behind(&self, net: NetId) -> BTreeSet<NetId> {
        let mut behind = BTreeSet::from([net]);
        let mut open = vec![net];
        while let Some(net) = open.pop() {
            for feed in self.feeds().iter().filter(|f| f.to == net) {
                let before = self.circuit.analyses.power_states.rests_on(feed);
                open.extend(before.into_iter().filter(|n| behind.insert(*n)));
            }
        }
        behind
    }

    /// Why a net that is on stays on whatever switch is changed
    fn why_always(&self, net: NetId) -> String {
        let behind = self.behind(net);
        let sources = self.circuit.analyses.power_states.sources.iter();
        let names: Vec<&str> = sources
            .filter(|s| !s.nets.is_disjoint(&behind))
            .map(|s| self.designator(s.part))
            .collect();
        match names.as_slice() {
            [] => "it is always fed".to_owned(),
            [one] => format!("it is always fed from {one}"),
            many => format!("no switch takes away all of {}", many.join(", ")),
        }
    }

    /// Why a net is off in the chosen state: what sets the state apart, else what holds it off with everything on
    fn off(&self, net: NetId) -> Supply {
        let state = &self.levels.power;
        let states = &self.circuit.analyses.power_states;
        let causes = states.off_by(net, &state.causes);
        if !causes.is_empty() {
            let mut by: Vec<SwitchKey> = Vec::new();
            for key in causes.iter().filter_map(|c| self.levels.keys.get(c)) {
                if !by.contains(key) {
                    by.push(key.clone());
                }
            }
            let (reason, causes) = self.explain(state, net, &self.behind(net), causes);
            return Supply::Off { reason, causes, by };
        }
        // Taking the boards off does it, whatever else is changed
        let taken = that_switch_off(self.selected.snapshot.switches(), &self.whole_net(net));
        let taken = taken
            .into_iter()
            .filter(|s| s.key.kind == SwitchKind::Board);
        let taken: Vec<_> = taken
            .filter(|s| self.selected.state.changed.contains(&s.key))
            .collect();
        if !taken.is_empty() {
            let phrases: Vec<String> = taken
                .iter()
                .map(|s| format!("{} is detached", s.key.name))
                .collect();
            return Supply::Off {
                reason: phrases.join(" and "),
                causes: taken.iter().map(|s| s.item.clone()).collect(),
                by: taken.iter().map(|s| s.key.clone()).collect(),
            };
        }
        let (reason, causes) = self
            .held_off(state, net)
            .unwrap_or_else(|| (no_source(), Vec::new()));
        Supply::Off {
            reason,
            causes,
            by: Vec::new(),
        }
    }

    /// The analysis's own words for causes that take `net` off
    fn explain(
        &self,
        state: &PowerState,
        net: NetId,
        behind: &BTreeSet<NetId>,
        causes: Vec<Cause>,
    ) -> Why {
        let mut switches = Vec::new();
        for feed in self.feeds().iter().filter(|f| behind.contains(&f.to)) {
            feed.each_control(&mut |enable, control| {
                let Control::Driven { driver, .. } = &control.value else {
                    return;
                };
                let switched = Switched {
                    part: feed.part,
                    enable,
                    driver: *driver,
                };
                if !switches.contains(&switched) {
                    switches.push(switched);
                }
            });
        }
        let items = causes.iter().map(|cause| match cause {
            Cause::SwitchedOff(pin) => self.pin(*pin),
            Cause::Absent(part) | Cause::Unclear(part) => self.part(*part),
            Cause::Stated(net) => self.net(*net),
        });
        let items = items.collect();
        let off = OffWhile {
            on: net,
            off: net,
            state: state.name.clone(),
            states: Vec::new(),
            causes,
            switches,
            opened: Vec::new(),
        };
        (off.reason(self.circuit.on()), items)
    }

    /// The nearest feed that holds a net off whatever the state's causes
    fn held_off(&self, state: &PowerState, net: NetId) -> Option<Why> {
        let is_off = |net: NetId| state.level(net).unwrap_or(Level::Off) == Level::Off;
        let mut waits = None;
        let mut seen = BTreeSet::from([net]);
        let mut open = std::collections::VecDeque::from([net]);
        while let Some(net) = open.pop_front() {
            for feed in self.feeds().iter().filter(|f| f.to == net) {
                let part = self.designator(feed.part);
                if state.opened(feed) == Some(Level::Off) && !is_off(feed.from) {
                    let why = format!("{part} opens at the voltage of this state");
                    return Some((why, vec![self.part(feed.part)]));
                }
                let bias = feed.bias.as_ref().filter(|b| b.is_required);
                let lost = bias.and_then(|b| b.rails.iter().find(|r| is_off(**r)));
                if let Some(rail) = lost.filter(|_| !is_off(feed.from)) {
                    let rail = self.net(*rail);
                    let why = format!("{part} has no bias supply: {} is off", rail.name);
                    return Some((why, vec![rail]));
                }
                match self.circuit.analyses.power_states.held_by(feed, state) {
                    Control::Never => {
                        let item = feed
                            .enable
                            .map_or_else(|| self.part(feed.part), |p| self.pin(p));
                        let why = format!("{part} is held off: {}", rule(feed));
                        return Some((why, vec![item]));
                    }
                    Control::Rails {
                        rails,
                        inverted: true,
                    } if !rails.iter().any(|r| is_off(*r)) => {
                        let rails = self.nets(rails);
                        let names: Vec<&str> = rails.iter().map(|r| r.name.as_str()).collect();
                        let why = format!("{part} is off while {} is on", names.join(", "));
                        return Some((why, rails));
                    }
                    Control::Rails {
                        rails,
                        inverted: false,
                    } => {
                        let off: Vec<NetId> =
                            rails.iter().copied().filter(|r| is_off(*r)).collect();
                        if let (None, Some(rail)) = (&waits, off.first()) {
                            let rail = self.net(*rail);
                            let why = format!("{part} waits for {}, which is off", rail.name);
                            waits = Some((why, vec![rail]));
                        }
                        open.extend(off.into_iter().filter(|r| seen.insert(*r)));
                    }
                    Control::Driven { driver, .. } if !is_off(feed.from) => {
                        let causes = vec![Cause::SwitchedOff(*driver)];
                        return Some(self.explain(state, net, &BTreeSet::from([net]), causes));
                    }
                    _ => {}
                }
                if is_off(feed.from) && seen.insert(feed.from) {
                    open.push_back(feed.from);
                }
            }
        }
        // Nothing further back holds it off: the enables wait for each other, or no power gets there
        waits
    }

    /// Why it is not known whether a net is on: the first feed to it that may be on and is not known to be
    fn why_unknown(&self, state: &PowerState, net: NetId) -> Why {
        let unknown = |net: NetId| state.level(net) == Some(Level::Unknown);
        let feeds = self.feeds().iter().filter(|f| f.to == net);
        for feed in feeds.filter(|f| state.level(f.from).is_some_and(|l| l != Level::Off)) {
            let part = self.designator(feed.part);
            if state.opened(feed) == Some(Level::Unknown) {
                let why = format!("whether {part} is open at this voltage is not known");
                return (why, vec![self.part(feed.part)]);
            }
            if unknown(feed.from) {
                let from = self.net(feed.from);
                let why = format!("{part} feeds it from {}, itself unknown", from.name);
                return (why, vec![from]);
            }
            let mut bias = feed.bias.iter().flat_map(|b| &b.rails);
            if let Some(rail) = bias.find(|r| !state.is_on(**r)) {
                let rail = self.net(*rail);
                let why = format!(
                    "{part} also needs {}, which is not known to be on",
                    rail.name
                );
                return (why, vec![rail]);
            }
            match &feed.control.value {
                Control::Unknown => {
                    let why = format!("what switches {part} is not known: {}", rule(feed));
                    return (why, vec![self.part(feed.part)]);
                }
                Control::Rails { rails, .. } => {
                    if let Some(rail) = rails.iter().find(|r| unknown(**r)) {
                        let rail = self.net(*rail);
                        let why = format!("{} switches {part}, itself unknown", rail.name);
                        return (why, vec![rail]);
                    }
                }
                // A driver switches one way or the other, unless its part is off
                Control::Driven { driver, .. } => {
                    let driver = self.pin(*driver);
                    let why = format!("{} switches {part} and has no supply", driver.name);
                    return (why, vec![driver]);
                }
                Control::Always | Control::Never => {}
            }
        }
        ("no source is known to feed it".to_owned(), Vec::new())
    }
}

fn no_source() -> String {
    "no source feeds it".to_owned()
}

/// What the control of a feed rests on, in words
fn rule(feed: &Feed) -> String {
    feed.control.source.args().join(" ")
}
