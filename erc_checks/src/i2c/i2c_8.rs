//! `I2C-8` Pull-up too weak for the bus speed

use super::i2c_capacitance::{
    BUS_SPEED, CABLE_CAPACITANCE, LOW_MAX, Mode, Network, PIN_CAPACITANCE, TRACE_CAPACITANCE,
    assumed, breakdown, mode, networks, picofarads,
};
use super::{lines, names, ohms, shown};
use crate::io::net_pulls;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::graph::part_on_net;
use erc_analysis::i2c::{BusIdx, I2cBus, PullUp, rail_goes_nowhere};
use erc_analysis::i2c_capacitance::{LineCapacitance, SegmentCapacitance};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Unit};
use std::collections::BTreeSet;

pub struct I2c8;

static META: CheckMeta = CheckMeta {
    id: "I2C-8",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &["I2C-9"],
    params: &[
        BUS_SPEED,
        PIN_CAPACITANCE,
        TRACE_CAPACITANCE,
        CABLE_CAPACITANCE,
    ],
};

/// The 30 % to 70 % rise time of an RC edge in units of RC: ln(0.7 / 0.3)
const RISE_PER_RC: f64 = 0.8473;

/// A line with what decides its rise time
struct LineRise {
    name: &'static str,
    /// Every pull-up on the line
    pull_ups: BTreeSet<PartId>,
    /// Their resistance in parallel
    ohms: f64,
    capacitance: LineCapacitance,
}

impl LineRise {
    fn rise_time(&self) -> f64 {
        RISE_PER_RC * self.ohms * self.capacitance.total()
    }
}

/// The pull-ups of a direct segment, or of every segment that pass transistors join, against its capacitance
struct Pulled {
    buses: BTreeSet<BusIdx>,
    pairs: Vec<(BusIdx, PullUp)>,
    /// SCL and SDA
    lines: [LineRise; 2],
}

impl Pulled {
    /// `None` without a pull-up pair, with a pair that goes nowhere or to a ground, and with a pull-up whose value
    /// does not read: other checks' findings
    fn of(cx: &Ctx, buses: BTreeSet<BusIdx>, capacitance: SegmentCapacitance) -> Option<Self> {
        let pairs = cx.i2c().pull_ups(&buses);
        let dead = |pu: &PullUp| {
            cx.power().is_ground(pu.rail) || rail_goes_nowhere(cx.board(), cx.classes(), pu)
        };
        if pairs.is_empty() || pairs.iter().any(|(_, pu)| dead(pu)) {
            return None;
        }
        let scl = pull_ups(cx, &buses, |b| b.scl, |pu| pu.scl);
        let sda = pull_ups(cx, &buses, |b| b.sda, |pu| pu.sda);
        Some(Self {
            lines: [
                LineRise {
                    name: "SCL",
                    ohms: parallel(cx, &scl)?,
                    pull_ups: scl,
                    capacitance: capacitance.scl,
                },
                LineRise {
                    name: "SDA",
                    ohms: parallel(cx, &sda)?,
                    pull_ups: sda,
                    capacitance: capacitance.sda,
                },
            ],
            buses,
            pairs,
        })
    }

    /// The lines that rise too slowly for `mode`
    fn slow(&self, mode: &Mode) -> Vec<&LineRise> {
        self.lines
            .iter()
            .filter(|l| l.rise_time() > mode.rise_max)
            .collect()
    }

    /// The voltage of the highest rail the pairs pull to; `None` when one is not known
    fn volts(&self, cx: &Ctx) -> Option<f64> {
        self.pairs
            .iter()
            .map(|(_, pu)| cx.power_tree().volts(pu.rail))
            .try_fold(0.0, |most: f64, v| Some(most.max(v?)))
    }

    /// The current in amperes that a device sinks for these pull-ups when it holds the line `line` low
    fn current(&self, cx: &Ctx, line: usize) -> Option<f64> {
        Some((self.volts(cx)? - LOW_MAX).max(0.0) / self.lines[line].ohms)
    }
}

/// The least resistance of a line's pull-ups in parallel that every device still pulls low
enum Least {
    Ohms(f64),
    /// The pull-ups on the other side of the pass transistors take all the current a device can sink
    NoCurrentLeft,
    /// The voltage of a rail, or what is behind the pass transistors, is not known
    Unknown,
}

