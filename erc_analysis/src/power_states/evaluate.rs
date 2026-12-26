//! Which nets are on in a state, and the states worth a look.

use super::{
    ALL_ON, Bias, Cause, Control, Feed, Level, OFF, PowerSource, PowerState, PowerStates,
    SwitchedSupply, Term,
};
use crate::power::Power;
use erc_model::{Board, NetId, PartId, PinId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

/// How often the rails are worked out again when a feed is on while a rail is off
pub(super) const ROUNDS_MAX: usize = 8;

pub(super) type Levels = BTreeMap<NetId, Level>;

/// No net
static NO_NETS: BTreeSet<NetId> = BTreeSet::new();

/// No feed
static NO_STEPS: Opened = BTreeMap::new();

/// The nets that power passes between, from the first to the second
pub(super) type Step = (NetId, NetId);

/// Where a protector has opened at the voltage of a state, with the most that still passes: nothing, or not known
pub(super) type Opened = BTreeMap<Step, Level>;

/// What a state is worked out for
#[derive(Clone, Copy)]
pub(super) struct Setting<'a> {
    /// What differs from everything on
    pub causes: &'a BTreeSet<Cause>,
    /// The nets that have power as the project says, though nothing shows where it comes from
    pub live: &'a BTreeSet<NetId>,
    pub opened: &'a Opened,
    /// Takes everything unknown as on, but for the parts the causes name
    pub guess: bool,
}

impl<'a> Setting<'a> {
    pub(super) fn of(causes: &'a BTreeSet<Cause>, guess: bool) -> Self {
        Self {
            causes,
            live: &NO_NETS,
            opened: &NO_STEPS,
            guess,
        }
    }
}

/// Whether a control that no pin drives lets power pass
fn passes(control: &Control, levels: &Levels, before: &Levels) -> Level {
    match control {
        Control::Always => Level::On,
        Control::Never => Level::Off,
        Control::Rails { rails, inverted } => {
            let from = if *inverted { before } else { levels };
            let level = |net: &NetId| from.get(net).copied().unwrap_or(Level::Off);
            let all = rails.iter().map(level).min().unwrap_or(Level::Unknown);
            match (all, inverted) {
                (level, false) => level,
                (Level::On, true) => Level::Off,
                (Level::Unknown, true) => Level::Unknown,
                (Level::Off, true) => Level::On,
            }
        }
        Control::Driven { .. } | Control::Unknown => Level::Unknown,
    }
}

/// A level with the unknown taken as on
pub(super) fn known(level: Level) -> Level {
    match level {
        Level::Unknown => Level::On,
        level => level,
    }
}

impl Bias {
    /// What the bias rails let the part do
    pub(super) fn level(&self, levels: &Levels) -> Level {
        let level = |net: &NetId| levels.get(net).copied().unwrap_or(Level::Off);
        match self.rails.iter().map(level).min() {
            None | Some(Level::On) => Level::On,
            Some(Level::Off) if self.is_required => Level::Off,
            Some(Level::Off | Level::Unknown) => Level::Unknown,
        }
    }
}

impl PowerStates {
    /// The level of every net power may reach
    pub(super) fn levels(&self, setting: Setting) -> Levels {
        let mut before = Levels::new();
        for _ in 0..ROUNDS_MAX {
            let now = self.settle(setting, &before);
            if now == before {
                return now;
            }
            before = now;
        }
        // Rails that switch each other off: no state holds
        let after = self.settle(setting, &before);
        after
            .into_iter()
            .map(|(net, level)| {
                let same = before.get(&net) == Some(&level);
                (net, if same { level } else { Level::Unknown })
            })
            .collect()
    }

