//! Chains (NET-25): the stages that a measured quantity passes through on its way to a converter, for the checks that
//! compare the grades of the parts along it (`ANA-24`, `ANA-25`).
//!
//! # Stages
//!
//! A chain ends at a converter: one input of an ADC with the reference that it measures against ([`Sink`]). Two paths
//! lead there, and an error on either is an error of the reading: the signal path, from a sensor or a connector to the
//! input, and the reference path, from a voltage reference to the reference pin. Both are read backwards, from the
//! converter to their origin, and each part or network on the way is a [`Stage`]:
//!
//! - an op-amp as a follower, a non-inverting or an inverting amplifier, with the resistors that set its gain;
//! - a current-sense amplifier of fixed gain, and the shunt it measures across;
//! - a voltage divider, and the parts in series with the signal (a filter resistor, a ferrite bead);
//! - a voltage reference, or a regulator that serves as one.
//!
//! A path ends where no such stage can be read with certainty: at a connector, a sensor, a difference amplifier, an
//! integrator, a multiplexer, a net that two parts drive. What was read up to there stands. Nothing is guessed, so a
//! path without stages says that nothing is known, never that nothing is there.
//!
//! # How a figure is referred through a stage
//!
//! All figures are compared at one point, as a share of the converter's full scale, which is its reference voltage. A
//! voltage at the input of a stage (an offset, a noise) is multiplied by the gain that the stage has for its own input
//! error ([`Stage::noise_gain`]) and by the gain ([`Stage::gain`]) of every stage behind it, then divided by the
//! reference voltage ([`Chain::share_of_volts`]). A figure that is a share itself (a gain error, the accuracy of a
//! reference, a tolerance) counts as it is, which is right at full scale. On the reference path the same holds with
//! the reference voltage in place of the signal.
//!
//! # How stages combine
//!
//! Errors and drifts add up in the worst case. Noise adds up as the root of the sum of squares. Which figures a stage
//! has, and by which of these rules they count, is the table of [`crate::class_figures`] (CFG-8).
//!
//! # Ratiometric circuits
//!
//! A sensor that the converter's own reference feeds gives a signal that moves with the reference, and the reading does
//! not. [`Chain::ratiometric`] tells where that may be so; the reference then says nothing about the reading.

use crate::analog::{AmpUnit, amp_units};
use crate::class::PartClasses;
use crate::conduction::{Conduction, Edge, Element};
use crate::divider::{Divider, Leg};
use crate::graph::net_pins;
use crate::pins::{Drive, PinUse, Pins};
use crate::power::Power;
use crate::power_tree::PowerTree;
use crate::value::Values;
use erc_model::part_data::PartEntry;
use erc_model::{NetId, PartClass, PartId, PinId, View};
use std::collections::{BTreeMap, BTreeSet};

/// The most stages of one path. A longer one is a loop that the visited nets did not catch, or no measurement.
const STAGES_MAX: usize = 16;

/// A resistor below this between two sense inputs is a shunt, ohms
const SHUNT_OHMS_MAX: f64 = 1.0;

/// The figures that make a part a voltage reference
const REFERENCE_FIGURES: [&str; 3] = ["reference_error", "reference_drift", "reference_noise"];

/// What the chains are read from
#[derive(Clone, Copy)]
pub struct Circuit<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub values: &'a Values,
    pub power: &'a Power,
    pub pins: &'a Pins,
    pub tree: &'a PowerTree,
    pub conduction: &'a Conduction,
    pub data: &'a BTreeMap<PartId, PartEntry>,
    /// The current-sense amplifiers with an output
    pub sense_amps: &'a [SenseAmp],
}

/// A current-sense amplifier with an analog output
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SenseAmp {
    pub part: PartId,
    pub pos: PinId,
    pub neg: PinId,
    pub out: PinId,
}

/// An ADC input with the pin and net of the reference that it measures against
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sink {
    pub pin: PinId,
    pub reference: PinId,
    pub reference_net: NetId,
}

/// What a stage is
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StageKind {
    /// The ADC at the end of the chain
    Converter,
    /// An op-amp with its feedback
    Amplifier,
    SenseAmplifier,
    Shunt,
    Divider,
    /// A part in series with the signal
    Series,
    Reference,
    /// A regulator that serves as the reference
    Regulator,
}

