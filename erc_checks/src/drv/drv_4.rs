//! `DRV-4` Several gates on one driver: charge-pump capacity

use super::designators;
use super::drv_gate::{Fet, fet};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::class::Channel;
use erc_model::part_data::Figure;
use erc_model::{NetId, NetKind, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Drv4;

/// The names of the pin of an ideal-diode controller that senses the anode
const ANODE_NAMES: &[&str] = &["IN", "VIN", "ANODE"];

static META: CheckMeta = CheckMeta {
    id: "DRV-4",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "turn_on_max",
            default: 1e-3,
            unit: "s",
            doc: "the longest time that the driver's current may take to charge all of its gates",
            choices: &[],
        },
        Param {
            name: "ideal_diode_turn_on_max",
            default: 10e-3,
            unit: "s",
            doc: "the same time for an ideal-diode controller, whose load current flows in the body diodes meanwhile",
            choices: &[],
        },
        Param {
            name: "load_share_max",
            default: 0.5,
            unit: "",
            doc: "the largest share of the driver's lowest current that the resistors at the gates may take",
            choices: &[],
        },
        Param {
            name: "gate_resistor_max",
            default: 1e3,
            unit: "ohm",
            doc: "the largest resistor between the driver and a gate that counts as a gate resistor",
            choices: &[],
        },
    ],
};

/// A figure of a part with its place in the datasheet
struct Known {
    part: PartId,
    value: f64,
    /// The lowest value the datasheet states
    least: f64,
    doc: String,
}

impl Known {
    fn of(cx: &Ctx, part: PartId, key: &str) -> Option<Known> {
        let figure = cx.part_data().get(part)?.data.figures.get(key)?;
        let value = nominal(figure)?;
        Some(Known {
            part,
            value,
            least: figure.min.unwrap_or(value),
            doc: figure.doc.clone(),
        })
    }

    fn source(&self) -> Provenance {
        Provenance::Datasheet {
            doc: self.doc.clone(),
        }
    }
}

fn nominal(figure: &Figure) -> Option<f64> {
    figure.typ.or(figure.max).or(figure.min)
}

/// The gates on one output of a charge-pump driver
struct Gates {
    pin: PinId,
    nets: BTreeSet<NetId>,
    fets: Vec<Fet>,
}

/// A resistor that takes current from the gates while they are on
struct Pull {
    part: PartId,
    ohms: f64,
    amps: f64,
}

