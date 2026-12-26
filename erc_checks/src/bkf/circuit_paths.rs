//! The ways inside a chip that let a current from one net into another, by its circuit: what the back-feed checks ask of
//! a part whose inside is known.
//!
//! Each way between two supplies of a part has one check that judges it ([`judge`]), so that one cause gives one finding.
//! A way that may conduct, though nobody knows it, is kept with the reason: its finding is an estimate.

use super::bkf_4_reverse::{Backfed, backfed_in};
use crate::Ctx;
use crate::conn::circuit_protect::graph;
use erc_analysis::conduction::Edge;
use erc_analysis::conduction::inner::{InnerEdge, Kind, Stopped};
use erc_analysis::feed::SourceKind;
use erc_analysis::power_states::{
    ALL_ON, Conducts, Feed, OffWhile, PowerSource, PowerState, PowerStates,
};
use erc_analysis::power_tree::ConverterKind;
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::BTreeSet;

/// A way through a part
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InnerWay<'c> {
    pub part: PartId,
    pub inner: &'c InnerEdge,
    /// Never [`Conducts::No`]
    pub conducts: Conducts,
}

impl InnerWay<'_> {
    /// Where the way is written; assumed where only a block diagram shows it, and where it is not known whether it
    /// conducts
    pub fn source(&self, cx: &Ctx) -> Provenance {
        let Conducts::NotKnown(why) = &self.conducts else {
            return self.inner.source();
        };
        Provenance::Assumed {
            rule: format!(
                "it conducts, which is not known: {} ({})",
                why.text(cx.board()),
                self.docs()
            ),
        }
    }

    /// The pages of its elements
    pub fn docs(&self) -> String {
        let mut docs: Vec<&str> = self.inner.elements.iter().map(|e| e.doc.as_str()).collect();
        docs.dedup();
        docs.join(", ")
    }

    /// Whether the datasheet says that it is there, and the state that it conducts
    pub fn is_sure(&self) -> bool {
        self.conducts == Conducts::Yes && !self.inner.is_from_figure()
    }
}

/// Whether a current goes through a way of a circuit from one net to the other while the way conducts
fn goes(edge: &Edge, inner: &InnerEdge, (from, to): (NetId, NetId)) -> bool {
    let is_along = (edge.a, edge.b) == (from, to);
    let is_against = (edge.b, edge.a) == (from, to);
    match inner.kind {
        Kind::Contact | Kind::Resistor => is_along || is_against,
        Kind::Diode => is_along,
        Kind::Clamp | Kind::Buffer { .. } => false,
    }
}

/// The ways of circuits by which a current goes from `from` to `to` in `state`; those that nobody knows of are there too,
/// for a finding that is an estimate
pub(crate) fn inner_ways<'c>(
    cx: &'c Ctx,
    (from, to): (NetId, NetId),
    state: &PowerState,
) -> Vec<InnerWay<'c>> {
    let conduction = cx.conduction();
    let edges = conduction.inner.edges.iter();
    edges
        .filter_map(|(i, inner)| {
            let edge = conduction.edges.get(*i)?;
            let fits = goes(edge, inner, (from, to));
            let conducts = fits.then(|| cx.power_states().conducts(graph(cx), *i, state))?;
            (conducts != Conducts::No).then_some(InnerWay {
                part: edge.part,
                inner,
                conducts,
            })
        })
        .collect()
}

/// The ways from a rail that is on into one that is off, while that is so
pub(crate) struct Passing<'c> {
    /// In the state that says most, the surest first; never empty
    pub ways: Vec<InnerWay<'c>>,
    /// The name of that state
    pub state: &'c str,
    /// All listed states with a way, as [`OffWhile::states`] has them: empty when it is so with everything on too
    states: Vec<String>,
}

impl Passing<'_> {
    /// Leaves only the states in `why` that have a way
    pub fn narrow(&self, why: &mut OffWhile) {
        why.states.clone_from(&self.states);
    }

    /// The state as the end of a phrase, where it is not the one whose reason `why` gives
    pub fn in_state(&self, why: &OffWhile) -> String {
        in_state(self.state, why)
    }
}

