//! Power states (NET-8): which rails can be off while others are on, and why, from the schematic alone.
//!
//! The power tree becomes a graph of [`Feed`]s: a converter, load switch, transistor, diode or passive link that
//! brings a net up from another one, on a condition ([`Control`]). Power enters at the [`PowerSource`]s, the
//! connectors and batteries. A [`PowerState`] says for each net whether it is on when some sources are absent and
//! some switches are off.
//!
//! A feed goes the way the design means it to. What a part leaks backwards while a rail is off (the body diode of a
//! switch, the inductor and diode of a disabled boost) is no feed: that current is what the backfeed checks look for,
//! on a rail that counts as off.
//!
//! What no source states stays [`Level::Unknown`]: a rail without a known origin, an enable nothing is known to set, a
//! supply selected by an analog switch. An answer that rests on one is assumed.
//!
//! A state is a set of [`Cause`]s, and [`PowerStates::state`] works out any set. The checks look at the listed ones
//! ([`PowerStates::states`]): [`ALL_ON`], [`OFF`], and those the project names, such as sleep ([`GivenState`]), with the
//! voltages the rails have in them.
//!
//! On a board that a linked one was taken off (NET-29, [`Board::open`]) every state has the open connectors absent: what
//! came through them is off. Only the states the project names are listed there.

mod circuit_volts;
mod circuits;
mod conducts;
mod control;
mod evaluate;
mod given;
mod network;
#[cfg(test)]
pub(crate) mod tests;
mod ways;

use crate::class::PartClasses;
use crate::conduction::Conduction;
use crate::feed::{Feeds, SourceKind};
use crate::pins::Pins;
use crate::power::Power;
use crate::power_tree::{PowerTree, Span};
pub use circuits::Term;
use erc_model::system::primary_name;
use erc_model::{Board, Fact, NetId, PartId, PinId, Provenance, View};
use evaluate::{Opened, Setting};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub use circuit_volts::Carried;
pub use conducts::{Conducts, Graph, Unsure};
pub use given::GivenState;
pub use ways::{Origins, PowerWays};

/// The name of the state with every source present and every switch on
pub const ALL_ON: &str = "All on";

/// The name of the state with every source absent: no net has power
pub const OFF: &str = "Off";

/// Whether a net has its supply, the least certain in the middle
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Level {
    Off,
    Unknown,
    On,
}

/// A connector or battery that brings power onto the board: present or not by itself
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSource {
    pub part: PartId,
    /// [`SourceKind::Connector`] or [`SourceKind::Battery`]
    pub kind: SourceKind,
    /// The rails it brings, together
    pub nets: BTreeSet<NetId>,
}

/// When a feed passes power
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Control {
    Always,
    /// Held off for good, such as an enable tied to ground
    Never,
    /// While all of these rails are on, or `inverted`: while not all are
    Rails {
        rails: BTreeSet<NetId>,
        inverted: bool,
    },
    /// While `driver` holds its line high, or low for `high: false`. Feeds with one driver switch together. The driver
    /// is a pin of an MCU, another IC, a connector or a switch.
    Driven {
        driver: PinId,
        high: bool,
        /// The other pins that drive the same line
        others: BTreeSet<PinId>,
        /// What the pulls on the line make of it while no driver has a supply; `None` when that is not known. Never
        /// `Driven` nor `Unknown`.
        idle: Option<Box<Control>>,
    },
    /// The rule of the fact says what is not known
    Unknown,
}

/// The supplies a part needs beside the one it passes on, such as the `VBIAS` of a load switch
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bias {
    pub rails: BTreeSet<NetId>,
    /// Without them the part passes nothing; else it is not known what it does
    pub is_required: bool,
}

/// A part that brings a net up from another one
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feed {
    pub part: PartId,
    pub from: NetId,
    pub to: NetId,
    /// The pin that switches it: an enable, a gate or a base
    pub enable: Option<PinId>,
    pub bias: Option<Bias>,
    pub control: Fact<Control>,
    /// The whole condition where one control does not say it, such as two enable pins: it decides then, and not
    /// [`Feed::control`]. That is the one of its controls that is least certain to let power pass, or
    /// [`Control::Unknown`] where no single one stands for the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<Term>,
}