impl Least {
    /// For the pull-ups of `pulled` in `mode`, with the pull-ups `others` behind pass transistors, whose current the
    /// same device sinks
    fn of(cx: &Ctx, pulled: &Pulled, others: &[&Pulled], mode: &Mode) -> Self {
        let taken = |line: usize| {
            others
                .iter()
                .map(|o| o.current(cx, line))
                .sum::<Option<f64>>()
        };
        let (Some(volts), Some(scl), Some(sda)) = (pulled.volts(cx), taken(0), taken(1)) else {
            return Self::Unknown;
        };
        let left = mode.sink - scl.max(sda);
        if left > 0.0 {
            Self::Ohms((volts - LOW_MAX).max(0.0) / left)
        } else {
            Self::NoCurrentLeft
        }
    }
}

impl Check for I2c8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Direct segments (buses joined by ties) with a line that all its pull-ups in parallel raise too slowly for
    /// `i2c.bus_speed`. Pass transistors join the segments on their sides while a line is low, so where no segment is
    /// slow alone, all their pull-ups are held against all their capacitance. That finds a side without pull-ups,
    /// whose capacitance the other side's have to charge.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mode = mode(cx, &META);
        networks(cx, &META)
            .iter()
            .flat_map(|n| on_network(cx, n, &mode))
            .collect()
    }
}

/// Whether nothing on a segment pulls its lines up
fn without_pull_ups(cx: &Ctx, segment: &BTreeSet<BusIdx>) -> bool {
    cx.i2c().pull_ups(segment).is_empty()
        && pull_ups(cx, segment, |b| b.scl, |pu| pu.scl).is_empty()
        && pull_ups(cx, segment, |b| b.sda, |pu| pu.sda).is_empty()
}

/// The findings on the segments of a network, or the one on all of them together
fn on_network(cx: &Ctx, network: &Network, mode: &Mode) -> Vec<Finding> {
    let mut sides = Vec::new();
    // The capacitance of the sides without pull-ups on SCL and SDA: the others' have to charge it too
    let mut bare = [0.0; 2];
    // A side with pull-ups that do not read
    let mut unread = false;
    for s in &network.sides {
        match Pulled::of(cx, s.segment.clone(), s.capacitance.clone()) {
            Some(pulled) => sides.push(pulled),
            None if without_pull_ups(cx, s.segment) => {
                bare[0] += s.capacitance.scl.total();
                bare[1] += s.capacitance.sda.total();
            }
            None => unread = true,
        }
    }
    let alone: Vec<Finding> = sides
        .iter()
        .enumerate()
        .filter(|(_, side)| !side.slow(mode).is_empty())
        .map(|(at, side)| {
            let others: Vec<&Pulled> = sides
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != at)
                .map(|(_, o)| o)
                .collect();
            let least = if unread {
                Least::Unknown
            } else {
                Least::of(cx, side, &others, mode)
            };
            finding(cx, side, &BTreeSet::new(), bare, &least, mode)
        })
        .collect();
    if !alone.is_empty() || network.sides.len() < 2 {
        return alone;
    }
    network
        .capacitance()
        .and_then(|c| Pulled::of(cx, network.buses(), c))
        .filter(|all| !all.slow(mode).is_empty())
        .map(|all| {
            let least = Least::of(cx, &all, &[], mode);
            finding(cx, &all, &network.through, [0.0; 2], &least, mode)
        })
        .into_iter()
        .collect()
}

