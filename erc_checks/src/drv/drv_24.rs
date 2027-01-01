//! `DRV-24` Motor energy with nowhere to go

use super::designators;
use super::drv_15::half_bridges;
use super::drv_driver::gate_drivers;
use super::drv_gate::volts;
use crate::finding::FindingBuilder;
use crate::losses::about;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::rate::rate_11_supply::{database, pin_limits};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::feed::SourceKind;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::supply::caps_to_ground;
use erc_analysis::value::format_si;
use erc_model::class::Channel;
use erc_model::system::primary_name;
use erc_model::{EcadPinType, NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv24;

static META: CheckMeta = CheckMeta {
    id: "DRV-24",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &["DRV-14"],
    params: &[Param {
        name: "chopper_ohms",
        default: 100.0,
        unit: "Ω",
        doc: "the largest resistor that counts as a brake resistor when a transistor switches it across the supply",
        choices: &[],
    }],
};

/// What the description of an IC with a bridge for motors inside says
const MOTOR_WORDS: &[&str] = &[
    "motor driver",
    "motor controller",
    "stepper driver",
    "stepper motor",
];

/// What the description of an IC with a power bridge inside says, whatever the bridge drives
const BRIDGE_WORDS: &[&str] = &[
    "h-bridge",
    "h bridge",
    "half-bridge",
    "half bridge",
    "full-bridge",
    "full bridge",
];

/// What the description of an IC says whose bridge drives a transformer, a filter or a loudspeaker
const OTHER_BRIDGE_WORDS: &[&str] = &[
    "converter",
    "regulator",
    "dc-dc",
    "dc/dc",
    "amplifier",
    "class-d",
    "class d",
];

/// What the description of an IC that makes a transistor pass current one way only says
const IDEAL_DIODE_WORDS: &[&str] = &["ideal diode", "ideal-diode", "oring", "or-ing"];

/// The names of the supply pin of a bridge's power stage
const POWER_STAGE_PINS: &[&str] = &["VM", "VMOT", "VBB", "PVDD", "VMA", "VMB", "VM1", "VM2"];

/// Largest resistor between a bridge and its load, or in a supply, that counts as a current-sense one, ohms
const SENSE_OHMS_MAX: f64 = 1.0;

/// A bridge that drives a load both ways
struct Bridge {
    parts: BTreeSet<PartId>,
    rail: NetId,
    outputs: BTreeSet<NetId>,
}

/// What a net with a load leads to
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Load {
    /// A motor or a coil
    Motor(PartId),
    /// A connector, with a load that the schematic does not show
    Connector(PartId),
}

/// What stands between a rail and where its power comes from
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Block {
    /// A diode, or a transistor that an ideal-diode controller drives: no current goes back
    Diode(PartId),
    /// A converter: whether it takes current back is not known from the schematic
    Converter(PartId),
}

impl Block {
    fn part(self) -> PartId {
        match self {
            Block::Diode(part) | Block::Converter(part) => part,
        }
    }
}

/// The nets of a bridge's supply, up to what feeds it
struct Supply {
    nets: BTreeSet<NetId>,
    blocks: BTreeSet<Block>,
}

impl Check for Drv24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The supplies of bridges that drive a motor, a coil or a connector, whose every source is behind a diode, an
    /// ideal diode or a converter, with no clamp and no brake resistor on them. Without a stated energy each is a
    /// candidate; with one, the voltage the capacitors reach decides.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut by_rail: BTreeMap<NetId, (Supply, Vec<Bridge>, BTreeSet<Load>)> = BTreeMap::new();
        let bridges = bridges(cx);
        let outputs: BTreeSet<NetId> = bridges.iter().flat_map(|b| b.outputs.clone()).collect();
        for bridge in bridges {
            let loads: BTreeSet<Load> = bridge.outputs.iter().flat_map(|n| loads(cx, *n)).collect();
            if loads.is_empty() {
                continue;
            }
            let Some(supply) = supply(cx, bridge.rail, &outputs) else {
                continue;
            };
            let first = supply.nets.first().copied().unwrap_or(bridge.rail);
            let entry = by_rail
                .entry(first)
                .or_insert_with(|| (supply, Vec::new(), BTreeSet::new()));
            entry.1.push(bridge);
            entry.2.extend(loads);
        }
        by_rail
            .into_values()
            .filter(|(supply, bridges, _)| !takes_energy(cx, supply, bridges))
            .filter_map(|(supply, bridges, loads)| judge(cx, &supply, &bridges, &loads))
            .collect()
    }
}