/// What sets a state apart from [`ALL_ON`]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Cause {
    /// The feeds this pin drives are switched off
    SwitchedOff(PinId),
    /// This connector is unplugged or has its board taken off, this battery is empty or removed
    Absent(PartId),
    /// This net is off as the project says, whatever feeds it
    Stated(NetId),
    /// The feeds through this part may be off: what controls them is not known
    Unclear(PartId),
}

/// One combination of sources and switches
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PowerState {
    /// [`ALL_ON`], [`OFF`], or the project's own name for it
    pub name: String,
    /// Empty for [`ALL_ON`]
    pub causes: BTreeSet<Cause>,
    /// Where the project gives the state; `None` for one read from the schematic
    pub source: Option<Provenance>,
    /// Of every net power reaches in some state, and of every rail
    levels: BTreeMap<NetId, Level>,
    /// The voltages the project gives for this state, and those of the rails they are passed on to
    volts: BTreeMap<NetId, Span>,
    /// Where a protector has opened at these voltages, or may have
    opened: Opened,
    /// The nets that a voltage of this state does not reach, or not surely: the one with everything on is not theirs
    lost: BTreeSet<NetId>,
}

impl PowerState {
    /// Whether a net has its supply in this state; `None` for a net no power is known to reach that is no rail
    pub fn level(&self, net: NetId) -> Option<Level> {
        self.levels.get(&net).copied()
    }

    pub fn is_on(&self, net: NetId) -> bool {
        self.level(net) == Some(Level::On)
    }

    pub fn is_off(&self, net: NetId) -> bool {
        self.level(net) == Some(Level::Off)
    }

    /// The voltage of a net where this state gives one; `None` where nothing says that it differs from the one with
    /// everything on
    pub fn voltage(&self, net: NetId) -> Option<Span> {
        self.volts.get(&net).copied()
    }

    /// Whether the part of a feed has opened by itself at the voltage of this state: [`Level::Off`] for one that has,
    /// [`Level::Unknown`] for one that may have
    pub fn opened(&self, feed: &Feed) -> Option<Level> {
        self.opened.get(&(feed.from, feed.to)).copied()
    }

    /// Whether a net without a voltage of its own in this state ([`PowerState::voltage`]) has the one with everything
    /// on. Not so behind a protector that opened at the voltage in front of it.
    pub fn has_usual_voltage(&self, net: NetId) -> bool {
        !self.lost.contains(&net)
    }
}

/// Why one rail is off while another is on
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffWhile {
    /// The rail that is on
    pub on: NetId,
    /// The rail that is off
    pub off: NetId,
    /// The listed state it happens in, the one with the fewest causes
    pub state: String,
    /// All the listed states it happens in; empty when it does with everything on too
    pub states: Vec<String>,
    /// The fewest causes that do it
    pub causes: Vec<Cause>,
    /// The parts the causes switch off
    pub switches: Vec<Switched>,
    /// The parts that open by themselves at the voltage of the state
    pub opened: Vec<PartId>,
}

/// A part that a driver switches off
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switched {
    pub part: PartId,
    /// Its enable, gate or base
    pub enable: Option<PinId>,
    /// The pin that drives it
    pub driver: PinId,
}

