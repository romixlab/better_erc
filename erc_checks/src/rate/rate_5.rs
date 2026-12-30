//! `RATE-5` MOSFET dissipation too high

use super::rate_11_supply::part_number;
use super::rate_27::time;
use crate::drv::drv_gate::{GateDrive, SAME_VOLTS, gate_drives};
use crate::finding::FindingBuilder;
use crate::losses::{
    Stated, about, assumed, datasheet, hottest_ambient, net_current, switched_current,
    switched_current_in,
};
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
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
        Param {
            name: "edge_time",
            default: 0.0,
            unit: "s",
            doc: "how long voltage and current overlap at each turn-on and each turn-off of a MOSFET whose gate net has a `speed` in the project file; 0 leaves its switching losses out",
            choices: &[],
        },
    ],
};

impl Check for Rate5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET whose gate voltage is known and that carries a stated current while it is on: the junction
    /// temperature that the current gives in its on-resistance, and with an `edge_time` at the edges of a stated
    /// switching speed, against the highest one the datasheet allows. MOSFETs of one part number side by side to
    /// ground share the current evenly, which is the least that the hottest of them carries. The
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
        return net_current(cx, drain);
    }
    switched_current(cx, gate.part)
        .or_else(|| switched_current_in(cx, gate.part, (drain, source)))
        .map(|current| current.stated)
}

/// How many transistors of a part have their gate and their drain on these nets and their source on one that `source`
/// takes
fn count(
    cx: &Ctx,
    part: PartId,
    (gate, drain): (NetId, NetId),
    source: impl Fn(NetId) -> bool,
) -> usize {
    let net = |pin: &PinId| cx.board().pin(*pin).net;
    cx.pins()
        .transistors(cx.view(), part)
        .iter()
        .filter(|t| {
            net(&t.control) == Some(gate)
                && t.drain.iter().any(|pin| net(pin) == Some(drain))
                && t.source.iter().any(|pin| net(pin).is_some_and(&source))
        })
        .count()
}

/// The transistors that share the current of a load they switch to ground
struct Shared {
    /// Those of this part
    own: usize,
    /// Those of all parts
    all: usize,
    parts: BTreeSet<PartId>,
}

impl Shared {
    /// `None` when they do not share it evenly, because they are of different part numbers, or take turns, because
    /// their gates are on different nets
    fn of(cx: &Ctx, gate: &GateDrive, channel: &Edge) -> Option<Shared> {
        let (drain, source) = (channel.a, channel.b);
        let power = cx.power();
        // One whose pins do not read as a transistor's is still one
        if !power.is_ground(source) {
            let own = count(cx, channel.part, (gate.gate, drain), |net| net == source).max(1);
            return (own == 1).then(|| Shared {
                own,
                all: own,
                parts: BTreeSet::from([channel.part]),
            });
        }
        let to_ground = || transistors_at(cx, drain).filter(|e| power.is_ground(e.far(drain)));
        if to_ground().any(|e| e.element != channel.element) {
            return None;
        }
        let parts: BTreeSet<PartId> = to_ground().map(|e| e.part).collect();
        let number = part_number(cx, channel.part);
        if parts.iter().any(|p| part_number(cx, *p) != number) {
            return None;
        }
        let on =
            |part: PartId| count(cx, part, (gate.gate, drain), |net| power.is_ground(net)).max(1);
        Some(Shared {
            own: on(channel.part),
            all: parts.iter().map(|p| on(*p)).sum(),
            parts,
        })
    }
}

/// What tells the channels of a package apart: gate and drain, for a MOSFET with two source pins on different nets is
/// still one, and the source where several transistors have these two in common
type Key = (Option<NetId>, NetId, Option<NetId>);

fn key(cx: &Ctx, channel: &Edge) -> Key {
    let Element::Transistor { control } = channel.element else {
        return (None, channel.a, None);
    };
    let several =
        control.is_some_and(|gate| count(cx, channel.part, (gate, channel.a), |_| true) > 1);
    let to_ground = cx.power().is_ground(channel.b);
    (
        control,
        channel.a,
        (several && !to_ground).then_some(channel.b),
    )
}

/// The losses at the edges of a MOSFET that switches an inductive load at a stated speed
struct Switching {
    volts: f64,
    hertz: f64,
    seconds: f64,
    gate: NetId,
    /// The supply of the load
    rail: NetId,
}

impl Switching {
    /// `None` without a stated speed or an edge time, and without a diode that carries the current of the load on to one
    /// supply of known voltage. Only with that diode does the full current overlap the full voltage; a load of
    /// resistance alone gives a third of these losses.
    fn of(cx: &Ctx, gate: &GateDrive, channel: &Edge) -> Option<Switching> {
        let seconds = Some(cx.param(&META, "edge_time")).filter(|s| *s > 0.0)?;
        let hertz = cx.project_net(gate.gate)?.speed?;
        let power = cx.power();
        let drain = channel.a;
        if !power.is_ground(channel.b) {
            return None;
        }
        let rails: BTreeSet<NetId> = cx
            .conduction()
            .edges_at(drain)
            .filter(|e| e.element == Element::Diode && e.a == drain)
            .map(|e| e.b)
            .filter(|n| power.is_rail(*n) && !power.is_ground(*n))
            .collect();
        let mut rails = rails.into_iter();
        let (Some(rail), None) = (rails.next(), rails.next()) else {
            return None;
        };
        Some(Switching {
            volts: cx.power_tree().volts_max(rail)?,
            hertz,
            seconds,
            gate: gate.gate,
            rail,
        })
    }

    /// `V · I · t · f`, W: a triangle of `V · I` over the edge time at each of the two edges of a period
    fn watts(&self, amperes: f64) -> f64 {
        self.volts * amperes * self.seconds * self.hertz
    }