/// The discrete half bridges and the ICs with a bridge inside. A node with an inductor belongs to a converter.
fn bridges(cx: &Ctx) -> Vec<Bridge> {
    let b = cx.board();
    let mut out: Vec<Bridge> = half_bridges(cx)
        .into_iter()
        .filter(|(_, low)| {
            !cx.power().switching_nodes.contains(&low.drain)
                && !cx
                    .conduction()
                    .edges_at(low.drain)
                    .any(|e| e.element == Element::Inductor)
        })
        .map(|(high, low)| Bridge {
            parts: BTreeSet::from([high.part, low.part]),
            rail: match high.channel {
                Channel::N => high.drain,
                Channel::P => high.base,
            },
            outputs: BTreeSet::from([low.drain]),
        })
        .collect();
    let drivers: BTreeSet<PartId> = gate_drivers(cx).iter().map(|d| d.part).collect();
    for part in cx.view().fitted_components() {
        if drivers.contains(&part)
            || !cx.classes().get(part).is_ic()
            || !is_load_bridge(&description(cx, part))
        {
            continue;
        }
        let outputs: BTreeSet<NetId> = b
            .part(part)
            .pins
            .iter()
            .map(|p| b.pin(*p))
            .filter(|p| {
                let gives = matches!(
                    p.etype.get(),
                    Some(EcadPinType::Output | EcadPinType::PowerOut)
                );
                gives && p.name.to_uppercase().contains("OUT")
            })
            .filter_map(|p| p.net)
            .filter(|n| !cx.power().is_ground(*n))
            .collect();
        if let Some(rail) = stage_supply(cx, part)
            && !outputs.is_empty()
            && !outputs.contains(&rail)
        {
            out.push(Bridge {
                parts: BTreeSet::from([part]),
                rail,
                outputs,
            });
        }
    }
    out
}

/// The net that supplies the power stage of a bridge IC: its only supply, else the one on a pin named for it
fn stage_supply(cx: &Ctx, part: PartId) -> Option<NetId> {
    let b = cx.board();
    let supplies = |named: bool| -> BTreeSet<NetId> {
        cx.pins()
            .of_part(cx.view(), part, |u| u == PinUse::Supply)
            .map(|p| b.pin(p))
            .filter(|p| !named || POWER_STAGE_PINS.contains(&p.name.to_uppercase().as_str()))
            .filter_map(|p| p.net)
            .filter(|n| !cx.power().is_ground(*n))
            .collect()
    };
    [false, true].into_iter().find_map(|named| {
        let nets = supplies(named);
        nets.first().copied().filter(|_| nets.len() == 1)
    })
}

/// Whether an IC so described has a bridge that may drive a motor or a coil: one for motors, or a bridge that is not
/// said to be of a converter or an amplifier
fn is_load_bridge(text: &str) -> bool {
    let says = |words: &[&str]| words.iter().any(|w| text.contains(w));
    says(MOTOR_WORDS) || (says(BRIDGE_WORDS) && !says(OTHER_BRIDGE_WORDS))
}

/// The description and the keywords of a part, in lower case
fn description(cx: &Ctx, part: PartId) -> String {
    let b = cx.board();
    let placed = b.part(part);
    let symbol = placed.symbol.map(|s| &b.symbols[s.index()]);
    [
        placed.field("Description").unwrap_or_default(),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
    ]
    .join("\n")
    .to_lowercase()
}