/// `state` as the end of a phrase, where it is not the one whose reason `why` gives
pub(crate) fn in_state(state: &str, why: &OffWhile) -> String {
    if state == why.state {
        String::new()
    } else {
        format!(" in the state `{state}`")
    }
}

/// The listed states in which the one rail of `why` is off while the other is on, the one that its reason tells of first
pub(crate) fn states_of<'c>(cx: &'c Ctx, why: &OffWhile) -> Vec<&'c PowerState> {
    let states = &cx.power_states().states;
    let is_told = |s: &&PowerState| s.name == why.state;
    let others = states.iter().filter(|s| {
        !is_told(s) && (why.states.contains(&s.name) || (s.is_on(why.on) && s.is_off(why.off)))
    });
    states.iter().filter(is_told).chain(others).collect()
}

/// The `wanted` ways through circuits from one net to the other while the rails of `why` are as it says; `None` when
/// they are surely open in every state
pub(crate) fn passing<'c>(
    cx: &'c Ctx,
    nets: (NetId, NetId),
    why: &OffWhile,
    wanted: &dyn Fn(&InnerWay) -> bool,
) -> Option<Passing<'c>> {
    let mut found: Vec<(&PowerState, Vec<InnerWay>)> = Vec::new();
    for state in states_of(cx, why) {
        let mut ways = inner_ways(cx, nets, state);
        ways.retain(wanted);
        found.push((state, ways));
    }
    surest(cx, found)
}

/// The state that says most of those with a way, by the ways in each; `None` without any way
fn surest<'c>(
    cx: &Ctx,
    mut found: Vec<(&'c PowerState, Vec<InnerWay<'c>>)>,
) -> Option<Passing<'c>> {
    found.retain(|(_, ways)| !ways.is_empty());
    for (_, ways) in &mut found {
        ways.sort_by_key(|way| !way.is_sure());
    }
    let names: BTreeSet<&str> = found.iter().map(|(state, _)| state.name.as_str()).collect();
    let states = listed(cx, &names);
    let is_sure = |ways: &[InnerWay]| ways.iter().any(InnerWay::is_sure);
    let best = found.iter().position(|(_, ways)| is_sure(ways));
    let (state, ways) = found.into_iter().nth(best.unwrap_or(0))?;
    Some(Passing {
        ways,
        state: &state.name,
        states,
    })
}

/// The `switches` of circuits ([`InnerEdge`] by its index) that stay closed when `off` loses its own source, and so hold
/// it up from `on`. Both nets need a source beside these switches.
///
/// In the power states of the board such a rail counts as on, or the switch as open because it waits for the supply that
/// it holds up itself. So the states are worked out without the switches, and then each switch is asked with `off` up. One
/// that a pin drives is left out: the pin can open it, and the state of the pin is a choice of the design.
pub(crate) fn held_up<'c>(
    cx: &'c Ctx,
    switches: &BTreeSet<usize>,
    (on, off): (NetId, NetId),
) -> Option<(Backfed, Passing<'c>)> {
    let states = cx.power_states();
    let conduction = cx.conduction();
    let part_of = |i: usize| conduction.edges.get(i).map(|edge| edge.part);
    let is_between = |feed: &Feed| [(on, off), (off, on)].contains(&(feed.from, feed.to));
    let stays = |part: PartId| {
        let own = |f: &&Feed| f.part == part && is_between(f);
        let mut own = states.feeds.iter().filter(own).peekable();
        own.peek().is_some() && own.all(|f| f.drivers().is_empty())
    };
    // A pass gate that takes its gate from the rail it feeds stays a threshold below it, and so holds nothing up
    let is_limited = |i: usize| {
        let inner = conduction.inner.edges.get(&i);
        let mut limits = inner.into_iter().flat_map(|inner| &inner.passes_up_to);
        limits.any(|pin| cx.board().pin(*pin).net == Some(off))
    };
    let switches = switches.iter().copied();
    let switches: Vec<usize> = switches
        .filter(|i| part_of(*i).is_some_and(stays) && !is_limited(*i))
        .collect();
    let parts: BTreeSet<PartId> = switches.iter().filter_map(|i| part_of(*i)).collect();
    let is_own = |feed: &Feed| parts.contains(&feed.part) && is_between(feed);
    // Most load switches are the only supply of their output: no need to work out anything for them
    let is_fed = |net: NetId| {
        !states.has_origin(net)
            || states.sources.iter().any(|s| s.nets.contains(&net))
            || states.feeds.iter().any(|f| f.to == net && !is_own(f))
    };
    if !is_fed(on) || !is_fed(off) {
        return None;
    }
    let mut without = states.clone();
    without.feeds.retain(|f| !is_own(f));
    if !again(cx, &without, states.resting()?, off).is_on(off) {
        return None;
    }
    let worked_out = states.states.iter();
    let worked_out = worked_out.map(|s| again(cx, &without, s, off)).collect();
    without.states = worked_out;
    let mut fed = backfed_in(cx, &without, *parts.first()?, (on, off))?;
    fed.takers.retain(|part| !parts.contains(part));
    if fed.takers.is_empty() {
        return None;
    }

    let mut held = without.clone();
    held.sources.push(PowerSource {
        part: *parts.first()?,
        kind: SourceKind::LoadSwitch,
        nets: BTreeSet::from([off]),
    });
    let is_told = |name: &str| name == fed.why.value.state;
    let both = states.states.iter().zip(&without.states);
    let mut both: Vec<_> = both
        .filter(|(s, alone)| is_told(&s.name) || (alone.is_on(on) && alone.is_off(off)))
        .collect();
    both.sort_by_key(|(s, _)| !is_told(&s.name));
    let found = both.into_iter().map(|(state, _)| {
        let up = again(cx, &held, state, off);
        let ways = switches.iter().filter_map(|i| {
            let conducts = held.conducts(graph(cx), *i, &up);
            (conducts != Conducts::No).then_some(InnerWay {
                part: part_of(*i)?,
                inner: conduction.inner.edges.get(i)?,
                conducts,
            })
        });
        (state, ways.collect())
    });
    let passing = surest(cx, found.collect())?;
    passing.narrow(&mut fed.why.value);
    Some((fed, passing))
}

