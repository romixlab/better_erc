//! `RATE-5` Heat in a MOSFET that carries a stated current

use super::rate_11_supply::part_number;
use crate::drv::drv_gate::{GateDrive, SAME_VOLTS, gate_drives};
use crate::finding::FindingBuilder;
use crate::losses::{
    Stated, about, assumed, datasheet, hottest_ambient, net_current, switched_current,
};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::{NetId, PartId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rate5;

static META: CheckMeta = CheckMeta {
    id: "RATE-5",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "ambient",
            default: 25.0,
            unit: "°C",
            doc: "the ambient temperature when the project file states none",
            choices: &[],
        },
        Param {
            name: "hot_ohms",
            default: 1.5,
            unit: "",
            doc: "the on-resistance of a MOSFET with a hot junction over the one at 25 °C",
            choices: &[],
        },
    ],
};

impl Check for Rate5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET whose gate voltage is known and that carries a stated current while it is on: the junction
    /// temperature that the current gives in its on-resistance against the highest one the datasheet allows. The
    /// MOSFETs of one package heat each other, so their heat is added up.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut packages: BTreeMap<PartId, Vec<GateDrive>> = BTreeMap::new();
        for gate in gate_drives(cx).into_iter().filter(|gate| gate.complete) {
            packages.entry(gate.part).or_default().push(gate);
        }
        packages
            .iter()
            .filter_map(|(part, gates)| too_hot(cx, *part, gates))
            .collect()
    }
}

/// The transistors with an end at a net
fn transistors_at<'c>(cx: &'c Ctx, net: NetId) -> impl Iterator<Item = &'c Edge> {
    cx.conduction()
        .edges_at(net)
        .filter(|e| matches!(e.element, Element::Transistor { .. }))
}

/// The current through the channel: that of the supply it switches, or of the load it switches to ground
fn channel_current(cx: &Ctx, gate: &GateDrive, channel: &Edge) -> Option<Stated> {
    let power = cx.power();
    let (drain, source) = (channel.a, channel.b);
    if power.switching_nodes.contains(&drain) || power.switching_nodes.contains(&source) {
        return None;
    }
    if power.is_ground(source) {
        // Two MOSFETs on one load share its current in an unknown ratio, or take turns. One with two source pins on
        // different nets is still one.
        let shared = transistors_at(cx, drain).any(|e| {
            let same = e.part == channel.part && e.element == channel.element && e.b != source;
            !std::ptr::eq(e, channel) && !same && power.is_ground(e.far(drain))
        });
        if shared {
            return None;
        }
        return net_current(cx, drain);
    }
    Some(switched_current(cx, gate.part)?.stated)
}

/// One MOSFET of a package while it is on
struct Channel<'a> {
    gate: &'a GateDrive,
    drain: NetId,
    /// The gate-source voltage when on
    drive: f64,
    /// The highest on-resistance at the gate voltage `at`, which `figure` states
    ohms: f64,
    at: f64,
    figure: &'a Figure,
    current: Stated,
}

impl<'a> Channel<'a> {
    fn of(cx: &Ctx, entry: &'a PartEntry, gates: &'a [GateDrive], edge: &Edge) -> Option<Self> {
        let Element::Transistor { control } = edge.element else {
            return None;
        };
        let gate = gates
            .iter()
            .find(|g| Some(g.gate) == control && g.source == edge.b)?;
        let drive = gate.vgs(cx)?.on;
        let (ohms, at, figure) = on_resistance(entry, drive)?;
        let current = channel_current(cx, gate, edge)?;
        Some(Channel {
            gate,
            drain: edge.a,
            drive,
            ohms,
            at,
            figure,
            current,
        })
    }

    fn watts(&self, hot: f64) -> f64 {
        self.current.amperes * self.current.amperes * self.ohms * hot
    }

    /// `the 3 A of /MOTOR with 3.3 V at its gate (up to 50 mΩ)`
    fn describe(&self, cx: &Ctx) -> String {
        format!(
            "the {} with {} at its gate (up to {})",
            self.current.describe(cx),
            about(self.drive, Unit::Volt),
            format_si(self.ohms, Unit::Ohm),
        )
    }

    /// Adds the gate, the current and the on-resistance to a finding
    fn state<'c, 'f>(&self, cx: &Ctx, f: FindingBuilder<'c, 'f>) -> FindingBuilder<'c, 'f> {
        let b = cx.board();
        let who = &b.part(self.gate.part).designator;
        let gate = &b.net(self.gate.gate).name;
        let f = self
            .gate
            .subjects(cx, f)
            .fact(
                format!(
                    "{who} on-resistance from {} at {gate}",
                    format_si(self.at, Unit::Volt)
                ),
                format_si(self.ohms, Unit::Ohm),
                datasheet(self.figure),
            )
            .input(
                format!("{who}.vgs_on {gate}"),
                about(self.drive, Unit::Volt),
            )
            .input(format!("rds_on {gate}"), self.ohms);
        self.current.state(cx, f)
    }
}

