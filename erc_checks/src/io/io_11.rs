//! `IO-11` MOSFET gate without a pull

use super::net_pulls;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::net_pins;
use erc_model::class::Channel;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};

pub struct Io11;

static META: CheckMeta = CheckMeta {
    id: "IO-11",
    category: "IO",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::Values],
    overlaps: &[],
    params: &[],
};

/// The nets of a part's pins named one of `names`
fn named_nets(cx: &Ctx, part: PartId, names: &[&str]) -> Vec<NetId> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .map(|p| b.pin(*p))
        .filter(|p| names.iter().any(|n| p.name.eq_ignore_ascii_case(n)))
        .filter_map(|p| p.net)
        .collect()
}

/// The power nets a FET's source sits at: the source net itself when it is one, else the rails and grounds one
/// fitted MOSFET's channel away from it. Such a source (the common node of back-to-back switches) follows the body
/// diodes from those rails, so it sits at most at the highest of them. The source of a P-channel switch in a signal
/// line sits at most at the rails of the line's pull-ups on both sides: the body diode lifts it towards the drain's.
fn source_levels(cx: &Ctx, fet: PartId, source: NetId, channel: Option<Channel>) -> Vec<NetId> {
    let mut out = channel_rails(cx, source);
    if out.is_empty() && channel == Some(Channel::P) {
        out = pull_up_rails(cx, source);
        if !out.is_empty() {
            for drain in named_nets(cx, fet, &["D", "DRAIN"]) {
                out.extend(pull_up_rails(cx, drain));
            }
        }
        out.sort();
        out.dedup();
    }
    out
}

/// The rails that the pull-ups of a net go to, themselves or through a transistor
fn pull_up_rails(cx: &Ctx, net: NetId) -> Vec<NetId> {
    let pulls = net_pulls(cx, net);
    pulls
        .up
        .iter()
        .chain(&pulls.switched)
        .flat_map(|r| channel_rails(cx, r.to))
        .collect()
}

/// The net itself when it is a power net, else the power nets one fitted MOSFET's channel away from it
fn channel_rails(cx: &Ctx, net: NetId) -> Vec<NetId> {
    let b = cx.board();
    let power = cx.power();
    if power.is_power_net(net) {
        return vec![net];
    }
    let mut out: Vec<NetId> = net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_mosfet())
        .flat_map(|part| named_nets(cx, part, &["S", "SOURCE", "D", "DRAIN"]))
        .filter(|n| *n != net && power.is_power_net(*n))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The lowest voltage a power net sits at: the bottom of its declared range, else its voltage
fn volts_min(cx: &Ctx, net: NetId) -> Option<f64> {
    match cx.power().rails.get(&net).and_then(|r| r.range.as_ref()) {
        Some(range) => Some(range.value.0),
        None => cx.power().volts(net),
    }
}

/// The highest voltage a power net sits at: the top of its declared range, else its voltage
fn volts_max(cx: &Ctx, net: NetId) -> Option<f64> {
    match cx.power().rails.get(&net).and_then(|r| r.range.as_ref()) {
        Some(range) => Some(range.value.1),
        None => cx.power().volts(net),
    }
}

/// Whether a voltage is known to sit at or below another
fn below(low: Option<f64>, high: Option<f64>) -> bool {
    matches!((low, high), (Some(l), Some(h)) if l <= h + 1e-6)
}

/// Whether a pull to `to` turns a FET of this channel on with its driver high-Z: for N-channel a rail above every
/// level its source sits at, for P-channel ground with the source on rails
fn fully_on(cx: &Ctx, channel: Option<Channel>, levels: &[NetId], to: NetId) -> bool {
    let power = cx.power();
    !levels.is_empty()
        && levels.iter().all(|x| match channel {
            Some(Channel::N) => {
                let above = matches!((volts_max(cx, *x), volts_min(cx, to)), (Some(s), Some(g)) if g > s + 1e-6);
                power.is_rail(to) && (power.is_ground(*x) || above)
            }
            Some(Channel::P) => power.is_ground(to) && power.is_rail(*x),
            None => false,
        })
}