    /// Power spread from the sources through the feeds until nothing changes. A feed that is on while a rail is off
    /// goes by that rail's level in `before`.
    fn settle(&self, setting: Setting, before: &Levels) -> Levels {
        let Setting {
            causes,
            live,
            guess,
            ..
        } = setting;
        let mut levels: Levels = self
            .feeds
            .iter()
            .flat_map(|f| [f.from, f.to])
            .map(|net| (net, Level::Off))
            .collect();
        let unclear = if guess { Level::On } else { Level::Unknown };
        levels.extend(self.unclear.iter().map(|net| (*net, unclear)));
        for source in self.brought() {
            let present = !causes.contains(&Cause::Absent(source.part));
            for net in &source.nets {
                let level = levels.entry(*net).or_insert(Level::Off);
                if present {
                    *level = Level::On;
                }
            }
        }
        levels.extend(live.iter().map(|net| (*net, Level::On)));
        levels.extend(causes.iter().filter_map(|cause| match cause {
            Cause::Stated(net) => Some((*net, Level::Off)),
            _ => None,
        }));
        // The feeds to look at again when a net comes up
        let mut waiting: BTreeMap<NetId, Vec<&Feed>> = BTreeMap::new();
        for feed in &self.feeds {
            waiting.entry(feed.from).or_default().push(feed);
            feed.each_control(&mut |_, control| {
                let control = match &control.value {
                    Control::Driven { idle, .. } => idle.as_deref(),
                    control => Some(control),
                };
                if let Some(Control::Rails {
                    rails,
                    inverted: false,
                }) = control
                {
                    for rail in rails.iter().filter(|r| **r != feed.from) {
                        waiting.entry(*rail).or_default().push(feed);
                    }
                }
            });
            for rail in feed.bias.iter().flat_map(|b| &b.rails) {
                waiting.entry(*rail).or_default().push(feed);
            }
            for rail in feed.terms.iter().flat_map(Term::supplies) {
                waiting.entry(rail).or_default().push(feed);
            }
        }
        let powered = levels.iter().filter(|(_, level)| **level > Level::Off);
        let mut open: Vec<NetId> = powered.map(|(net, _)| *net).collect();
        while let Some(net) = open.pop() {
            for feed in waiting.get(&net).into_iter().flatten() {
                let from = levels.get(&feed.from).copied().unwrap_or(Level::Off);
                let to = levels.get(&feed.to).copied().unwrap_or(Level::Off);
                if from <= to || causes.contains(&Cause::Stated(feed.to)) {
                    continue;
                }
                let level = from.min(self.condition(feed, &levels, before, setting));
                if level > to {
                    levels.insert(feed.to, level);
                    open.push(feed.to);
                }
            }
        }
        levels
    }

    /// Whether a feed passes what is in front of it: its control lets it, it has its bias supply, and no protector on the
    /// way has opened
    pub(super) fn condition(
        &self,
        feed: &Feed,
        levels: &Levels,
        before: &Levels,
        setting: Setting,
    ) -> Level {
        let control = match &feed.terms {
            Some(terms) => self.term(terms, feed.part, (levels, before), setting),
            None => {
                let control = &feed.control.value;
                self.decides(control, Some(feed.part), levels, before, setting)
            }
        };
        let bias = feed.bias.as_ref().map_or(Level::On, |b| b.level(levels));
        let opened = setting.opened.get(&(feed.from, feed.to));
        let supposed = |level| if setting.guess { known(level) } else { level };
        control
            .min(supposed(bias))
            .min(supposed(opened.copied().unwrap_or(Level::On)))
    }

    /// Whether a control lets its part conduct; `part` is that of a feed, whose cause may be [`Cause::Unclear`]
    pub(super) fn decides(
        &self,
        control: &Control,
        part: Option<PartId>,
        levels: &Levels,
        before: &Levels,
        setting: Setting,
    ) -> Level {
        let Setting { causes, guess, .. } = setting;
        match control {
            Control::Driven {
                driver, high, idle, ..
            } => {
                let changed = causes.contains(&Cause::SwitchedOff(*driver));
                let is_on = (self.usual.get(driver) == Some(high)) != changed;
                // What a state switches off stays off, also when the driver goes down with it
                let is_dead = is_on && self.is_dead(*driver, before);
                let are_dead = || self.drivers_dead(control, before);
                match idle.as_deref() {
                    _ if !is_on => Level::Off,
                    _ if !is_dead => Level::On,
                    Some(idle) if are_dead() => {
                        let level = passes(idle, levels, before);
                        if guess { known(level) } else { level }
                    }
                    _ if guess => Level::On,
                    _ => Level::Unknown,
                }
            }
            Control::Unknown if part.is_some_and(|part| causes.contains(&Cause::Unclear(part))) => {
                Level::Off
            }
            Control::Unknown if guess => Level::On,
            _ => passes(control, levels, before),
        }
    }