/// A state of the board worked out again with the feeds and sources of `states`, and the voltages of all rails but
/// `except`, whose own may come through what is looked at
fn again(cx: &Ctx, states: &PowerStates, state: &PowerState, except: NetId) -> PowerState {
    let rails = cx.power().rails.keys().filter(|net| **net != except);
    let volts = rails.filter_map(|net| Some((*net, state.voltage(*net)?)));
    let mut out = states.state(
        state.name.clone(),
        state.causes.clone(),
        &volts.collect(),
        cx.power_tree(),
        graph(cx),
    );
    out.source.clone_from(&state.source);
    out
}

/// The names of these states as [`OffWhile::states`] has them: in the order of the listed states, and none when the state
/// with everything on is among them
pub(crate) fn listed(cx: &Ctx, names: &BTreeSet<&str>) -> Vec<String> {
    if names.contains(ALL_ON) {
        return Vec::new();
    }
    let all = cx.power_states().states.iter().map(|s| &s.name);
    all.filter(|name| names.contains(name.as_str()))
        .cloned()
        .collect()
}

/// Whether the circuit of `part` states that its switch between two nets blocks while it is off. Only for nets that
/// [`passing`] found no way between: an element that is not in the circuit is not known, so its absence says nothing.
pub(crate) fn is_known_blocked(cx: &Ctx, part: PartId, (a, b): (NetId, NetId)) -> bool {
    let conduction = cx.conduction();
    let inner = &conduction.inner;
    let is_between =
        |edge: &Edge| edge.part == part && [(a, b), (b, a)].contains(&(edge.a, edge.b));
    let has_switch = inner.edges.iter().any(|(i, inner)| {
        inner.kind == Kind::Contact
            && !inner.is_from_figure()
            && conduction.edges.get(*i).is_some_and(is_between)
    });
    let is_at = |stop: &Stopped, net: NetId| {
        let mut pins = stop.pins.iter();
        pins.any(|pin| cx.board().pin(*pin).net == Some(net))
    };
    let mut stopped = inner.stopped.iter();
    has_switch && !stopped.any(|s| s.part == part && is_at(s, a) && is_at(s, b))
}

/// The check that judges a way inside a chip between two of its supplies
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Judge {
    /// `BKF-4`: a transistor, a load switch or the switches of a buck converter
    Switch,
    /// `BKF-5`: the pass transistor of a linear regulator
    Linear,
    /// `BKF-6`: anything else
    Structure,
}