impl OffWhile {
    /// The reason as a phrase that follows "off when": `U1.12 (PA3) switches off U5.3 (EN)`, `J1 is absent`
    pub fn reason(&self, board: &Board) -> String {
        // On only while another supply is absent
        if self.causes.is_empty() && self.opened.is_empty() {
            return "every supply is present".to_owned();
        }
        let name = |part: PartId| board.part(part).designator.as_str();
        let mut phrases: Vec<String> = self
            .causes
            .iter()
            .map(|cause| match cause {
                Cause::SwitchedOff(driver) => {
                    // A switch in the supply itself is its own driver
                    let own = board.pin(*driver).part;
                    let switched: Vec<String> = self
                        .switches
                        .iter()
                        .filter(|s| s.driver == *driver && s.part != own)
                        .map(|s| match s.enable {
                            Some(pin) => pin_label(board, pin),
                            None => name(s.part).to_owned(),
                        })
                        .collect();
                    if switched.is_empty() {
                        format!("{} is open", name(own))
                    } else {
                        let driver = pin_label(board, *driver);
                        format!("{driver} switches off {}", switched.join(", "))
                    }
                }
                Cause::Absent(part) => match board.open.get(part) {
                    Some(linked) => format!("{linked} is detached"),
                    None => format!("{} is absent", name(*part)),
                },
                Cause::Stated(net) if *net == self.off => {
                    format!("the project file has it off in the state `{}`", self.state)
                }
                Cause::Stated(net) => format!("{} is off", primary_name(&board.net(*net).name)),
                Cause::Unclear(part) => format!("{} is off, if it can be", name(*part)),
            })
            .collect();
        let opened = self.opened.iter();
        phrases.extend(opened.map(|part| format!("{} opens at the voltage", name(*part))));
        phrases.join(" and ")
    }

    /// The parts [`OffWhile::reason`] names, for a finding's related parts
    pub fn parts(&self, board: &Board) -> BTreeSet<PartId> {
        self.causes
            .iter()
            .filter_map(|cause| match cause {
                Cause::SwitchedOff(pin) => Some(board.pin(*pin).part),
                Cause::Absent(part) | Cause::Unclear(part) => Some(*part),
                Cause::Stated(_) => None,
            })
            .chain(self.switches.iter().map(|s| s.part))
            .chain(self.opened.iter().copied())
            .collect()
    }

    /// The pins [`OffWhile::reason`] names, for a finding's related pins
    pub fn pins(&self) -> BTreeSet<PinId> {
        self.causes
            .iter()
            .filter_map(|cause| match cause {
                Cause::SwitchedOff(pin) => Some(*pin),
                Cause::Absent(_) | Cause::Stated(_) | Cause::Unclear(_) => None,
            })
            .chain(self.switches.iter().filter_map(|s| s.enable))
            .collect()
    }
}

/// The supplies one pin switches together
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchedSupply {
    pub driver: PinId,
    /// The rails right behind what it switches, by name, then those behind them that no other pin switches: a
    /// regulator without enable, or with one that its input, a rail of these or the same pin sets. Where none of them is a rail, the
    /// rails it takes down further on, else the nets. Never empty.
    pub rails: Vec<NetId>,
}

/// The power states of a board as one variant mounts it
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PowerStates {
    pub sources: Vec<PowerSource>,
    pub feeds: Vec<Feed>,
    /// The drivers that switch something, each a switch of the product
    pub switched: Vec<SwitchedSupply>,
    /// The states the checks look at: [`ALL_ON`], [`OFF`], and those the project gives. With a linked board taken off,
    /// only those the project gives.
    pub states: Vec<PowerState>,
    /// Each of [`PowerStates::states`] with everything unknown taken as on: what may be
    supposed: Vec<PowerState>,
    /// The state without any change, where a linked board is taken off
    rest: Option<PowerState>,
    /// Each switch changed by itself, and with a linked board taken off the state with it: how the board works, no
    /// states to check
    beyond: Vec<PowerState>,
    /// [`PowerStates::beyond`] and the state without any change with everything unknown taken as on, and with each part
    /// of unknown control off
    possible: Vec<PowerState>,
    /// The connectors that a linked board was taken off, with the rails it brought
    open: Vec<PowerSource>,
    /// The nets that may take power no feed shows: rails without a known origin, a transformer's secondary
    unclear: BTreeSet<NetId>,
    /// The level each driver has with everything on
    usual: BTreeMap<PinId, bool>,
    /// The supplies of the part of each driver, where all of them are followed back to a source
    supplies: BTreeMap<PinId, BTreeSet<NetId>>,
    /// What sets the pins that the conditions of circuits name, by pin and level
    lines: circuits::Lines,
    /// The voltages of the rails with everything on
    rails: BTreeMap<NetId, Span>,
}