/// A resistor of a stage
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weighted {
    pub part: PartId,
    /// The share of a small relative change of it that arrives at the stage's output: 1 for a shunt, 0.5 for each
    /// resistor of a divider by two
    pub weight: f64,
}

/// One stage of a path
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub kind: StageKind,
    /// The IC of the stage; `None` for passives alone
    pub part: Option<PartId>,
    pub passives: Vec<Weighted>,
    /// What the signal is multiplied by, as a magnitude; `None` when not known
    pub gain: Option<f64>,
    /// What a voltage error at the IC's input is multiplied by; `None` when not known
    pub noise_gain: Option<f64>,
    pub output: NetId,
}

impl Stage {
    /// Every part of the stage
    pub fn parts(&self) -> impl Iterator<Item = PartId> + '_ {
        self.part
            .into_iter()
            .chain(self.passives.iter().map(|p| p.part))
    }
}

/// The stages of one way to the converter, from the converter back to the origin
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub stages: Vec<Stage>,
    /// Every net on the way, the first at the converter
    pub nets: Vec<NetId>,
}

impl Path {
    /// The gain from the output of a stage to the converter; `None` when a stage between has none that is known
    fn gain_behind(&self, stage: usize) -> Option<f64> {
        self.stages.iter().take(stage).map(|s| s.gain).product()
    }

    /// Whether a part is an IC or a passive of one of the stages
    fn has(&self, part: PartId) -> bool {
        self.stages.iter().any(|s| s.parts().any(|p| p == part))
    }
}

/// Which way of a chain a stage is on
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    Signal,
    Reference,
}

/// A converter's input with the stages before it
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub sink: Sink,
    pub signal: Path,
    pub reference: Path,
    /// The reference voltage at the converter, volts; `None` when not known
    pub full_scale: Option<f64>,
    /// Whether the signal may move with the reference
    pub ratiometric: bool,
}

impl Chain {
    pub fn path(&self, way: Way) -> &Path {
        match way {
            Way::Signal => &self.signal,
            Way::Reference => &self.reference,
        }
    }

    /// A voltage error at the input of a stage as a share of the converter's full scale; `None` when a gain or the
    /// reference voltage is not known
    pub fn share_of_volts(&self, way: Way, stage: usize, volts: f64) -> Option<f64> {
        let path = self.path(way);
        let gain = path.stages.get(stage)?.noise_gain? * path.gain_behind(stage)?;
        Some(volts * gain / self.full_scale?)
    }

    /// Whether a part belongs to the chain, the converter included
    pub fn has(&self, view: View, part: PartId) -> bool {
        view.board.pin(self.sink.pin).part == part
            || self.signal.has(part)
            || self.reference.has(part)
    }
}

/// The chain of each converter input
pub fn chains(c: Circuit, sinks: &[Sink]) -> Vec<Chain> {
    // The inputs of one ADC share the way of their reference
    let mut references: BTreeMap<NetId, Path> = BTreeMap::new();
    sinks
        .iter()
        .filter_map(|sink| {
            let input = c.view.board.pin(sink.pin).net?;
            let signal = c.follow(input);
            let reference = references
                .entry(sink.reference_net)
                .or_insert_with(|| c.follow(sink.reference_net))
                .clone();
            Some(Chain {
                sink: *sink,
                full_scale: c.volts(&reference),
                ratiometric: c.ratiometric(&signal, &reference),
                signal,
                reference,
            })
        })
        .collect()
}

/// The stages read at one net, with the net before them and the part that leads there
struct Step {
    stages: Vec<Stage>,
    next: Option<(NetId, Option<PartId>)>,
}

/// What drives a net
enum Driver<'a> {
    Amplifier(AmpUnit),
    SenseAmp(&'a SenseAmp),
    Reference(PartId),
    Regulator(PartId),
    /// An output of a part that is no stage: a DAC, a comparator, a logic gate
    Other,
}

impl<'a> Circuit<'a> {
    fn net(self, pin: Option<PinId>) -> Option<NetId> {
        self.view.board.pin(pin?).net
    }