/// Whether a channel joins two nets with next to no resistance
pub(super) fn joins(edge: &Edge) -> bool {
    match edge.element {
        Element::Short | Element::Ferrite | Element::Fuse => true,
        Element::Resistor(Some(ohms)) => ohms <= SENSE_OHMS_MAX,
        _ => false,
    }
}

/// The motors, coils and connectors at an output of a bridge, straight or behind a fuse, a ferrite or a shunt
pub(super) fn loads(cx: &Ctx, output: NetId) -> BTreeSet<Load> {
    let b = cx.board();
    let mut nets = BTreeSet::from([output]);
    let mut open = vec![output];
    let mut out = BTreeSet::new();
    while let Some(net) = open.pop() {
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            let class = cx.classes().get(part);
            let inductive = b.internals.role(pin).is_some_and(|r| r.inductive);
            if !cx.fitted(part) {
                continue;
            }
            if inductive || matches!(class, PartClass::Motor | PartClass::Solenoid) {
                out.insert(Load::Motor(part));
            } else if class.is_connector() {
                out.insert(Load::Connector(part));
            }
        }
        for edge in cx.conduction().edges_at(net).filter(|e| joins(e)) {
            let far = edge.far(net);
            if !cx.power().is_power_net(far) && nets.insert(far) {
                open.push(far);
            }
        }
    }
    out
}

/// The nets of a supply with what stands before its sources; `None` when something on it may take the energy back or
/// pass it on, or when nothing is known to feed it
fn supply(cx: &Ctx, rail: NetId, outputs: &BTreeSet<NetId>) -> Option<Supply> {
    let mut nets = BTreeSet::from([rail]);
    let mut blocks = BTreeSet::new();
    let mut open = vec![rail];
    while let Some(net) = open.pop() {
        for source in cx.feeds().sources_on(net) {
            match source.kind {
                SourceKind::Regulator => {
                    blocks.insert(Block::Converter(source.part));
                }
                SourceKind::LoadSwitch
                | SourceKind::PowerOut
                | SourceKind::Connector
                | SourceKind::Battery => return None,
            }
        }
        if let Some(converter) = cx.power_tree().made_by(net) {
            if converter.kind == ConverterKind::LoadSwitch {
                return None;
            }
            blocks.insert(Block::Converter(converter.part));
        }
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            if cx.power().is_ground(far) || outputs.contains(&far) || nets.contains(&far) {
                continue;
            }
            match edge.element {
                Element::Diode if edge.b == net && feeds_rail(cx, edge) => {
                    blocks.insert(Block::Diode(edge.part));
                }
                // The energy may leave through it
                Element::Diode if edge.a == net && cx.power().is_rail(far) => return None,
                Element::Transistor { .. } if cx.power().is_rail(far) => {
                    if !is_ideal_diode(cx, edge) {
                        return None;
                    }
                    blocks.insert(Block::Diode(edge.part));
                }
                Element::Switch if cx.power().is_rail(far) => return None,
                _ if joins(edge)
                    || (edge.element == Element::Inductor
                        && !cx.power().switching_nodes.contains(&far)) =>
                {
                    nets.insert(far);
                    open.push(far);
                }
                _ => {}
            }
        }
    }
    (!blocks.is_empty()).then_some(Supply { nets, blocks })
}

/// Whether a diode's anode is on something that supplies power
fn feeds_rail(cx: &Ctx, edge: &Edge) -> bool {
    cx.power().is_rail(edge.a) || !cx.feeds().sources_on(edge.a).is_empty()
}

/// Whether the controller of an ideal diode drives the gate of a transistor
fn is_ideal_diode(cx: &Ctx, edge: &Edge) -> bool {
    let Element::Transistor {
        control: Some(gate),
    } = edge.element
    else {
        return false;
    };
    let b = cx.board();
    net_pins(b, gate)
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_ic())
        .map(|p| description(cx, p))
        .any(|text| IDEAL_DIODE_WORDS.iter().any(|w| text.contains(w)))
}