/// The analyses the states are read from
#[derive(Clone, Copy)]
struct Sources<'a> {
    view: View<'a>,
    classes: &'a PartClasses,
    power: &'a Power,
    feeds: &'a Feeds,
    pins: &'a Pins,
    tree: &'a PowerTree,
    conduction: &'a Conduction,
}

impl PowerStates {
    pub fn of(
        view: View,
        classes: &PartClasses,
        power: &Power,
        feeds: &Feeds,
        pins: &Pins,
        tree: &PowerTree,
        conduction: &Conduction,
    ) -> PowerStates {
        let src = Sources {
            view,
            classes,
            power,
            feeds,
            pins,
            tree,
            conduction,
        };
        let mut out = network::build(src);
        out.derive_states(view.board, power);
        out
    }

    /// Whether the supply of a net is followed back to a source that can bring it up
    pub fn has_origin(&self, net: NetId) -> bool {
        let mut all = self.resting().into_iter();
        let mut more = self.beyond.iter().chain(&self.possible);
        !self.unclear.contains(&net) && (all.any(|s| s.is_on(net)) || more.any(|s| s.is_on(net)))
    }

    /// The state with every source absent ([`OFF`]); `None` with a linked board taken off
    pub fn off(&self) -> Option<&PowerState> {
        self.states.iter().find(|s| s.name == OFF)
    }

    /// The state without any change: everything on, but for the linked boards that are taken off
    pub fn resting(&self) -> Option<&PowerState> {
        self.rest.as_ref().or(self.states.first())
    }

    /// The shortest reason for `off` to be off while `on` is on in a listed state ([`PowerStates::states`]). `None` when
    /// that happens in none of them, and when the supply of either is not followed back to a source
    /// ([`PowerStates::has_origin`]) and the project does not name the state.
    ///
    /// The fact is assumed when the answer rests on a control nothing states: a check that needs certainty skips it by
    /// [`Provenance::is_estimate`], another one hands the fact's source to its finding.
    pub fn off_while(&self, off: NetId, on: NetId) -> Option<Fact<OffWhile>> {
        if off == on {
            return None;
        }
        let is_followed = self.has_origin(off) && self.has_origin(on);
        let holds =
            |s: &&PowerState| s.is_on(on) && s.is_off(off) && (is_followed || s.source.is_some());
        let first = |states: &[PowerState], guess: bool| {
            let found = states.iter().filter(holds);
            let mut facts = found.map(|s| self.explained(s, off, on, guess)).enumerate();
            let first = facts.next()?;
            let by = |(i, fact): &(usize, Fact<OffWhile>)| {
                (fact.source.is_estimate(), fact.value.causes.len(), *i)
            };
            let best = facts.fold(first, |a, b| if by(&b) < by(&a) { b } else { a });
            let mut fact = best.1;
            // With everything on too it is no matter of the state
            if states
                .first()
                .is_some_and(|s| s.name != ALL_ON || !holds(&s))
            {
                let names = states.iter().filter(holds).map(|s| s.name.clone());
                fact.value.states = names.collect();
            }
            Some(fact)
        };
        first(&self.states, false).or_else(|| first(&self.supposed, true))
    }

    /// Whether `rail` is on only while `other` is: the order the board enforces between two supplies, whatever switch
    /// is changed. `false` when the supply of either is not followed back to a source.
    pub fn needs(&self, rail: NetId, other: NetId) -> bool {
        let known = self.resting().into_iter().chain(&self.states);
        let mut all = known.chain(&self.beyond).chain(&self.possible);
        self.has_origin(rail)
            && self.has_origin(other)
            && !all.any(|s| s.is_on(rail) && s.is_off(other))
    }