impl Check for Drv4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The outputs of the parts whose data gives the current of a charge pump into a gate, with at least two MOSFETs:
    /// the time that current takes to charge all gates, and what the resistors from the gates to their sources or to
    /// ground take of it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter_map(|part| Some((part, Known::of(cx, part, "gate_current")?)))
            .flat_map(|(part, pump)| {
                outputs(cx, part)
                    .iter()
                    .filter_map(|gates| judge(cx, gates, &pump))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// The pins of a part that drive two gates or more, those on one net once
fn outputs(cx: &Ctx, part: PartId) -> Vec<Gates> {
    let b = cx.board();
    let mut seen: BTreeSet<NetId> = BTreeSet::new();
    let mut out = Vec::new();
    for &pin in &b.part(part).pins {
        let Some(net) = b.pin(pin).net else { continue };
        let control = matches!(cx.pins().drive(pin), Some(Drive::Input | Drive::OpenDrain))
            || matches!(
                cx.pins().what(pin),
                Some(PinUse::Supply | PinUse::Ground | PinUse::PowerGood | PinUse::Interrupt)
            );
        let live = b.net(net).kind != NetKind::Unconnected && !cx.power().is_power_net(net);
        if control || !live || !seen.insert(net) {
            continue;
        }
        let nets = gate_nets(cx, net);
        let mut found: BTreeSet<(PartId, NetId, NetId)> = BTreeSet::new();
        let fets: Vec<Fet> = cx
            .conduction()
            .edges
            .iter()
            .filter_map(|e| fet(cx, e))
            .filter(|f| nets.contains(&f.gate) && found.insert((f.part, f.gate, f.source)))
            .collect();
        if fets.len() > 1 {
            out.push(Gates { pin, nets, fets });
        }
    }
    out
}

/// The net of an output and those behind gate resistors
fn gate_nets(cx: &Ctx, start: NetId) -> BTreeSet<NetId> {
    let ohms_max = cx.param(&META, "gate_resistor_max");
    let mut nets = BTreeSet::from([start]);
    let mut open = vec![start];
    while let Some(net) = open.pop() {
        for edge in cx.conduction().edges_at(net) {
            let series = match edge.element {
                Element::Resistor(Some(ohms)) => ohms <= ohms_max,
                Element::Short | Element::Ferrite => true,
                _ => false,
            };
            let far = edge.far(net);
            if series && !cx.power().is_power_net(far) && nets.insert(far) {
                open.push(far);
            }
        }
    }
    nets
}

fn judge(cx: &Ctx, gates: &Gates, pump: &Known) -> Option<Finding> {
    let charges: Vec<Known> = gates
        .fets
        .iter()
        .filter_map(|f| Known::of(cx, f.part, "gate_charge"))
        .collect();
    let charge: f64 = charges.iter().map(|c| c.value).sum();
    let drive = Known::of(cx, pump.part, "gate_drive");
    let pulls = drive
        .as_ref()
        .map(|d| pulls(cx, gates, d.value))
        .unwrap_or_default();
    let load: f64 = pulls.iter().map(|p| p.amps).sum();
    let seconds = charge / pump.value;
    let limit = if is_ideal_diode(cx, gates, pump.part) {
        "ideal_diode_turn_on_max"
    } else {
        "turn_on_max"
    };
    let slow = seconds > cx.param(&META, limit);
    // The resistors take their current for good, so the weakest pump has to supply it
    let loaded = load > cx.param(&META, "load_share_max") * pump.least;
    (slow || loaded).then(|| {
        let slow = slow.then_some((seconds, charges.as_slice()));
        let loaded = drive.filter(|_| loaded).map(|d| (d, pulls.as_slice()));
        finding(cx, gates, pump, slow, loaded)
    })
}

/// Whether the controller has its input or supply on the sources of all its N-channel MOSFETs: their body diodes then
/// carry the load current until the gates are up. A switch has its supply on the drains.
fn is_ideal_diode(cx: &Ctx, gates: &Gates, controller: PartId) -> bool {
    let b = cx.board();
    let inputs: BTreeSet<NetId> = b
        .part(controller)
        .pins
        .iter()
        .filter(|pin| {
            cx.pins().what(**pin) == Some(PinUse::Supply)
                || ANODE_NAMES
                    .iter()
                    .any(|name| b.pin(**pin).name.eq_ignore_ascii_case(name))
        })
        .filter_map(|pin| b.pin(*pin).net)
        .collect();
    gates
        .fets
        .iter()
        .all(|f| f.channel == Channel::N && inputs.contains(&f.source))
}

/// The resistors that pull the gates to their sources or to ground, with the current each takes at `drive` volts of
/// gate drive
fn pulls(cx: &Ctx, gates: &Gates, drive: f64) -> Vec<Pull> {
    let sources: BTreeSet<NetId> = gates.fets.iter().map(|f| f.source).collect();
    let source_volts = sources.first().and_then(|n| cx.power_tree().volts(*n));
    let mut out = Vec::new();
    for net in &gates.nets {
        for edge in cx.conduction().edges_at(*net) {
            let far = edge.far(*net);
            let Element::Resistor(Some(ohms)) = edge.element else {
                continue;
            };
            let volts = if sources.contains(&far) {
                drive
            } else if cx.power().is_ground(far) {
                drive + source_volts.unwrap_or(0.0)
            } else {
                continue;
            };
            if ohms > 0.0 {
                out.push(Pull {
                    part: edge.part,
                    ohms,
                    amps: volts / ohms,
                });
            }
        }
    }
    out
}

fn finding(
    cx: &Ctx,
    gates: &Gates,
    pump: &Known,
    slow: Option<(f64, &[Known])>,
    loaded: Option<(Known, &[Pull])>,
) -> Finding {
    let b = cx.board();
    let pin = pin_list(cx, &[gates.pin]);
    let name = |part: PartId| &b.part(part).designator;
    let fets: BTreeSet<PartId> = gates.fets.iter().map(|f| f.part).collect();
    let current = format_si(pump.value, Unit::Ampere);
    let mut f = cx
        .finding(&META)
        .pin(gates.pin)
        .parts(fets.iter().copied())
        .fact(
            format!("{} gate current", name(pump.part)),
            &current,
            pump.source(),
        )
        .input("gate current", pump.value);
    let mut reasons = Vec::new();
    if let Some((seconds, charges)) = slow {
        let total: f64 = charges.iter().map(|c| c.value).sum();
        reasons.push(format!(
            "it takes {} ms to charge their {} nC",
            rounded(seconds * 1e3),
            rounded(total * 1e9)
        ));
        for charge in charges {
            let who = name(charge.part);
            f = f
                .fact(
                    format!("{who} gate charge"),
                    format!("{} nC", rounded(charge.value * 1e9)),
                    charge.source(),
                )
                .input(format!("{who}.gate charge"), charge.value);
        }
    }
    if let Some((drive, pulls)) = loaded {
        let parts: BTreeSet<PartId> = pulls.iter().map(|p| p.part).collect();
        let amps: f64 = pulls.iter().map(|p| p.amps).sum();
        reasons.push(format!(
            "{} take{} {} at full gate voltage, of {} that the driver gives at least",
            designators(cx, parts.iter().copied()),
            if parts.len() == 1 { "s" } else { "" },
            format_si(amps, Unit::Ampere),
            format_si(pump.least, Unit::Ampere)
        ));
        f = f
            .related_parts(parts)
            .fact(
                format!("{} gate drive", name(pump.part)),
                format_si(drive.value, Unit::Volt),
                drive.source(),
            )
            .input("lowest gate current", pump.least)
            .input("gate drive", drive.value);
        for pull in pulls {
            f = f.input(name(pull.part), pull.ohms);
        }
    }
    f.message(format!(
        "{pin} gives {current} to the gates of {}: {}",
        designators(cx, fets),
        reasons.join(", and ")
    ))
    .fix("a driver with a stronger charge pump, fewer MOSFETs with a lower gate charge, or larger resistors at the gates")
    .build()
}

fn rounded(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

inventory::submit!(Registered(&Drv4));

#[cfg(test)]
mod tests {
    #[test]
    fn gates_on_a_charge_pump() {
        // U7 charges seven large gates with 32 µA in 10.5 ms, U8 two in 3 ms as a switch, not as an ideal diode. U2
        // has 100 kΩ from each of two small gates to the source, U5 a 1 MΩ that takes 12 µA of the 20 µA it gives at
        // least. Right: U1 (3 ms as an ideal diode), U3 (one MOSFET), U4 (two small gates), U6 (2.2 MΩ)
        let found = crate::testing::fingerprints(&super::Drv4, "drv-4_charge_pump_gates");
        assert_eq!(
            found,
            [
                "DRV-4:part Q12|part Q13|part Q14|part Q15|part Q16|part Q17|part Q18|pin U7.5",
                "DRV-4:part Q19|part Q20|pin U8.5",
                "DRV-4:part Q3|part Q4|pin U2.5",
                "DRV-4:part Q8|part Q9|pin U5.5"
            ],
            "{found:?}"
        );
    }
}