    /// Whether no pin that drives a line has a supply
    pub(super) fn drivers_dead(&self, control: &Control, before: &Levels) -> bool {
        let Control::Driven { driver, others, .. } = control else {
            return false;
        };
        let mut drivers = others.iter().chain([driver]);
        drivers.all(|pin| self.is_dead(*pin, before))
    }

    /// Whether the part of a driving pin has none of its supplies. Nothing in `before` is known in the first round, and
    /// the part has them.
    fn is_dead(&self, driver: PinId, before: &Levels) -> bool {
        self.supplies
            .get(&driver)
            .is_some_and(|nets| nets.iter().all(|net| before.get(net) == Some(&Level::Off)))
    }

    /// The sources, and the connectors a linked board was taken off
    pub(super) fn brought(&self) -> impl Iterator<Item = &PowerSource> {
        self.sources.iter().chain(&self.open)
    }

    /// Fills in the states from the sources and feeds
    pub(super) fn derive_states(&mut self, board: &Board, power: &Power) {
        self.usual = self.usual_levels();
        let this: &PowerStates = self;
        let base = this.absent_boards();
        let state = |more: &[Cause], guess: bool| {
            let causes: BTreeSet<Cause> = base.iter().chain(more).copied().collect();
            let levels = this.levels(Setting::of(&causes, guess));
            PowerState {
                name: resting_name(board),
                causes,
                source: None,
                levels,
                volts: BTreeMap::new(),
                opened: Opened::new(),
                lost: BTreeSet::new(),
            }
        };
        let (rest, supposed) = (state(&[], false), state(&[], true));
        let mut beyond = Vec::new();
        let mut switched = Vec::new();
        for driver in this.usual.keys().copied() {
            let off = state(&[Cause::SwitchedOff(driver)], false);
            let rails = this.rails_of(board, power, driver, (&rest, &off));
            if !rails.is_empty() {
                switched.push(SwitchedSupply { driver, rails });
            }
            beyond.push(off);
        }
        self.keep_apart(&mut switched);
        let absent = |s: &PowerSource| state(&[Cause::Absent(s.part)], false);
        beyond.extend(this.sources.iter().map(absent));
        beyond.retain(|s| s.levels != rest.levels);

        let unclear = this.feeds.iter();
        let unclear = unclear.filter(|f| f.is_unclear());
        let unclear: BTreeSet<PartId> = unclear.map(|f| f.part).collect();
        let mut possible = vec![supposed.clone()];
        possible.extend(
            unclear
                .iter()
                .map(|part| state(&[Cause::Unclear(*part)], true)),
        );
        possible.extend(beyond.iter().map(|s| {
            let causes: Vec<Cause> = s.causes.iter().copied().collect();
            state(&causes, true)
        }));

        if base.is_empty() {
            let off = this.without_sources(&rest);
            self.states = vec![rest, off.clone()];
            self.supposed = vec![supposed, off];
        } else {
            let causes = BTreeSet::new();
            beyond.push(PowerState {
                name: ALL_ON.to_owned(),
                levels: this.levels(Setting::of(&causes, false)),
                causes,
                source: None,
                volts: BTreeMap::new(),
                opened: Opened::new(),
                lost: BTreeSet::new(),
            });
            self.rest = Some(rest);
        }
        self.switched = switched;
        self.beyond = beyond;
        self.possible = possible;
    }

    /// The state with every source absent. Nothing has power then, wherever a net takes it from.
    fn without_sources(&self, rest: &PowerState) -> PowerState {
        let nets = rest.levels.keys();
        PowerState {
            name: OFF.to_owned(),
            causes: self.sources.iter().map(|s| Cause::Absent(s.part)).collect(),
            source: None,
            levels: nets.map(|net| (*net, Level::Off)).collect(),
            volts: BTreeMap::new(),
            opened: Opened::new(),
            lost: BTreeSet::new(),
        }
    }