impl Check for Io11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted MOSFET with pins named G, S, D (LIB-3): the gate net and the nets one series resistor away
    /// need a fitted resistor to the source net or to the off level (for N-channel a power net at or below the
    /// [`source_levels`], for P-channel a rail at or above them), unless a push-pull output of an IC that is no
    /// MCU (a gate driver, a logic gate) drives them: an MCU GPIO, a connector or an open-drain output is high-Z
    /// at times. A gate pulled to the on level ([`fully_on`]) does not float: it is on by default, a suggestion to
    /// confirm for a P-channel supply switch, a warning for an N-channel one, whose load then runs from power-up
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for fet in cx.view().fitted_components() {
            let class = cx.classes().get(fet);
            if !class.is_mosfet() {
                continue;
            }
            let gates = named_nets(cx, fet, &["G", "GATE"]);
            let sources = named_nets(cx, fet, &["S", "SOURCE"]);
            let ([gate], [source, ..]) = (gates.as_slice(), sources.as_slice()) else {
                continue;
            };
            let (gate, source) = (*gate, *source);
            if gate == source || power.is_power_net(gate) {
                continue;
            }
            let mut group = vec![gate];
            group.extend(
                series_neighbours(cx.view(), cx.classes(), power, gate)
                    .into_iter()
                    .map(|(_, n)| n),
            );
            let channel = match class {
                PartClass::Mosfet { channel } => channel,
                _ => None,
            };
            let levels = source_levels(cx, fet, source, channel);
            let off = |to: NetId| {
                to == source
                    || (!levels.is_empty()
                        && levels.iter().all(|x| match channel {
                            Some(Channel::N) => {
                                power.is_power_net(to)
                                    && (super::same_level(cx, to, *x)
                                        || below(volts_max(cx, to), volts_min(cx, *x)))
                            }
                            Some(Channel::P) => {
                                power.is_rail(to)
                                    && (super::same_level(cx, to, *x)
                                        || below(volts_max(cx, *x), volts_min(cx, to)))
                            }
                            None => false,
                        }))
            };
            let mut pulls_on: Vec<PartId> = Vec::new();
            let mut pulled_off = false;
            let mut held_on = false;
            for net in &group {
                let p = net_pulls(cx, *net);
                for r in p.up.iter().chain(&p.down) {
                    if off(r.to) {
                        pulled_off = true;
                    } else {
                        held_on |= fully_on(cx, channel, &levels, r.to);
                        pulls_on.push(r.part);
                    }
                }
                // A resistor straight from the gate group to the source net when the source is no rail
                for pin in net_pins(b, *net) {
                    let r = b.pin(pin).part;
                    if cx.fitted(r)
                        && cx.classes().get(r).is_resistor()
                        && b.part(r).pins.len() == 2
                        && b.part(r)
                            .pins
                            .iter()
                            .any(|q| *q != pin && b.pin(*q).net == Some(source))
                    {
                        pulled_off = true;
                    }
                }
            }
            if pulled_off {
                continue;
            }
            let push_pull: Vec<PinId> = group
                .iter()
                .flat_map(|n| net_pins(b, *n))
                .filter(|p| {
                    let pin = b.pin(*p);
                    let c = cx.classes().get(pin.part);
                    cx.fitted(pin.part)
                        && pin.part != fet
                        && pin.etype.get() == Some(&EcadPinType::Output)
                        && c.is_ic()
                        && !c.is_programmable()
                })
                .collect();
            if !push_pull.is_empty() {
                continue;
            }
            let gate_pin: Vec<PinId> = b
                .part(fet)
                .pins
                .iter()
                .copied()
                .filter(|p| b.pin(*p).net == Some(gate))
                .collect();
            let named = pulls_on.clone();
            let finding = cx
                .finding(&META)
                .part(fet)
                .net(gate)
                .related_pins(gate_pin.iter().copied())
                .related_parts(named);
            if held_on {
                let severity = if channel == Some(Channel::P) {
                    Severity::Suggestion
                } else {
                    Severity::Warning
                };
                out.push(
                    finding
                        .severity(severity)
                        .message(format!(
                            "{} gate {} on {} is held on by {}: it conducts while its driver is in reset, high-Z or unpowered",
                            b.part(fet).designator,
                            pin_list(cx, &gate_pin),
                            b.net(gate).name,
                            designators(cx, pulls_on)
                        ))
                        .fix("confirm that on is the wanted default, or pull the gate to its source")
                        .build(),
                );
                continue;
            }
            let how = if pulls_on.is_empty() {
                "no resistor to its source".to_string()
            } else {
                format!(
                    "only {} towards on, no resistor to its source",
                    designators(cx, pulls_on)
                )
            };
            out.push(
                finding
                    .message(format!(
                        "{} gate {} on {}: {how}; it floats while its driver is in reset, high-Z or unpowered",
                        b.part(fet).designator,
                        pin_list(cx, &gate_pin),
                        b.net(gate).name
                    ))
                    .fix("10-100 kΩ from gate to source (a pull-down for N-channel, a pull-up to the source rail for P-channel)")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Io11));