/// The finding on the slow lines of `pulled`. Its subjects are the pulled-up buses and the slow lines' pull-ups:
/// `I2C-9`'s on the same pull-ups, which then folds into this one. `through` are the pass transistors when it is on
/// all segments they join. `bare` is the capacitance on SCL and SDA of the segments without pull-ups that they join to
/// `pulled` when it is slow alone: the fix has to count it.
fn finding(
    cx: &Ctx,
    pulled: &Pulled,
    through: &BTreeSet<PartId>,
    bare: [f64; 2],
    least: &Least,
    mode: &Mode,
) -> Finding {
    let i2c = cx.i2c();
    let slow = pulled.slow(mode);
    let resistors: BTreeSet<PartId> = slow
        .iter()
        .flat_map(|l| l.pull_ups.iter().copied())
        .collect();
    let edges: Vec<String> = slow
        .iter()
        .map(|l| {
            format!(
                "{} rises in {} at {}",
                l.name,
                nanoseconds(l.rise_time()),
                picofarads(l.capacitance.total())
            )
        })
        .collect();
    let joined = if through.is_empty() {
        String::new()
    } else {
        format!(
            ", joined while a line is low by the pass transistors of {}",
            designators(cx, through.iter().copied())
        )
    };
    let mut f = cx
        .finding(&META)
        .nets(pulled.pairs.iter().flat_map(|(i, _)| lines(&i2c.buses[*i])))
        .parts(resistors.iter().copied())
        .related_nets(pulled.buses.iter().flat_map(|i| lines(&i2c.buses[*i])))
        .related_parts(through.iter().copied())
        .message(format!(
            "I2C bus {}{joined}: pull-ups {} too weak for {}: an estimated {}, {} allowed",
            names(cx, &pulled.buses),
            designators(cx, resistors.iter().copied()),
            mode.speed,
            edges.join(" and "),
            nanoseconds(mode.rise_max)
        ));
    for r in &resistors {
        let v = ohms(cx, *r);
        if let Some(src) = &v.source {
            f = f.fact(&cx.board().part(*r).designator, shown(&v), src.clone());
        }
    }
    for l in &slow {
        f = f
            .related_parts(l.capacitance.capacitors.iter().copied())
            .fact(
                format!("{} capacitance", l.name),
                breakdown(cx, &l.capacitance),
                assumed(),
            );
    }
    let most = bare[0].max(bare[1]);
    if most > 0.0 {
        f = f.fact(
            "capacitance without pull-ups behind the pass transistors",
            picofarads(most),
            assumed(),
        );
    }
    // The line with the most capacitance sets the pull-up both lines should have
    let farads = pulled
        .lines
        .iter()
        .zip(bare)
        .map(|(l, bare)| (l.ohms, l.capacitance.total() + bare))
        .filter(|(ohms, farads)| RISE_PER_RC * ohms * farads > mode.rise_max)
        .map(|(_, farads)| farads)
        .fold(0.0, f64::max);
    f.fact(
        BUS_SPEED.name,
        mode.speed,
        cx.param_source(&META, BUS_SPEED.name),
    )
    .fix(advice(mode.rise_max / (RISE_PER_RC * farads), least, mode))
    .build()
}

/// What to change when a line needs at most `most` ohms: never a pull-up below the least one that every device still
/// pulls low
fn advice(most: f64, least: &Least, mode: &Mode) -> String {
    const OTHERWISE: &str = "a slower bus, or a buffer that splits the capacitance (TI SLVA689)";
    let sink = format_si(mode.sink, Unit::Ampere);
    let at_most = format_si(most.floor(), Unit::Ohm);
    match least {
        Least::Ohms(least) if least.ceil() <= most.floor() => format!(
            "pull-ups of {} to {at_most} per line in parallel, {OTHERWISE}",
            format_si(least.ceil(), Unit::Ohm)
        ),
        Least::Ohms(least) => format!(
            "{OTHERWISE}. No pull-up will do: the edge needs at most {at_most} per line, and a device that sinks {sink} pulls no less than {} low (UM10204, 7.1)",
            format_si(least.ceil(), Unit::Ohm)
        ),
        Least::NoCurrentLeft => format!(
            "{OTHERWISE}. No stronger pull-up will do: those behind the pass transistors already take the {sink} a device sinks (UM10204, 7.1)"
        ),
        Least::Unknown => format!(
            "pull-ups of at most {at_most} per line in parallel, {OTHERWISE}. How low they may go is not known without the rail voltage and the value of every pull-up, also behind pass transistors: a device sinks {sink} (UM10204, 7.1)"
        ),
    }
}

/// The pull-ups of one line of a segment: its buses' pairs, their redundant pull-ups, and any other resistor from the
/// line to a rail or to an output that switches it
fn pull_ups(
    cx: &Ctx,
    segment: &BTreeSet<BusIdx>,
    line: impl Fn(&I2cBus) -> NetId,
    of_pair: impl Fn(&PullUp) -> PartId,
) -> BTreeSet<PartId> {
    let mut out = BTreeSet::new();
    for i in segment {
        let bus = &cx.i2c().buses[*i];
        let net = line(bus);
        out.extend(bus.pull_up.as_ref().map(&of_pair));
        out.extend(
            bus.redundant_pull_ups
                .iter()
                .copied()
                .filter(|r| part_on_net(cx.board(), *r, net)),
        );
        let pulls = net_pulls(cx, net);
        out.extend(pulls.up.iter().chain(&pulls.switched).map(|p| p.part));
    }
    out
}

/// Resistors in parallel; `None` when one's value does not read
fn parallel(cx: &Ctx, resistors: &BTreeSet<PartId>) -> Option<f64> {
    let siemens: f64 = resistors
        .iter()
        .map(|r| ohms(cx, *r).value.map(|v| 1.0 / v))
        .sum::<Option<f64>>()?;
    Some(1.0 / siemens)
}