/// Whether something on the supply takes energy: a TVS, a zener or another clamp to ground, or a brake resistor that a
/// transistor switches. A resistor of unknown value in such a place counts too.
fn takes_energy(cx: &Ctx, supply: &Supply, bridges: &[Bridge]) -> bool {
    let power = cx.power();
    let bridge_parts: BTreeSet<PartId> = bridges.iter().flat_map(|b| b.parts.clone()).collect();
    let largest = cx.param(&META, "chopper_ohms");
    let is_brake = |e: &Edge| match e.element {
        Element::Resistor(ohms) => ohms.is_none_or(|ohms| ohms <= largest),
        _ => false,
    };
    let is_switch = |e: &Edge| {
        matches!(e.element, Element::Transistor { .. }) && !bridge_parts.contains(&e.part)
    };
    supply.nets.iter().any(|net| {
        cx.conduction().edges_at(*net).any(|first| {
            let middle = first.far(*net);
            if power.is_ground(middle) {
                return matches!(first.element, Element::Zener | Element::Clamp);
            }
            if power.is_power_net(middle) {
                return false;
            }
            cx.conduction()
                .edges_at(middle)
                .filter(|second| power.is_ground(second.far(middle)))
                .any(|second| {
                    (is_brake(first) && is_switch(second)) || (is_switch(first) && is_brake(second))
                })
        })
    })
}

/// The lowest absolute maximum on a supply: of an IC's pin, or of a bridge transistor from drain to source
struct Weakest {
    part: PartId,
    volts: f64,
    doc: String,
    source: Provenance,
}

fn weakest(cx: &Ctx, supply: &Supply, bridges: &[Bridge]) -> Option<Weakest> {
    let b = cx.board();
    let pins = supply
        .nets
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| {
            let part = b.pin(*p).part;
            cx.fitted(part) && cx.classes().get(part).is_ic()
        })
        .filter_map(|p| {
            let limit = pin_limits(cx, p).abs_max?;
            Some(Weakest {
                part: b.pin(p).part,
                volts: limit.volts,
                doc: limit.doc,
                source: limit.source,
            })
        });
    let transistors = bridges
        .iter()
        .flat_map(|bridge| &bridge.parts)
        .filter_map(|part| {
            let entry = cx.part_data().get(*part)?;
            let figure = entry.data.figures.get("vds_max")?;
            Some(Weakest {
                part: *part,
                volts: figure.max?,
                doc: figure.doc.clone(),
                source: database(entry),
            })
        });
    pins.chain(transistors)
        .min_by(|a, b| a.volts.total_cmp(&b.volts))
}