pub(crate) fn judge(cx: &Ctx, edge: &Edge) -> Judge {
    let ends = [(Some(edge.a), Some(edge.b)), (Some(edge.b), Some(edge.a))];
    let mut own = cx.power_tree().of_part(edge.part);
    let between = own.find(|c| ends.contains(&(c.power_input, c.output)));
    let class = cx.classes().get(edge.part);
    match between.map(|c| c.kind) {
        Some(ConverterKind::Linear) => Judge::Linear,
        Some(ConverterKind::LoadSwitch | ConverterKind::Buck) => Judge::Switch,
        _ if class.is_transistor() || class == PartClass::LoadSwitch => Judge::Switch,
        _ => Judge::Structure,
    }
}

/// Boards of part rows for the tests of the checks that read circuits
#[cfg(test)]
pub(crate) mod bench {
    use crate::testing::{Row, netlist};
    use crate::{Check, Confidence, Finding, RunOptions, run_with};

    pub const P: &str = "passive";

    /// A USB-C port that brings a net in
    macro_rules! port {
        ($designator:expr, $net:expr) => {
            (
                $designator,
                "Connector:USB_C_Receptacle_PowerOnly_6P",
                "USB_C_Receptacle",
                &[("VBUS", "passive", $net), ("GND", "passive", "GND")],
            )
        };
    }

    /// A part of two pins
    macro_rules! two {
        ($designator:expr, $lib:expr, $value:expr, $a:expr, $b:expr) => {
            (
                $designator,
                $lib,
                $value,
                &[("~", "passive", $a), ("~", "passive", $b)],
            )
        };
    }

    /// A microcontroller with its supply and the net of `PA0`
    macro_rules! mcu {
        ($designator:expr, $supply:expr, $pa0:expr) => {
            (
                $designator,
                "MCU:MCU",
                "STM32G0B1",
                &[
                    ("VDD", "power_in", $supply),
                    ("VSS", "power_in", "GND"),
                    ("PA0", "bidirectional", $pa0),
                ],
            )
        };
    }
    pub(crate) use {mcu, port, two};

    /// A project file with a state `without_j1` or `without_j2`: that port is unplugged
    pub fn without(port: u8) -> String {
        format!("[states.without_j{port}]\nabsent = [\"J{port}\"]\n")
    }

    /// The part file `own.toml` with the part `OWN1`: its pins, more keys of the entry, and its circuit
    pub fn own(pins: &[&str], entry: &str, circuit: &str) -> String {
        format!(
            "[docs]\nD = \"Test part, Rev. A\"\n[[part]]\nname = \"OWN1\"\nmatch = [\"OWN1*\"]\n{entry}\n\
             [[part.pin]]\nnames = {pins:?}\ndoc = \"D p. 1\"\n[part.circuit]\n{circuit}"
        )
    }

    /// What `check` finds on a board of `rows` with this project file and the part file `own.toml`. A check that did not
    /// run fails the test: it finds nothing for another reason.
    pub fn found(
        check: &'static dyn Check,
        rows: &[Row],
        project: &str,
        own: &str,
    ) -> Vec<Finding> {
        let mut opts = RunOptions::default();
        let project = crate::project_file::ProjectFile::parse("t.berc.toml", project).unwrap();
        opts.config.overlay(&project.config);
        if !own.is_empty() {
            let files = &mut opts.config.part_files;
            files.insert("own.toml".to_owned(), own.to_owned());
        }
        let report = run_with(&[check], &netlist(rows), &opts).unwrap();
        let id = check.meta().id;
        let status = report.checks.iter().find(|c| c.id == id).unwrap();
        assert!(
            matches!(status.status, crate::report::Status::Ran { .. }),
            "{id} did not run: {status:?}"
        );
        report
            .findings
            .into_iter()
            .chain(report.candidates)
            .collect()
    }

    /// The one finding there is
    pub fn one(found: Vec<Finding>) -> Finding {
        assert_eq!(found.len(), 1, "one finding: {found:#?}");
        found.into_iter().next().unwrap()
    }

    pub fn is_estimate(finding: &Finding) -> bool {
        finding.confidence == Confidence::Estimate
    }
}