    /// The path that ends on a net, read backwards
    fn follow(self, end: NetId) -> Path {
        let mut path = Path {
            stages: Vec::new(),
            nets: vec![end],
        };
        let mut at = Some((end, None));
        while let Some((net, from)) = at.take() {
            if path.stages.len() >= STAGES_MAX {
                break;
            }
            let Some(step) = self.step(net, from) else {
                break;
            };
            path.stages.extend(step.stages);
            if let Some((next, part)) = step.next
                && !path.nets.contains(&next)
            {
                path.nets.push(next);
                at = Some((next, part));
            }
        }
        path
    }

    /// The stages whose output is `net`, reached over the part `from`
    fn step(self, net: NetId, from: Option<PartId>) -> Option<Step> {
        let mut drivers = self.drivers(net).into_iter();
        match (drivers.next(), drivers.next()) {
            (Some(driver), None) => match driver {
                Driver::Amplifier(unit) => self.amplifier(&unit, net),
                Driver::SenseAmp(amp) => Some(self.sense_amplifier(amp, net)),
                Driver::Reference(part) => Some(source(StageKind::Reference, part, net)),
                Driver::Regulator(part) => Some(source(StageKind::Regulator, part, net)),
                Driver::Other => None,
            },
            (None, _) => self.passive(net, from),
            _ => None,
        }
    }