/// The energy the project states for a net of the supply, joules
fn stated_energy(cx: &Ctx, supply: &Supply) -> Option<(NetId, f64)> {
    supply
        .nets
        .iter()
        .filter_map(|n| Some((*n, cx.project_net(*n)?.braking_energy?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The parts of a finding in words
struct Words {
    rail: String,
    bridges: String,
    blocks: String,
    back: &'static str,
    load: String,
    store: String,
}

fn judge(cx: &Ctx, supply: &Supply, bridges: &[Bridge], loads: &BTreeSet<Load>) -> Option<Finding> {
    let rail = bridges.first()?.rail;
    let parts: BTreeSet<PartId> = bridges.iter().flat_map(|b| b.parts.clone()).collect();
    let blocks: BTreeSet<PartId> = supply.blocks.iter().map(|b| b.part()).collect();
    let one_way = supply.blocks.iter().all(|b| matches!(b, Block::Diode(_)));
    let capacitors: BTreeSet<PartId> = supply
        .nets
        .iter()
        .flat_map(|n| caps_to_ground(cx.view(), cx.classes(), cx.power(), *n))
        .collect();
    let farads: Option<f64> = capacitors
        .iter()
        .map(|c| cx.values().get(*c).value)
        .sum::<Option<f64>>();
    let (load, load_parts) = load_words(cx, loads)?;
    let words = Words {
        rail: cx.board().net(rail).name.clone(),
        bridges: designators(cx, parts.iter().copied()),
        blocks: designators(cx, blocks.iter().copied()),
        back: if one_way {
            "takes no current back"
        } else {
            "may take no current back"
        },
        load,
        store: match farads {
            _ if capacitors.is_empty() => "no capacitor".to_owned(),
            Some(farads) => format!("{} of capacitors", about(farads, Unit::Farad)),
            None => "capacitors of unknown value".to_owned(),
        },
    };
    let mut finding = cx
        .finding(&META)
        .net(rail)
        .related_parts(parts)
        .related_parts(blocks)
        .related_parts(capacitors)
        .related_parts(load_parts)
        .fix("a brake resistor that a transistor switches on above the supply voltage, a TVS for the energy, enough bulk capacitance, or a supply that takes current back");
    if let Some(farads) = farads {
        finding = finding.input(format!("{} capacitance", words.rail), farads);
    }
    let Some((stated_on, joules)) = stated_energy(cx, supply) else {
        let Words {
            rail,
            bridges,
            blocks,
            back,
            load,
            store,
        } = &words;
        return Some(
            finding
                .message(format!("{rail} feeds the bridge of {bridges} through {blocks}, which {back}: when the {load} stops, its energy goes into {store} on {rail} and raises the voltage"))
                .candidate()
                .build(),
        );
    };
    let key = toml_key(primary_name(&cx.board().net(stated_on).name));
    finding = finding
        .related_nets([stated_on])
        .fact(
            "braking energy",
            format!("{joules} J"),
            cx.config().source(&format!("nets.{key}.braking_energy")),
        )
        .input("braking energy", joules);
    let start = volts(cx, rail).map(|v| v.max);
    let (Some(farads), Some(start), Some(limit)) = (farads, start, weakest(cx, supply, bridges))
    else {
        // Without a voltage, a capacitance or a limit the statement decides nothing, and the candidate stays
        let Words {
            rail,
            bridges,
            blocks,
            back,
            load,
            store,
        } = &words;
        return Some(
            finding
                .message(format!("{rail} feeds the bridge of {bridges} through {blocks}, which {back}: {joules} J of the stopping {load} go into {store} on {rail}"))
                .candidate()
                .build(),
        );
    };
    let finding = overcharged(cx, finding, &words, (joules, farads, start), limit)?;
    Some(if one_way {
        finding.build()
    } else {
        finding.candidate().build()
    })
}

/// What a bridge drives, in words, with its parts: the motors and coils, else the connectors
fn load_words(cx: &Ctx, loads: &BTreeSet<Load>) -> Option<(String, Vec<PartId>)> {
    let parts = |motors: bool| -> Vec<PartId> {
        loads
            .iter()
            .filter_map(|l| match l {
                Load::Motor(part) if motors => Some(*part),
                Load::Connector(part) if !motors => Some(*part),
                _ => None,
            })
            .collect()
    };
    let motors = parts(true);
    if !motors.is_empty() {
        return Some((
            format!("load {}", designators(cx, motors.iter().copied())),
            motors,
        ));
    }
    let connectors = parts(false);
    (!connectors.is_empty()).then(|| {
        (
            format!("load on {}", designators(cx, connectors.iter().copied())),
            connectors,
        )
    })
}

/// The finding for a stated energy (`stored`: joules, farads, volts at the start), when it lifts the supply above the
/// lowest absolute maximum on it
fn overcharged<'c, 'a>(
    cx: &Ctx,
    finding: FindingBuilder<'c, 'a>,
    words: &Words,
    stored: (f64, f64, f64),
    limit: Weakest,
) -> Option<FindingBuilder<'c, 'a>> {
    let (joules, farads, start) = stored;
    let Words {
        rail,
        blocks,
        back,
        load,
        store,
        ..
    } = words;
    let reached = if farads > 0.0 {
        let end = (start * start + 2.0 * joules / farads).sqrt();
        if end <= limit.volts {
            return None;
        }
        format!("charge {store} on {rail} to {}", about(end, Unit::Volt))
    } else {
        format!("meet {store} on {rail}")
    };
    let limited = &cx.board().part(limit.part).designator;
    let most = format_si(limit.volts, Unit::Volt);
    Some(
        finding
            .related_parts([limit.part])
            .message(format!("{joules} J of the stopping {load} {reached}, and {limited} stands {most}: {rail} is fed through {blocks}, which {back}"))
            .fact(
                format!("{limited} absolute maximum"),
                format!("{most} ({})", limit.doc),
                limit.source,
            )
            .input(format!("{limited} absolute maximum"), limit.volts)
            .input(format!("{rail} voltage"), start),
    )
}

inventory::submit!(Registered(&Drv24));

#[cfg(test)]
mod tests {
    use super::{Drv24, is_load_bridge};
    use crate::testing::{netlist, report_with, with_project};
    use crate::{RunOptions, run_with};

    #[test]
    fn supplies_that_take_no_energy_back() {
        // Candidates: +24V_A behind diode D1, +24V_B behind an ideal diode, +12V_C from a converter. +24V_D is behind a
        // diode with a stated energy that its capacitor cannot take; +24V_F can. Right: +24V_E with a brake resistor,
        // +24V_G with a TVS, +24V straight from a connector
        let sheet = "drv-24_braking_energy";
        let report = report_with(&Drv24, sheet, &with_project(sheet));
        let names = |found: &[crate::Finding]| -> Vec<String> {
            let mut all: Vec<String> = found.iter().map(|f| f.fingerprint.clone()).collect();
            all.sort();
            all
        };
        assert_eq!(names(&report.findings), ["DRV-24:net +24V_D"]);
        assert_eq!(
            names(&report.candidates),
            [
                "DRV-24:net +12V_C",
                "DRV-24:net +24V_A",
                "DRV-24:net +24V_B",
            ]
        );
    }

    #[test]
    fn bridges_by_their_description() {
        for (text, expected) in [
            ("dual h-bridge, 1.5 a", true),
            ("half-bridge with current sense", true),
            ("full-bridge motor driver with a buck regulator", true),
            ("isolated half-bridge converter", false),
            ("stereo class-d amplifier, full-bridge output", false),
            ("dual op-amp", false),
        ] {
            assert_eq!(is_load_bridge(text), expected, "{text}");
        }
    }

    #[test]
    fn a_candidate_needs_no_voltage() {
        // No rail of the board has a known voltage: D1 feeds the half-bridge of M1
        const P: &str = "passive";
        let design = netlist(&[
            (
                "J1",
                "Connector_Generic:Conn_01x02",
                "Supply",
                &[("Pin_1", P, "VIN"), ("Pin_2", P, "GND")],
            ),
            (
                "D1",
                "Device:D_Schottky",
                "D",
                &[("K", P, "VCC"), ("A", P, "VIN")],
            ),
            (
                "Q1",
                "Transistor_FET:Q_NMOS_GDS",
                "NMOS",
                &[("G", "input", "/HIGH"), ("D", P, "VCC"), ("S", P, "/OUT")],
            ),
            (
                "Q2",
                "Transistor_FET:Q_NMOS_GDS",
                "NMOS",
                &[("G", "input", "/LOW"), ("D", P, "/OUT"), ("S", P, "GND")],
            ),
            (
                "M1",
                "Motor:Motor_DC",
                "Motor",
                &[("+", P, "/OUT"), ("-", P, "GND")],
            ),
        ]);
        let report = run_with(&[&Drv24], &design, &RunOptions::default()).unwrap();
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        let found: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint.as_str())
            .collect();
        assert_eq!(found, ["DRV-24:net VCC"]);
    }
}