    /// The parts that may switch a supply though nothing is known to control them, with the nets that are off then
    /// and in no listed state while the part still has its input
    pub fn unclear_switches(&self) -> Vec<(PartId, BTreeSet<NetId>)> {
        let is_listed = |part: PartId, net: &NetId| {
            let mut named = self.states.iter().filter(|s| s.source.is_some());
            named.any(|s| {
                let mut feeds = self.feeds.iter().filter(|f| f.part == part);
                s.is_off(*net) && feeds.any(|f| !s.is_off(f.from))
            })
        };
        let states = self.possible.iter().filter_map(|state| {
            let part = state.causes.iter().find_map(|cause| match cause {
                Cause::Unclear(part) => Some(*part),
                _ => None,
            })?;
            let on = self.possible.first()?;
            let nets = state.levels.keys().copied();
            let nets =
                nets.filter(|net| state.is_off(*net) && on.is_on(*net) && !is_listed(part, net));
            Some((part, nets.collect::<BTreeSet<NetId>>()))
        });
        states.filter(|(_, nets)| !nets.is_empty()).collect()
    }

    /// The causes of a state but for the connectors that are open in all of them
    fn changes<'s>(&'s self, state: &'s PowerState) -> impl Iterator<Item = Cause> + 's {
        let causes = state.causes.iter().copied();
        causes.filter(|cause| !self.open.iter().any(|s| Cause::Absent(s.part) == *cause))
    }

    /// The feeds whose driver alone takes a net off, in feed order: how firmware or a user switches this supply
    pub fn switches(&self, net: NetId) -> Vec<&Feed> {
        let drivers: BTreeSet<PinId> = self
            .beyond
            .iter()
            .filter(|s| s.is_off(net))
            .filter_map(|s| {
                let mut causes = self.changes(s);
                match (causes.next(), causes.next()) {
                    (Some(Cause::SwitchedOff(pin)), None) => Some(pin),
                    _ => None,
                }
            })
            .collect();
        let behind = self.behind(net);
        self.feeds
            .iter()
            .enumerate()
            .filter(|(i, feed)| {
                drivers.iter().any(|driver| feed.is_switched_by(*driver)) && behind.contains(i)
            })
            .map(|(_, feed)| feed)
            .collect()
    }

    /// The parts without any supply in a state: those with supply pins, all of them on nets that are off
    pub fn unpowered(
        &self,
        state: &PowerState,
        tree: &PowerTree,
        board: &Board,
    ) -> BTreeSet<PartId> {
        let mut powered: BTreeMap<PartId, bool> = BTreeMap::new();
        for (net, pins) in &tree.loads {
            for pin in pins {
                *powered.entry(board.pin(*pin).part).or_default() |= !state.is_off(*net);
            }
        }
        powered
            .into_iter()
            .filter(|(_, on)| !on)
            .map(|(part, _)| part)
            .collect()
    }

    /// The nets a feed needs: what it passes on, its bias, and what sets its control
    pub fn rests_on(&self, feed: &Feed) -> BTreeSet<NetId> {
        let mut nets = BTreeSet::from([feed.from]);
        nets.extend(feed.bias.iter().flat_map(|b| &b.rails));
        nets.extend(feed.terms.iter().flat_map(Term::supplies));
        feed.each_control(&mut |_, control| {
            let mut control = Some(&control.value);
            while let Some(now) = control.take() {
                match now {
                    Control::Rails { rails, .. } => nets.extend(rails),
                    Control::Driven { driver, idle, .. } => {
                        nets.extend(self.supplies.get(driver).into_iter().flatten());
                        control = idle.as_deref();
                    }
                    Control::Always | Control::Never | Control::Unknown => {}
                }
            }
        });
        nets
    }

    /// The feeds a net's supply may come through, by index
    fn behind(&self, net: NetId) -> BTreeSet<usize> {
        let mut nets = BTreeSet::from([net]);
        let mut open = vec![net];
        let mut out = BTreeSet::new();
        while let Some(net) = open.pop() {
            for (i, feed) in self.feeds.iter().enumerate().filter(|(_, f)| f.to == net) {
                out.insert(i);
                for next in self.rests_on(feed) {
                    if nets.insert(next) {
                        open.push(next);
                    }
                }
            }
        }
        out
    }