    /// The parts that drive a net
    fn drivers(self, net: NetId) -> Vec<Driver<'a>> {
        let b = self.view.board;
        let mut found = Vec::new();
        let mut sources = BTreeSet::new();
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            if !self.view.fitted(part) {
                continue;
            }
            let class = self.classes.get(part);
            if class == PartClass::Opamp {
                let mut units = amp_units(b, part).into_iter();
                let unit = units.find(|u| u.out == Some(pin));
                found.extend(unit.map(Driver::Amplifier));
            } else if let Some(amp) = self.sense_amps.iter().find(|a| a.out == pin) {
                found.push(Driver::SenseAmp(amp));
            } else if self.is_reference(part) && self.is_output(pin) {
                // The force and sense outputs of one reference are one driver
                if sources.insert(part) {
                    found.push(Driver::Reference(part));
                }
            } else if self.tree.made_by(net).is_some_and(|c| c.part == part) {
                if sources.insert(part) {
                    found.push(Driver::Regulator(part));
                }
            } else if class.is_ic()
                && (self.pins.what(pin) == Some(PinUse::AnalogOutput)
                    || self.pins.drive(pin) == Some(Drive::PushPull))
            {
                found.push(Driver::Other);
            }
        }
        // The output of a switching regulator is behind its inductor
        if found.is_empty()
            && let Some(converter) = self.tree.made_by(net)
        {
            found.push(Driver::Regulator(converter.part));
        }
        found
    }

    fn is_reference(self, part: PartId) -> bool {
        self.data.get(&part).is_some_and(|entry| {
            REFERENCE_FIGURES
                .iter()
                .any(|key| entry.data.figures.contains_key(*key))
        })
    }

    fn is_output(self, pin: PinId) -> bool {
        let name = self.view.board.pin(pin).name.to_uppercase();
        self.pins.what(pin) == Some(PinUse::PowerOutput)
            || name.starts_with("OUT")
            || name.starts_with("VOUT")
    }

    /// A follower, a non-inverting or an inverting amplifier with its output on `output`; `None` for any other
    /// feedback
    fn amplifier(self, unit: &AmpUnit, output: NetId) -> Option<Step> {
        let input = self.net(unit.inp)?;
        let inverting = self.net(unit.inn)?;
        let follower = || amplifier_step(unit.part, Vec::new(), (1.0, 1.0), output, input);
        if inverting == output {
            return Some(follower());
        }
        if self.power.is_power_net(inverting) || !self.only_passives(inverting, unit) {
            return None;
        }
        let (mut feedback, mut others) = (Vec::new(), Vec::new());
        for edge in self.conduction.edges_at(inverting) {
            match edge.element {
                Element::Capacitor(_) | Element::Inner | Element::Clamp => {}
                Element::Resistor(Some(ohms)) if ohms >= 0.0 => {
                    let far = edge.far(inverting);
                    if far == output {
                        feedback.push((edge.part, ohms));
                    } else {
                        others.push((edge.part, ohms, far));
                    }
                }
                _ => return None,
            }
        }
        if feedback.is_empty() {
            return None;
        }
        if others.is_empty() || feedback.iter().any(|(_, ohms)| *ohms == 0.0) {
            return Some(follower());
        }
        if others.iter().any(|(_, ohms, _)| *ohms == 0.0) {
            return None;
        }
        let back: f64 = feedback.iter().map(|(_, ohms)| 1.0 / ohms).sum();
        let away: f64 = others.iter().map(|(_, ohms, _)| 1.0 / ohms).sum();
        let noise_gain = 1.0 + away / back;
        let shares = |scale: f64| -> Vec<Weighted> {
            let feedback = feedback.iter().map(|(part, ohms)| (*part, ohms, back));
            let others = others.iter().map(|(part, ohms, _)| (*part, ohms, away));
            feedback
                .chain(others)
                .map(|(part, ohms, all)| Weighted {
                    part,
                    weight: scale / ohms / all,
                })
                .collect()
        };
        let mut signals = others
            .iter()
            .filter(|(_, _, far)| !self.power.is_power_net(*far));
        match (signals.next(), signals.next()) {
            (None, _) => Some(amplifier_step(
                unit.part,
                shares(1.0 - 1.0 / noise_gain),
                (noise_gain, noise_gain),
                output,
                input,
            )),
            (Some((part, ohms, far)), None) if self.is_dc(input) => {
                let gain = 1.0 / ohms / back;
                let mut step =
                    amplifier_step(unit.part, shares(1.0), (gain, noise_gain), output, *far);
                step.next = Some((*far, Some(*part)));
                Some(step)
            }
            _ => None,
        }
    }

    /// Whether nothing but resistors, capacitors and the op-amp itself is on the net of its inverting input
    fn only_passives(self, net: NetId, unit: &AmpUnit) -> bool {
        let b = self.view.board;
        net_pins(b, net).all(|pin| {
            let part = b.pin(pin).part;
            let class = self.classes.get(part);
            Some(pin) == unit.inn
                || !self.view.fitted(part)
                || class.is_resistor()
                || class.is_capacitor()
                || class == PartClass::TestPoint
        })
    }

    /// Whether a net holds a steady level: a rail, a ground, or what resistors make of them
    fn is_dc(self, net: NetId) -> bool {
        if self.power.is_power_net(net) {
            return true;
        }
        if let Some(divider) = self.divider(net) {
            return divider.branches.is_empty() && self.power.is_power_net(divider.top.end);
        }
        let mut series = self
            .conduction
            .edges_at(net)
            .filter(|e| !matches!(e.element, Element::Capacitor(_) | Element::Inner));
        matches!(
            (series.next(), series.next()),
            (Some(e), None)
                if matches!(e.element, Element::Resistor(_)) && self.power.is_power_net(e.far(net))
        )
    }

    fn divider(self, net: NetId) -> Option<Divider> {
        Divider::at(self.view, self.classes, self.values, self.power, net)
    }

    /// A current-sense amplifier with its shunt, where one is found
    fn sense_amplifier(self, amp: &SenseAmp, output: NetId) -> Step {
        let gain = self
            .data
            .get(&amp.part)
            .and_then(|entry| entry.data.figures.get("gain")?.typ);
        let mut stages = vec![Stage {
            kind: StageKind::SenseAmplifier,
            part: Some(amp.part),
            passives: Vec::new(),
            gain,
            noise_gain: gain,
            output,
        }];
        stages.extend(self.shunt(amp));
        Step { stages, next: None }
    }

    /// The shunt between the inputs of a current-sense amplifier, directly or behind a filter resistor on each side
    fn shunt(self, amp: &SenseAmp) -> Option<Stage> {
        let near = |pin: PinId| -> Option<BTreeSet<NetId>> {
            let net = self.net(Some(pin))?;
            let mut nets = BTreeSet::from([net]);
            nets.extend(
                self.conduction
                    .edges_at(net)
                    .filter(|e| matches!(e.element, Element::Resistor(_) | Element::Short))
                    .map(|e| e.far(net)),
            );
            Some(nets)
        };
        let (pos, neg) = (near(amp.pos)?, near(amp.neg)?);
        let mut found: BTreeMap<PartId, NetId> = BTreeMap::new();
        for net in &pos {
            for edge in self.conduction.edges_at(*net) {
                let Element::Resistor(Some(ohms)) = edge.element else {
                    continue;
                };
                if ohms > 0.0 && ohms < SHUNT_OHMS_MAX && neg.contains(&edge.far(*net)) {
                    found.insert(edge.part, *net);
                }
            }
        }
        let output = *found.values().next()?;
        // Several shunts in parallel share the current
        let weight = 1.0 / f64::from(u32::try_from(found.len()).ok()?);
        Some(Stage {
            kind: StageKind::Shunt,
            part: None,
            passives: found
                .into_keys()
                .map(|part| Weighted { part, weight })
                .collect(),
            gain: None,
            noise_gain: None,
            output,
        })
    }

    /// The divider or the one series part that `net` gets its signal through
    fn passive(self, net: NetId, from: Option<PartId>) -> Option<Step> {
        if self.power.is_ground(net) || self.is_fed_from_outside(net) {
            return None;
        }
        let mut series: Vec<&Edge> = Vec::new();
        for edge in self.conduction.edges_at(net) {
            if Some(edge.part) == from {
                continue;
            }
            match edge.element {
                Element::Capacitor(_) | Element::Inner | Element::Clamp | Element::Zener => {}
                Element::Diode | Element::BodyDiode if self.power.is_power_net(edge.far(net)) => {}
                Element::Resistor(_)
                | Element::Inductor
                | Element::Ferrite
                | Element::Short
                | Element::Fuse => series.push(edge),
                _ => return None,
            }
        }
        let resistors = series
            .iter()
            .all(|e| matches!(e.element, Element::Resistor(_)));
        if resistors
            && !self.power.is_power_net(net)
            && let Some(divider) = self.divider(net)
            && let Some(step) = divided(&divider, from)
        {
            return Some(step);
        }
        let [edge] = series.as_slice() else {
            return None;
        };
        let far = edge.far(net);
        if self.power.is_ground(far) {
            return None;
        }
        Some(Step {
            stages: vec![Stage {
                kind: StageKind::Series,
                part: None,
                passives: vec![Weighted {
                    part: edge.part,
                    weight: 0.0,
                }],
                gain: Some(1.0),
                noise_gain: None,
                output: net,
            }],
            next: Some((far, Some(edge.part))),
        })
    }

    /// Whether a connector is on the net: what comes in there is not known
    fn is_fed_from_outside(self, net: NetId) -> bool {
        let b = self.view.board;
        net_pins(b, net).any(|pin| {
            let part = b.pin(pin).part;
            self.view.fitted(part) && self.classes.get(part).is_connector()
        })
    }

    /// The voltage at the converter's end of a reference path, from the first net on it whose voltage is known
    fn volts(self, path: &Path) -> Option<f64> {
        let mut gain = Some(1.0);
        for stage in &path.stages {
            let stated = || {
                let entry = self.data.get(&stage.part?)?;
                entry.data.figures.get("reference_voltage")?.typ
            };
            if let Some(volts) = self.tree.volts(stage.output).or_else(stated) {
                return Some(volts * gain?);
            }
            gain = gain.zip(stage.gain).map(|(a, b)| a * b);
        }
        Some(self.tree.volts(*path.nets.last()?)? * gain?)
            .filter(|volts| volts.is_finite() && *volts > 0.0)
    }

    /// Whether the signal may come from a circuit that the reference feeds: a net on both ways, or a resistor, a
    /// thermistor or a connector that takes the reference elsewhere
    fn ratiometric(self, signal: &Path, reference: &Path) -> bool {
        let b = self.view.board;
        let leaves = |net: NetId| {
            self.is_fed_from_outside(net)
                || net_pins(b, net).any(|pin| {
                    let part = b.pin(pin).part;
                    self.view.fitted(part) && self.classes.get(part).is_thermistor()
                })
                || self.conduction.edges_at(net).any(|edge| {
                    let far = edge.far(net);
                    matches!(edge.element, Element::Resistor(_))
                        && !self.power.is_ground(far)
                        && !reference.nets.contains(&far)
                        && !reference.has(edge.part)
                })
        };
        signal.nets.iter().any(|n| reference.nets.contains(n))
            || reference.nets.iter().any(|n| leaves(*n))
    }
}