/// `424 ns`
fn nanoseconds(seconds: f64) -> String {
    format!("{:.0} ns", seconds * 1e9)
}

inventory::submit!(Registered(&I2c8));

#[cfg(test)]
mod tests {
    use super::{Least, Mode, advice};
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};
    use crate::{Confidence, Finding, RunOptions};

    const CASE: &str = "i2c-8_weak_pull_ups";

    /// The finding on the bus `name` and whatever is joined to it
    fn on(name: &str) -> Finding {
        let report = report_with(&super::I2c8, CASE, &with_project(CASE));
        let start = format!("I2C bus {name}");
        report
            .findings
            .into_iter()
            .find(|f| f.message.starts_with(&start))
            .expect("a finding on the bus")
    }

    #[test]
    fn too_weak_at_400_khz() {
        // The project file sets 400k. /I2C1: 10 kΩ and 5 pins (50 pF), 424 ns. /I2C2: 2.2 kΩ and 5 pins, 93 ns.
        // /I2C3: 10 kΩ and 2 pins, 169 ns. /I2C4: 22 kΩ and 2 pins, 373 ns. /I2C5: 10 kΩ and 50 pF with /I2C6 behind
        // Q1 and Q2, which has no pull-ups, 424 ns. /I2C7 and /I2C8 on Q3 and Q4 have 10 kΩ each, 254 and 169 ns.
        // /I2C9: 2.2 kΩ and 380 pF, 708 ns. /I2C10: 10 kΩ and 40 pF, 339 ns, with 20 pF on /I2C11 behind Q5 and Q6
        assert_eq!(
            fingerprints(&super::I2c8, CASE),
            [
                "I2C-8:net /SCL10|net /SDA10|part R17|part R18",
                "I2C-8:net /SCL1|net /SDA1|part R1|part R2",
                "I2C-8:net /SCL4|net /SDA4|part R7|part R8",
                "I2C-8:net /SCL5|net /SDA5|part R10|part R9",
                "I2C-8:net /SCL9|net /SDA9|part R15|part R16"
            ]
        );
        let report = report_with(&super::I2c8, CASE, &with_project(CASE));
        for f in &report.findings {
            assert_eq!(f.confidence, Confidence::Estimate, "{}", f.message);
        }
        let message = on("/I2C1:").message;
        assert!(
            message.contains("SCL rises in 424 ns at 50 pF") && message.contains("300 ns allowed"),
            "{message}"
        );
    }

    #[test]
    fn capacitance_behind_pass_transistors() {
        let found = on("/I2C5");
        assert!(
            found.message.contains("pass transistors of Q1 and Q2")
                && found.message.contains("SCL rises in 424 ns at 50 pF"),
            "{}",
            found.message
        );
    }

    /// The pull-ups of /I2C10 are slow without /I2C11, and charge it too: 60 pF need 5901 Ω, 40 pF alone 8851 Ω
    #[test]
    fn the_fix_counts_a_side_without_pull_ups() {
        let found = on("/I2C10");
        assert!(
            found.message.contains("339 ns at 40 pF"),
            "{}",
            found.message
        );
        let fix = found.fix.expect("the finding has a fix");
        assert!(fix.contains("to 5.901 kΩ"), "{fix}");
    }

    #[test]
    fn no_pull_up_that_a_device_cannot_pull_low() {
        // 3.3 V: 2.9 V over 3 mA is 967 Ω. /I2C1 needs at most 7081 Ω, /I2C9 at most 931 Ω
        let fix = on("/I2C1:").fix.expect("the finding has a fix");
        assert!(fix.starts_with("pull-ups of 967 Ω to 7.081 kΩ"), "{fix}");
        let fix = on("/I2C9").fix.expect("the finding has a fix");
        assert!(
            fix.starts_with("a slower bus") && fix.contains("at most 931 Ω"),
            "{fix}"
        );
    }

    #[test]
    fn the_least_pull_up_needs_the_rail_voltage() {
        let mode = Mode {
            speed: "400 kHz",
            rise_max: 300e-9,
            capacitance_max: 400e-12,
            sink: 3e-3,
        };
        let text = advice(1000.0, &Least::Unknown, &mode);
        assert!(
            text.contains("at most 1 kΩ") && text.contains("not known"),
            "{text}"
        );
        let text = advice(1000.0, &Least::NoCurrentLeft, &mode);
        assert!(!text.contains("at most"), "{text}");
    }

    #[test]
    fn standard_mode_by_default() {
        assert!(fingerprints_with(&super::I2c8, CASE, &RunOptions::default()).is_empty());
    }
}