#[cfg(test)]
mod tests {
    #[test]
    fn gates_without_pulls() {
        let found = crate::testing::fingerprints(&super::Io11, "io-11_gate_pulls");
        assert_eq!(
            found,
            [
                "IO-11:net /GATE1|part Q1",
                "IO-11:net /GATE6|part Q6",
                "IO-11:net /GATE7|part Q7"
            ],
            "{found:?}"
        );
    }

    /// Q7's R6 holds the P-channel switch on: a default to confirm. Q1 and Q6 have no pull to a level that counts.
    #[test]
    fn a_gate_held_on_is_a_suggestion() {
        let report = crate::testing::report_with(
            &super::Io11,
            "io-11_gate_pulls",
            &crate::RunOptions::default(),
        );
        let mut found: Vec<(String, crate::meta::Severity)> = report
            .findings
            .iter()
            .map(|f| (f.message.chars().take(2).collect(), f.severity()))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                ("Q1".to_owned(), crate::meta::Severity::Error),
                ("Q6".to_owned(), crate::meta::Severity::Error),
                ("Q7".to_owned(), crate::meta::Severity::Suggestion)
            ]
        );
    }

    /// R16 holds the N-channel low-side switch Q8 on, so its load runs before any firmware does
    #[test]
    fn a_low_side_switch_held_on_is_a_warning() {
        let report = crate::testing::report_with(
            &super::Io11,
            "io-11_line_switches",
            &crate::RunOptions::default(),
        );
        let warnings: Vec<&str> = report
            .findings
            .iter()
            .filter(|f| f.severity() == crate::meta::Severity::Warning)
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(warnings, ["IO-11:net /GATE_G|part Q8"]);
    }

    /// Quiet: Q1 and Q4 switch signal lines pulled up to 5 V at most (Q4's pull-up is itself switched), and their
    /// gates are pulled to 5 V. Q2's gate is pulled below its line; Q3 is N-channel, its pull is towards on. The
    /// lines of Q6 and Q7 are pulled up to 3.3 V at the source and to 5 V at the drain: only Q7's gate is at 5 V.
    /// Q8 is a low-side switch held on.
    #[test]
    fn switches_in_signal_lines() {
        let found = crate::testing::fingerprints(&super::Io11, "io-11_line_switches");
        assert_eq!(
            found,
            [
                "IO-11:net /GATE_B|part Q2",
                "IO-11:net /GATE_C|part Q3",
                "IO-11:net /GATE_E|part Q6",
                "IO-11:net /GATE_G|part Q8"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn gates_pulled_to_the_source_side_rail() {
        let found = crate::testing::fingerprints(&super::Io11, "io-11_pulled_off");
        assert_eq!(
            found,
            [
                "IO-11:net /GATE_B|part Q5",
                "IO-11:net /GATE_B|part Q6",
                "IO-11:net /GATE_C|part Q7",
                "IO-11:net /GATE_D|part Q8"
            ],
            "{found:?}"
        );
    }
}