    /// The causes every state has: the connectors a linked board was taken off
    pub(super) fn absent_boards(&self) -> BTreeSet<Cause> {
        self.open.iter().map(|s| Cause::Absent(s.part)).collect()
    }

    /// What a pin switches, as [`SwitchedSupply::rails`] has it; the states are the one without any change and the one
    /// with only this pin's switch off
    fn rails_of(
        &self,
        board: &Board,
        power: &Power,
        driver: PinId,
        (rest, off): (&PowerState, &PowerState),
    ) -> Vec<NetId> {
        let by_name = |nets: BTreeSet<NetId>| {
            let mut nets: Vec<NetId> = nets.into_iter().collect();
            nets.sort_by(|a, b| natural_cmp(&board.net(*a).name, &board.net(*b).name));
            nets
        };
        let is_rail = |net: &NetId| power.is_rail(*net);
        let own: BTreeSet<NetId> = self.driven(driver).map(|f| f.to).collect();
        let behind = self.together(&own, off);
        let mut rails = by_name(own.iter().copied().filter(is_rail).collect());
        rails.extend(by_name(behind.into_iter().filter(is_rail).collect()));
        if rails.is_empty() {
            let lost = |net: &NetId| rest.is_on(*net) && !off.is_on(*net);
            let lost: BTreeSet<NetId> = rest.levels.keys().copied().filter(lost).collect();
            rails = by_name(lost.iter().copied().filter(is_rail).collect());
            if rails.is_empty() {
                rails = by_name(lost.intersection(&own).copied().collect());
            }
        }
        rails
    }

    /// Takes a rail that two switches take down out of the group that only sets its enable: it goes with its supply
    fn keep_apart(&self, switched: &mut [SwitchedSupply]) {
        let feeds = |group: &SwitchedSupply, rail: NetId| {
            let mut into = self.feeds.iter().filter(|f| f.to == rail);
            into.any(|f| group.rails.contains(&f.from) || f.is_switched_by(group.driver))
        };
        let groups = switched.to_vec();
        for group in switched.iter_mut() {
            let all = group.clone();
            group.rails.retain(|rail| {
                let mut others = groups.iter().filter(|g| g.driver != all.driver);
                feeds(&all, *rail) || !others.any(|g| g.rails.contains(rail) && feeds(g, *rail))
            });
        }
    }

    /// The nets behind `own`, at any depth, that go off with them and that no other pin and nothing unknown switches
    fn together(&self, own: &BTreeSet<NetId>, off: &PowerState) -> BTreeSet<NetId> {
        let mut out = BTreeSet::new();
        let mut open: Vec<NetId> = own.iter().copied().collect();
        while let Some(net) = open.pop() {
            for feed in &self.feeds {
                let goes_along = match &feed.control.value {
                    Control::Always => feed.from == net,
                    Control::Rails { rails, inverted } => {
                        !inverted && (feed.from == net || rails.contains(&net))
                    }
                    Control::Never | Control::Driven { .. } | Control::Unknown => false,
                };
                let is_new = !own.contains(&feed.to) && off.is_off(feed.to);
                if goes_along && is_new && out.insert(feed.to) {
                    open.push(feed.to);
                }
            }
        }
        out
    }

    /// The feeds that a pin switches by itself
    pub fn driven(&self, pin: PinId) -> impl Iterator<Item = &Feed> {
        self.feeds.iter().filter(move |f| f.is_switched_by(pin))
    }

    /// The level each driver has with everything on: the one that switches on the first feed it drives
    fn usual_levels(&self) -> BTreeMap<PinId, bool> {
        let mut out = BTreeMap::new();
        for feed in &self.feeds {
            feed.each_control(&mut |_, control| {
                if let Control::Driven { driver, high, .. } = &control.value {
                    out.entry(*driver).or_insert(*high);
                }
            });
        }
        out
    }
}

/// The name of the state with no switch changed: everything on, or which linked boards are taken off
fn resting_name(board: &Board) -> String {
    let taken_off: BTreeSet<&str> = board.open.values().map(String::as_str).collect();
    if taken_off.is_empty() {
        return ALL_ON.to_owned();
    }
    let names = taken_off.into_iter().map(|name| format!("{name} detached"));
    names.collect::<Vec<_>>().join(", ")
}