fn amplifier_step(
    part: PartId,
    passives: Vec<Weighted>,
    (gain, noise_gain): (f64, f64),
    output: NetId,
    input: NetId,
) -> Step {
    Step {
        stages: vec![Stage {
            kind: StageKind::Amplifier,
            part: Some(part),
            passives,
            gain: Some(gain),
            noise_gain: Some(noise_gain),
            output,
        }],
        next: Some((input, None)),
    }
}

/// The stage that a reference path starts with
fn source(kind: StageKind, part: PartId, output: NetId) -> Step {
    Step {
        stages: vec![Stage {
            kind,
            part: Some(part),
            passives: Vec::new(),
            gain: None,
            noise_gain: None,
            output,
        }],
        next: None,
    }
}

/// The stage of a divider reached over the part `from`; `None` when another resistor moves its tap
fn divided(divider: &Divider, from: Option<PartId>) -> Option<Step> {
    let first = |leg: &Leg| leg.resistors().next().map(|r| r.part);
    let is_from = |leg: &Leg| from.is_some() && first(leg) == from;
    if is_from(&divider.top) || !divider.branches.iter().all(is_from) {
        return None;
    }
    let ratio = divider.ratio();
    let weights = |leg: &Leg| -> Vec<Weighted> {
        let all = leg.ohms();
        leg.elements
            .iter()
            .flat_map(|element| {
                let together = element.ohms();
                element
                    .resistors
                    .iter()
                    .filter(|r| r.ohms > 0.0)
                    .map(move |r| Weighted {
                        part: r.part,
                        // Of parallel resistors each has the share of its current
                        weight: (1.0 - ratio) * (together / all) * (together / r.ohms),
                    })
            })
            .collect()
    };
    let mut passives = weights(&divider.top);
    passives.extend(weights(&divider.bottom));
    let last = divider.top.resistors().last().map(|r| r.part);
    Some(Step {
        stages: vec![Stage {
            kind: StageKind::Divider,
            part: None,
            passives,
            gain: Some(ratio),
            noise_gain: None,
            output: divider.tap,
        }],
        next: Some((divider.top.end, last)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::Feeds;
    use crate::power_states::tests::{Row, board};
    use erc_model::part_data::McuPins;
    use erc_parts::db::BoardParts;

    const P: &str = "passive";
    const PARTS: &str = r#"[docs]
TEST = "Made up for this test"

[[part]]
name = "EXREF"
match = ["EXREF"]

[part.figures]
reference_error = { max = 1e-3, doc = "TEST p. 1" }

[[part]]
name = "EXSENSE"
match = ["EXSENSE"]

[part.figures]
gain = { typ = 50.0, doc = "TEST p. 1" }
"#;

    macro_rules! two {
        ($d:expr, $lib:expr, $value:expr, $a:expr, $b:expr) => {
            ($d, $lib, $value, "", &[("~", P, $a), ("~", P, $b)])
        };
    }

    macro_rules! r {
        ($d:expr, $value:expr, $a:expr, $b:expr) => {
            two!($d, "Device:R", $value, $a, $b)
        };
    }

    macro_rules! op_amp {
        ($d:expr, $p:expr, $n:expr, $out:expr) => {
            (
                $d,
                "Amplifier_Operational:EXOPA",
                "EXOPA",
                "Operational amplifier",
                &[
                    ("+", "input", $p),
                    ("-", "input", $n),
                    ("~", "output", $out),
                    ("V+", "power_in", "+5V"),
                    ("V-", "power_in", "GND"),
                ],
            )
        };
    }

    macro_rules! reference {
        ($out:expr) => {
            (
                "U9",
                "Reference_Voltage:EXREF",
                "EXREF",
                "Voltage reference",
                &[
                    ("VIN", "power_in", "+5V"),
                    ("GND", "power_in", "GND"),
                    ("VOUT", "power_out", $out),
                ],
            )
        };
    }

    macro_rules! adc {
        ($input:expr, $reference:expr) => {
            (
                "U8",
                "Analog_ADC:EXADC",
                "EXADC",
                "Analog to digital converter",
                &[
                    ("AIN0", "input", $input),
                    ("REFP", "input", $reference),
                    ("AVDD", "power_in", "+5V"),
                    ("GND", "power_in", "GND"),
                ],
            )
        };
    }

    /// The chain of `U8` with its stages in words: kind, designator, gain
    fn chain_of(rows: &[Row]) -> (Chain, Vec<String>, Vec<String>) {
        let board = board(rows);
        let view = board.view(None);
        let files = BTreeMap::from([("own.toml".to_owned(), PARTS.to_owned())]);
        let data = BoardParts::of(view, &files);
        assert!(data.errors.is_empty(), "{:?}", data.errors);
        let data = &data.entries;
        let classes = PartClasses::of(&board);
        let values = Values::of(view, &classes);
        let power = Power::of(view, &classes, &values);
        let feeds = Feeds::of(view, &classes, &values, &power);
        let pins = Pins::of(view, &classes, &power, data, &McuPins::default());
        let tree = PowerTree::of(view, &classes, &values, &power, &feeds, &pins, data);
        let conduction = Conduction::with_circuits(view, &classes, &values, &power, &pins, data);
        let pin = |designator: &str, name: &str| {
            let part = board.part_by_designator(designator)?;
            let mut pins = board.part(part).pins.iter().copied();
            pins.find(|p| board.pin(*p).name == name)
        };
        let sense_amps: Vec<SenseAmp> = board
            .part_by_designator("U7")
            .map(|part| SenseAmp {
                part,
                pos: pin("U7", "IN+").unwrap(),
                neg: pin("U7", "IN-").unwrap(),
                out: pin("U7", "OUT").unwrap(),
            })
            .into_iter()
            .collect();
        let reference = pin("U8", "REFP").unwrap();
        let sink = Sink {
            pin: pin("U8", "AIN0").unwrap(),
            reference,
            reference_net: board.pin(reference).net.unwrap(),
        };
        let circuit = Circuit {
            view,
            classes: &classes,
            values: &values,
            power: &power,
            pins: &pins,
            tree: &tree,
            conduction: &conduction,
            data,
            sense_amps: &sense_amps,
        };
        let chain = chains(circuit, &[sink]).remove(0);
        let words = |path: &Path| -> Vec<String> {
            path.stages
                .iter()
                .map(|s| {
                    let parts: Vec<&str> = s
                        .parts()
                        .map(|p| board.part(p).designator.as_str())
                        .collect();
                    let gain = s.gain.map_or("?".to_owned(), |g| format!("{g:.2}"));
                    format!("{:?} {} {gain}", s.kind, parts.join("+"))
                })
                .collect()
        };
        let (signal, reference) = (words(&chain.signal), words(&chain.reference));
        (chain, signal, reference)
    }

    fn close(a: Option<f64>, b: f64) {
        let a = a.unwrap();
        assert!((a - b).abs() < 1e-6 * b.abs(), "{a} is not {b}");
    }

    #[test]
    fn a_divider_an_amplifier_and_a_filter() {
        // /IN over 3 is amplified by 11 and filtered; the reference is buffered
        let (chain, signal, reference) = chain_of(&[
            two!("J1", "Connector:Conn_01x02", "Input", "/IN", "GND"),
            r!("R1", "20k", "/IN", "/TAP"),
            r!("R2", "10k", "/TAP", "GND"),
            op_amp!("U1", "/TAP", "/FB", "/OUT"),
            r!("R3", "100k", "/OUT", "/FB"),
            r!("R4", "10k", "/FB", "GND"),
            r!("R5", "100", "/OUT", "/AIN"),
            two!("C1", "Device:C", "10n", "/AIN", "GND"),
            reference!("+2V5"),
            op_amp!("U2", "+2V5", "/BUF", "/BUF"),
            adc!("/AIN", "/BUF"),
        ]);
        assert_eq!(
            signal,
            [
                "Series R5 1.00",
                "Amplifier U1+R3+R4 11.00",
                "Divider R1+R2 0.33"
            ]
        );
        assert_eq!(reference, ["Amplifier U2 1.00", "Reference U9 ?"]);
        close(chain.full_scale, 2.5);
        assert!(!chain.ratiometric);
        // 1 mV at the input of U1 is 11 mV at the converter, at the input of U2 1 mV of the reference
        close(chain.share_of_volts(Way::Signal, 1, 1e-3), 0.0044);
        close(chain.share_of_volts(Way::Reference, 0, 1e-3), 0.0004);
        // Of 1 % in R3 or R4 10 of 11 parts arrive, of 1 % in R1 or R2 two of three
        for (stage, weight) in [(1, 10.0 / 11.0), (2, 2.0 / 3.0)] {
            for passive in &chain.signal.stages[stage].passives {
                close(Some(passive.weight), weight);
            }
        }
    }

    #[test]
    fn an_inverting_stage_on_a_bias() {
        let (chain, signal, _) = chain_of(&[
            two!("J1", "Connector:Conn_01x02", "Input", "/IN", "GND"),
            op_amp!("U1", "/BIAS", "/FB", "/AIN"),
            r!("R1", "10k", "/IN", "/FB"),
            r!("R2", "50k", "/FB", "/AIN"),
            r!("R3", "10k", "+5V", "/BIAS"),
            r!("R4", "10k", "/BIAS", "GND"),
            reference!("+2V5"),
            adc!("/AIN", "+2V5"),
        ]);
        assert_eq!(signal, ["Amplifier U1+R2+R1 5.00"]);
        // The offset is amplified by 6, the signal by 5
        close(chain.share_of_volts(Way::Signal, 0, 1e-3), 0.0024);
    }

    #[test]
    fn a_shunt_behind_filter_resistors() {
        let (_, signal, _) = chain_of(&[
            r!("R1", "10m", "+5V", "/LOAD"),
            r!("R2", "10", "+5V", "/P"),
            r!("R3", "10", "/LOAD", "/N"),
            (
                "U7",
                "Amplifier_Current:EXSENSE",
                "EXSENSE",
                "Current-sense amplifier",
                &[
                    ("IN+", "input", "/P"),
                    ("IN-", "input", "/N"),
                    ("OUT", "output", "/AIN"),
                    ("VS", "power_in", "+5V"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            reference!("+2V5"),
            adc!("/AIN", "+2V5"),
        ]);
        assert_eq!(signal, ["SenseAmplifier U7 50.00", "Shunt R1 ?"]);
    }

    #[test]
    fn circuits_that_are_not_read() {
        // A difference amplifier, an integrator, and a feedback resistor without a value
        let circuits: [[Row; 4]; 3] = [
            [
                r!("R1", "10k", "/A", "/FB"),
                r!("R2", "10k", "/FB", "/AIN"),
                r!("R3", "10k", "/B", "/P"),
                r!("R4", "10k", "/P", "/C"),
            ],
            [
                r!("R1", "10k", "/A", "/FB"),
                two!("C2", "Device:C", "10n", "/FB", "/AIN"),
                r!("R3", "10k", "+5V", "/P"),
                r!("R4", "10k", "/P", "GND"),
            ],
            [
                r!("R1", "10k", "GND", "/FB"),
                r!("R2", "R", "/FB", "/AIN"),
                r!("R3", "10k", "/B", "/P"),
                r!("R4", "10k", "/P", "GND"),
            ],
        ];
        let parts: [Row; 3] = [
            op_amp!("U1", "/P", "/FB", "/AIN"),
            reference!("+2V5"),
            adc!("/AIN", "+2V5"),
        ];
        for rows in circuits {
            let mut all = parts.to_vec();
            all.extend(rows);
            let (_, signal, _) = chain_of(&all);
            assert_eq!(signal, Vec::<String>::new());
        }
    }

    #[test]
    fn a_bridge_on_the_reference_is_ratiometric() {
        let (chain, signal, _) = chain_of(&[
            r!("R1", "10k", "+2V5", "/AIN"),
            two!("TH1", "Device:Thermistor_NTC", "10k", "/AIN", "GND"),
            reference!("+2V5"),
            adc!("/AIN", "+2V5"),
        ]);
        assert!(chain.ratiometric, "{signal:?}");
    }
}