/// The on-resistance the datasheet guarantees at the highest gate voltage that the drive reaches, with that voltage
fn on_resistance(entry: &PartEntry, drive: f64) -> Option<(f64, f64, &Figure)> {
    let figures = &entry.data.figures;
    let lowest = figures.get("rds_on_vgs").and_then(|f| f.min);
    [
        ("rds_on", lowest),
        ("rds_on_4v5", Some(4.5)),
        ("rds_on_10v", Some(10.0)),
    ]
    .into_iter()
    .filter_map(|(key, at)| Some((at?, figures.get(key)?)))
    .filter(|(at, _)| *at <= drive + SAME_VOLTS)
    .filter_map(|(at, figure)| Some((figure.max?, at, figure)))
    .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn too_hot(cx: &Ctx, part: PartId, gates: &[GateDrive]) -> Option<Finding> {
    let entry = cx.part_data().get(part)?;
    let figures = &entry.data.figures;
    let (theta, junction) = (figures.get("theta_ja")?, figures.get("junction_max")?);
    let (theta_max, junction_max) = (theta.max?, junction.max?);
    let own = |e: &&Edge| e.part == part && matches!(e.element, Element::Transistor { .. });
    let edges = &cx.conduction().edges;
    // A MOSFET with two source pins on different nets has a channel to each, but one heat
    let mut seen = BTreeSet::new();
    let channels: Vec<Channel> = edges
        .iter()
        .filter(own)
        .filter_map(|e| Channel::of(cx, entry, gates, e))
        .filter(|c| seen.insert((c.gate.gate, c.drain)))
        .collect();
    let hot = cx.param(&META, "hot_ohms");
    let watts: f64 = channels.iter().map(|c| c.watts(hot)).sum();
    let (ambient, ambient_source) = hottest_ambient(cx)
        .unwrap_or_else(|| (cx.param(&META, "ambient"), assumed(cx, &META, "ambient")));
    let reached = ambient + watts * theta_max;
    if channels.is_empty() || reached <= junction_max {
        return None;
    }
    let who = &cx.board().part(part).designator;
    let carried: Vec<String> = channels.iter().map(|c| c.describe(cx)).collect();
    let left_out = edges
        .iter()
        .filter(own)
        .any(|e| channels.iter().all(|c| c.drain != e.a));
    let beside = if left_out {
        "; the heat of its other MOSFET, whose current or gate voltage is not known, comes on top"
    } else {
        ""
    };
    let finding = cx.finding(&META).message(format!(
        "{who} ({}) carries {}: {hot} times that resistance when hot turns this into {}, and at {ambient} °C ambient that puts its junction at about {reached:.0} °C, above the {junction_max} °C it may reach{beside}",
        part_number(cx, part),
        carried.join(" and "),
        about(watts, Unit::Watt),
    ));
    let finding = channels.iter().fold(finding, |f, c| c.state(cx, f));
    Some(
        finding
            .fact("on-resistance when hot", hot, assumed(cx, &META, "hot_ohms"))
            .fact(
                format!("{who} thermal resistance"),
                format!("{theta_max} °C/W"),
                datasheet(theta),
            )
            .fact(
                format!("{who} highest junction temperature"),
                format!("{junction_max} °C"),
                datasheet(junction),
            )
            .fact("ambient", format!("{ambient} °C"), ambient_source)
            .input("hot_ohms", hot)
            .input("theta_ja", theta_max)
            .input("junction_max", junction_max)
            .input("ambient", ambient)
            .fix("a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it")
            .build(),
    )
}

inventory::submit!(Registered(&Rate5));

#[cfg(test)]
mod tests {
    use super::Rate5;
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SCH: &str = "rate-5_mosfet_heat";

    #[test]
    fn junctions_above_their_limit() {
        // At 60 °C ambient: Q1 switches 3 A of a 5 V rail with 60 mΩ, Q3 4 A to ground with 48 mΩ on a 3.3 V gate.
        // Right or not judged: Q2 (as Q1, 1.5 A), Q4 (as Q3, 2 A), Q5 (no stated current), Q6 (no thermal data),
        // Q7 and Q8 (they share 4 A). Pairs with 50 mΩ: Q9 carries 3 A in each MOSFET, Q11 4 A in one and an
        // unstated current in the other; right is Q10 (3 A and 1.5 A)
        let found = fingerprints(&Rate5, SCH);
        assert_eq!(
            found,
            [
                "RATE-5:net /GATE1|part Q1",
                "RATE-5:net /GATE3|net /GATE4|part Q9",
                "RATE-5:net /GATE3|part Q3",
                "RATE-5:net /GATE5|part Q11",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn room_temperature_without_an_ambient() {
        let mut opts = with_project(SCH);
        opts.config.intent.ambient = None;
        let found = fingerprints_with(&Rate5, SCH, &opts);
        assert_eq!(found, ["RATE-5:net /GATE3|part Q3"], "{found:?}");
    }
}