    /// The answer of a state with the causes it can do without left out
    fn explained(&self, state: &PowerState, off: NetId, on: NetId, guess: bool) -> Fact<OffWhile> {
        let stated = state.volts.keys().copied();
        let live: BTreeSet<NetId> = stated.filter(|net| state.is_on(*net)).collect();
        let mut causes = state.causes.clone();
        for cause in &state.causes {
            let mut fewer = causes.clone();
            fewer.remove(cause);
            let levels = self.levels(Setting {
                live: &live,
                opened: &state.opened,
                ..Setting::of(&fewer, guess)
            });
            let at = |net: NetId| levels.get(&net).copied();
            if at(off) == Some(Level::Off) && at(on) == Some(Level::On) {
                causes = fewer;
            }
        }
        let behind = self.behind(off);
        let setting = Setting {
            live: &live,
            opened: &state.opened,
            ..Setting::of(&causes, guess)
        };
        let levels = self.levels(setting);
        let mut estimate = guess;
        let mut switches: Vec<Switched> = Vec::new();
        let mut opened: BTreeSet<PartId> = BTreeSet::new();
        // A state without a cause: the rail is on only while its driver is at the other level
        let resting = causes.is_empty();
        let mut named = causes.clone();
        for feed in behind.iter().map(|i| &self.feeds[*i]) {
            if self.condition(feed, &levels, &levels, setting) != Level::Off {
                continue;
            }
            estimate |= feed.control.source.is_estimate();
            // At this voltage it is open, whatever its enable does
            if state.opened(feed) == Some(Level::Off) {
                opened.insert(feed.part);
                continue;
            }
            feed.each_control(&mut |enable, control| {
                let Control::Driven { driver, .. } = &control.value else {
                    return;
                };
                // Of several pins only those that hold it off are a reason
                let is_reason = || {
                    let part = Some(feed.part);
                    self.decides(&control.value, part, &levels, &levels, setting) == Level::Off
                };
                let cause = Cause::SwitchedOff(*driver);
                if (!resting && !causes.contains(&cause)) || (feed.terms.is_some() && !is_reason())
                {
                    return;
                }
                named.insert(cause);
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
        // What both rails rest on is no doubt about the one being on without the other
        estimate |= self
            .way(on, state, guess)
            .into_iter()
            .any(|i| !behind.contains(&i) && self.feeds[i].control.source.is_estimate());
        let value = OffWhile {
            on,
            off,
            state: state.name.clone(),
            states: Vec::new(),
            causes: named.into_iter().collect(),
            switches,
            opened: opened.into_iter().collect(),
        };
        let rule = format!("power state `{}`", state.name);
        Fact::new(
            value,
            if estimate {
                Provenance::Assumed { rule }
            } else {
                Provenance::Derived { rule }
            },
        )
    }

    /// The feeds that are on, back from a net to a source, by the fewest parts
    fn way(&self, net: NetId, state: &PowerState, guess: bool) -> Vec<usize> {
        let present = |net: NetId| {
            self.brought()
                .any(|s| s.nets.contains(&net) && !state.causes.contains(&Cause::Absent(s.part)))
        };
        let mut seen = BTreeSet::from([net]);
        let mut open = VecDeque::from([(net, Vec::new())]);
        while let Some((net, way)) = open.pop_front() {
            if present(net) {
                return way;
            }
            for (i, feed) in self.feeds.iter().enumerate() {
                if feed.to == net
                    && state.is_on(feed.from)
                    && self.condition(
                        feed,
                        &state.levels,
                        &state.levels,
                        Setting {
                            opened: &state.opened,
                            ..Setting::of(&state.causes, guess)
                        },
                    ) == Level::On
                    && seen.insert(feed.from)
                {
                    let mut longer = way.clone();
                    longer.push(i);
                    open.push_back((feed.from, longer));
                }
            }
        }
        Vec::new()
    }
}

/// A pin with its name, when it has one: `U1.12 (PA3)`
fn pin_label(board: &Board, pin: PinId) -> String {
    let p = board.pin(pin);
    if p.name.is_empty() || p.name == "~" || p.name == p.number {
        board.pin_name(pin)
    } else {
        format!("{} ({})", board.pin_name(pin), p.name)
    }
}
