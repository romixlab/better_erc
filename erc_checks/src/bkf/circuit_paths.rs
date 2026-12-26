//! The ways inside a chip that let a current from one net into another, by its circuit: what the back-feed checks ask of
//! a part whose inside is known.
//!
//! Each way between two supplies of a part has one check that judges it ([`judge`]), so that one cause gives one finding.
//! A way that may conduct, though nobody knows it, is kept with the reason: its finding is an estimate.

use crate::Ctx;
use crate::conn::circuit_protect::graph;
use erc_analysis::conduction::Edge;
use erc_analysis::conduction::inner::{InnerEdge, Kind, Stopped};
use erc_analysis::power_states::{ALL_ON, Conducts, OffWhile, PowerState};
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
        let mut docs: Vec<&str> = self.inner.elements.iter().map(|e| e.doc.as_str()).collect();
        docs.dedup();
        Provenance::Assumed {
            rule: format!(
                "it conducts, which is not known: {} ({})",
                why.text(cx.board()),
                docs.join(", ")
            ),
        }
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
        ways.sort_by_key(|way| !way.is_sure());
        if !ways.is_empty() {
            found.push((state, ways));
        }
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