    fn state<'c, 'f>(&self, cx: &Ctx, f: FindingBuilder<'c, 'f>) -> FindingBuilder<'c, 'f> {
        let b = cx.board();
        let gate = &b.net(self.gate).name;
        f.related_nets([self.rail])
            .fact(
                format!("{gate} speed"),
                format_si(self.hertz, Unit::Hertz),
                Provenance::ProjectFile {
                    file: cx.config().file.clone().unwrap_or_default(),
                    key: format!("nets.{}.speed", toml_key(gate)),
                },
            )
            .fact(
                "time of a switching edge",
                time(self.seconds),
                assumed(cx, &META, "edge_time"),
            )
            .input(format!("{gate} speed"), self.hertz)
            .input("edge_time", self.seconds)
            .input("volts", self.volts)
    }
}

/// One MOSFET of a package while it is on
struct Channel<'a> {
    gate: &'a GateDrive,
    key: Key,
    /// The gate-source voltage when on
    drive: f64,
    /// The highest on-resistance at the gate voltage `at`, which `figure` states
    ohms: f64,
    at: f64,
    figure: &'a Figure,
    current: Stated,
    shared: Shared,
    switching: Option<Switching>,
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
            key: key(cx, edge),
            drive,
            ohms,
            at,
            figure,
            current,
            shared: Shared::of(cx, gate, edge)?,
            switching: Switching::of(cx, gate, edge),
        })
    }

    /// The current of each of the transistors that share it
    fn amperes(&self) -> f64 {
        self.current.amperes / self.shared.all as f64
    }

    fn switching_watts(&self) -> f64 {
        let each = |s: &Switching| s.watts(self.amperes());
        self.switching.as_ref().map_or(0.0, each) * self.shared.own as f64
    }

    /// The heat of this part's transistors on the channel
    fn watts(&self, hot: f64) -> f64 {
        let conduction = self.amperes() * self.amperes() * self.ohms * hot;
        conduction * self.shared.own as f64 + self.switching_watts()
    }

    /// `the 3 A of /MOTOR with 3.3 V at its gate (up to 50 mΩ)`
    fn describe(&self, cx: &Ctx) -> String {
        let share = match (self.shared.all, self.shared.parts.len()) {
            (1, _) => String::new(),
            (all, 1) => format!("1/{all} in each transistor of "),
            (_, _) => format!(
                "{} in each transistor, side by side in {}, of ",
                about(self.amperes(), Unit::Ampere),
                designators(cx, self.shared.parts.iter().copied())
            ),
        };
        format!(
            "{share}the {} with {} at its gate (up to {})",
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
            .input(format!("rds_on {gate}"), self.ohms)
            .input(format!("transistors {gate}"), self.shared.all)
            .parts(
                self.shared
                    .parts
                    .iter()
                    .copied()
                    .filter(|p| *p != self.gate.part),
            );
        let f = match &self.switching {
            Some(switching) => switching.state(cx, f),
            None => f,
        };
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
        .filter(|c| seen.insert(c.key))
        .collect();
    // Of single transistors that share a current the first one speaks for all
    if let [only] = channels.as_slice()
        && only.shared.parts.first() != Some(&part)
    {
        return None;
    }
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
        .any(|e| !seen.contains(&key(cx, e)));
    let beside = if left_out {
        "; the heat of its other MOSFET, whose current or gate voltage is not known, comes on top"
    } else {
        ""
    };
    let switching: f64 = channels.iter().map(Channel::switching_watts).sum();
    let edges = if switching > 0.0 {
        format!(
            ", {} of it at the switching edges",
            about(switching, Unit::Watt)
        )
    } else {
        String::new()
    };
    let finding = cx.finding(&META).message(format!(
        "{who} ({}) carries {}: {hot} times that resistance when hot turns this into {}{edges}, and at {ambient} °C ambient that puts its junction at about {reached:.0} °C, above the {junction_max} °C it may reach{beside}",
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
        // Q7 and Q8 (2 A in each of them). Pairs with 50 mΩ: Q9 carries 3 A in each MOSFET, Q11 4 A in one and an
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

    #[test]
    fn shared_currents_and_edges() {
        // Q1 and Q2 share 8 A, both halves of Q5 too, and Q8 switches two supplies of 4 A on its high side. Q9 switches
        // 2 A of a motor at 200 kHz with edges of 100 ns. Right or not judged: Q3 and Q4 (8 A in turns), Q6 and Q7
        // (5 A together), Q10 (as Q9, no stated speed), Q11 (as Q9, no diode that says the load is inductive)
        let sch = "rate-5_shared_and_switched";
        let shared = [
            "RATE-5:net /GATE1|part Q1|part Q2",
            "RATE-5:net /GATE1|part Q5",
        ];
        let high_side = "RATE-5:net /GATE7|net /GATE8|part Q8";
        let found = fingerprints(&Rate5, sch);
        assert_eq!(
            found,
            [shared[0], shared[1], "RATE-5:net /GATE4|part Q9", high_side],
            "{found:?}"
        );
        // Without an edge time only the conduction counts
        let mut opts = with_project(sch);
        opts.config.params.clear();
        let found = fingerprints_with(&Rate5, sch, &opts);
        assert_eq!(found, [shared[0], shared[1], high_side], "{found:?}");
        // How the halves of Q8 share the current of their supply is not known
        let load = opts.config.nets.remove("+5V_A").expect("a stated current");
        opts.config.nets.remove("+5V_B");
        opts.config.nets.insert("+5V".to_owned(), load);
        let found = fingerprints_with(&Rate5, sch, &opts);
        assert_eq!(found, shared, "{found:?}");
    }
}
