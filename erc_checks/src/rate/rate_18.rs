//! `RATE-18` Relay, solenoid or motor beyond its driver or coil rating

use super::diode_source::{Toward, rail_facts};
use super::rate_11_supply::{database, part_number};
use super::rate_18_coil::{MARGIN, voltage};
use super::rate_18_driver::{Driver, drivers, pad_net};
use crate::component::SAME_REL;
use crate::losses::{Stated, about, net_current};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rate18;

static META: CheckMeta = CheckMeta {
    id: "RATE-18",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: MARGIN,
        default: 0.1,
        unit: "",
        doc: "how far a relay coil's voltage has to be above its pick-up voltage, as a fraction",
        choices: &[],
    }],
};

impl Check for Rate18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each net that switches relay coils of known resistance, or that a relay, a solenoid or a motor of stated
    /// current sits on: the current against the rating of the transistor or the IC pin that switches it, the currents
    /// that all pins of a driver sink against its limit for their sum, and the voltage across the coils against what
    /// they need and stand
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let coils = coils(cx);
        let mut nets: BTreeSet<NetId> = coils.keys().copied().collect();
        nets.extend(stated_nets(cx));
        let mut out = Vec::new();
        let mut sunk: BTreeMap<PartId, Vec<Load>> = BTreeMap::new();
        let mut supplied: BTreeMap<(PartId, NetId), &Coil> = BTreeMap::new();
        for net in nets {
            let coils = coils.get(&net).map(Vec::as_slice).unwrap_or_default();
            for driver in drivers(cx, net) {
                for coil in coils {
                    if let Some(supply) = supply_across(cx, coil.fixed, &driver) {
                        supplied.entry((coil.part, supply)).or_insert(coil);
                    }
                }
                let Some(load) = load(cx, net, coils, &driver) else {
                    continue;
                };
                out.extend(judge(cx, net, coils, &driver, &load));
                if let Driver::Pin(pin) = driver
                    && cx.pins().drive(pin) == Some(Drive::OpenDrain)
                {
                    sunk.entry(cx.board().pin(pin).part).or_default().push(load);
                }
            }
        }
        out.extend(
            sunk.iter()
                .filter_map(|(part, loads)| total(cx, *part, loads)),
        );
        for ((_, supply), coil) in supplied {
            out.extend(voltage(cx, &META, coil, supply));
        }
        out
    }
}

/// A relay coil with one end on a rail or a ground
pub(super) struct Coil {
    pub part: PartId,
    ohms: Figure,
    /// The voltage at which it has pulled in for certain
    pub pick_up: Option<Figure>,
    /// The highest voltage across it
    pub highest: Option<Figure>,
    pub source: Provenance,
    fixed: NetId,
}

/// The coils by the net they are switched at
fn coils(cx: &Ctx) -> BTreeMap<NetId, Vec<Coil>> {
    let mut out: BTreeMap<NetId, Vec<Coil>> = BTreeMap::new();
    let power = cx.power();
    for part in cx.view().fitted_components() {
        let Some(entry) = cx.part_data().get(part) else {
            continue;
        };
        for coil in &entry.data.coils {
            let ends = coil.pads.each_ref().map(|pad| pad_net(cx, part, pad));
            let [Some((_, a)), Some((_, b))] = ends else {
                continue;
            };
            let (switched, fixed) = match (power.is_power_net(a), power.is_power_net(b)) {
                (false, true) => (a, b),
                (true, false) => (b, a),
                _ => continue,
            };
            out.entry(switched).or_default().push(Coil {
                part,
                ohms: coil.ohms.clone(),
                pick_up: coil.pick_up.clone(),
                highest: coil.voltage.clone(),
                source: database(entry),
                fixed,
            });
        }
    }
    out
}

/// The relays, solenoids and motors on a net
fn loads_on(cx: &Ctx, net: NetId) -> BTreeSet<PartId> {
    net_pins(cx.board(), net)
        .map(|p| cx.board().pin(p).part)
        .filter(|p| cx.fitted(*p))
        .filter(|p| {
            matches!(
                cx.classes().get(*p),
                PartClass::Relay | PartClass::Solenoid | PartClass::Motor
            )
        })
        .collect()
}

/// The nets between a load and its driver with a current of their own in the project file
fn stated_nets(cx: &Ctx) -> BTreeSet<NetId> {
    let b = cx.board();
    cx.view()
        .fitted_components()
        .flat_map(|part| &b.part(part).pins)
        .filter_map(|pin| b.pin(*pin).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .filter(|net| net_current(cx, *net).is_some() && !loads_on(cx, *net).is_empty())
        .collect()
}

/// What a net's loads draw
struct Load {
    parts: BTreeSet<PartId>,
    amperes: f64,
    stated: Option<Stated>,
    /// The supply across the coils, when the current is computed
    supply: Option<NetId>,
}

/// The supply across a coil while the driver is on, `fixed` the coil's own end
fn supply_across(cx: &Ctx, fixed: NetId, driver: &Driver) -> Option<NetId> {
    let power = cx.power();
    let supply = match (power.is_ground(fixed), driver) {
        (true, Driver::Transistor { far, .. }) => *far,
        (true, Driver::Pin(pin)) => cx.pins().get(*pin)?.supply.as_ref()?.value,
        (false, _) => fixed,
    };
    // A transistor to the coil's own end only shorts the coil
    if let Some(far) = driver.far()
        && (!power.is_power_net(far) || power.is_ground(far) == power.is_ground(fixed))
    {
        return None;
    }
    Some(supply)
}

fn load(cx: &Ctx, net: NetId, coils: &[Coil], driver: &Driver) -> Option<Load> {
    if let Some(stated) = net_current(cx, net) {
        let mut parts = loads_on(cx, net);
        parts.extend(coils.iter().map(|c| c.part));
        return Some(Load {
            parts,
            amperes: stated.amperes,
            stated: Some(stated),
            supply: None,
        });
    }
    let fixed = coils.first()?.fixed;
    if coils.iter().any(|c| c.fixed != fixed) {
        return None;
    }
    let supply = supply_across(cx, fixed, driver)?;
    let volts = cx.power_tree().volts_max(supply)?;
    let amperes = coils
        .iter()
        .map(|c| Some(volts / c.ohms.min.or(c.ohms.typ)?))
        .sum::<Option<f64>>()?;
    Some(Load {
        parts: coils.iter().map(|c| c.part).collect(),
        amperes,
        stated: None,
        supply: Some(supply),
    })
}

/// The loads on all outputs of a driver, on at once, against the limit for the current it sinks in total. A load whose
/// current is not known is left out, so the sum is the least it can be.
fn total(cx: &Ctx, part: PartId, loads: &[Load]) -> Option<Finding> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get("io_sink_total")?;
    let limit = figure.max?;
    let amperes: f64 = loads.iter().map(|l| l.amperes).sum();
    if loads.len() < 2 || amperes <= limit * (1.0 + SAME_REL) {
        return None;
    }
    let reference = &cx.board().part(part).designator;
    let parts: BTreeSet<PartId> = loads.iter().flat_map(|l| l.parts.iter().copied()).collect();
    let rated = format_si(limit, Unit::Ampere);
    let mut finding = cx
        .finding(&META)
        .part(part)
        .related_parts(parts.iter().copied());
    for load in loads {
        if let Some(stated) = &load.stated {
            finding = stated.state(cx, finding);
        }
    }
    let supplies: BTreeSet<NetId> = loads.iter().filter_map(|l| l.supply).collect();
    finding = rail_facts(cx, finding, supplies.into_iter().map(|n| (n, Toward::High)));
    Some(
        finding
            .message(format!(
                "{reference} ({}) sinks {} with {} on at once, and all its outputs together may sink {rated}",
                part_number(cx, part),
                about(amperes, Unit::Ampere),
                designators(cx, parts.iter().copied())
            ))
            .fact(
                format!("{reference} highest total current"),
                format!("{rated} ({})", figure.doc),
                database(entry),
            )
            .input("amperes", amperes)
            .input("io_sink_total", limit)
            .fix("fewer loads on the driver, or a second driver; waive it if the firmware never turns all of them on at once")
            .build(),
    )
}

fn judge(cx: &Ctx, net: NetId, coils: &[Coil], driver: &Driver, load: &Load) -> Option<Finding> {
    let limit = driver.limit(cx)?;
    if load.amperes <= limit.value * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let many = load.parts.len() > 1;
    let who = designators(cx, load.parts.iter().copied());
    let draws = match (&load.stated, load.supply) {
        (Some(stated), _) => format!(
            "{who} {} the {}",
            if many { "draw" } else { "draws" },
            stated.describe(cx)
        ),
        (None, Some(supply)) => format!(
            "{who} {} up to {} from {}",
            if many { "draw" } else { "draws" },
            about(load.amperes, Unit::Ampere),
            b.net(supply).name
        ),
        (None, None) => return None,
    };
    let name = match driver {
        Driver::Transistor { part, .. } => {
            format!("{} ({})", b.part(*part).designator, part_number(cx, *part))
        }
        Driver::Pin(pin) => pin_list(cx, &[*pin]),
    };
    let rated = format_si(limit.value, Unit::Ampere);
    let finding = cx
        .finding(&META)
        .parts(load.parts.iter().copied())
        .related_nets([net]);
    let mut finding = match driver {
        Driver::Transistor { part, .. } => finding.part(*part),
        Driver::Pin(pin) => finding.pin(*pin),
    }
    .message(format!(
        "{draws} through {name}, which is rated for {rated}"
    ));
    if let Some(stated) = &load.stated {
        finding = stated.state(cx, finding);
    } else {
        finding = rail_facts(cx, finding, load.supply.map(|n| (n, Toward::High)));
        for coil in coils {
            let reference = &b.part(coil.part).designator;
            let ohms = coil.ohms.min.or(coil.ohms.typ)?;
            finding = finding
                .fact(
                    format!("{reference} coil resistance"),
                    format!("{} ({})", format_si(ohms, Unit::Ohm), coil.ohms.doc),
                    coil.source.clone(),
                )
                .input(format!("{reference}.coil_ohms"), ohms);
        }
    }
    let value = if limit.doc.is_empty() {
        rated
    } else {
        format!("{rated} ({})", limit.doc)
    };
    Some(
        finding
            .fact(format!("{name} rated current"), value, limit.source)
            .input("rated_current", limit.value)
            .fix("a transistor or driver channel rated for the current, with a freewheeling diode for the coil")
            .build(),
    )
}

inventory::submit!(Registered(&Rate18));

#[cfg(test)]
mod tests {
    use super::Rate18;

    #[test]
    fn coils_and_motors_on_weak_drivers() {
        // K1: 31 mA at an MCU pin of 20 mA; M1: 1.2 A stated at a 200 mA transistor; M3: 700 mA stated at a 500 mA
        // driver channel. Right or not judged: K2 (31 mA at a driver channel), K3 (31 mA at a 200 mA transistor), M2
        // (no stated current), K4 (two outputs side by side), K5 (no coil data)
        let found = crate::testing::fingerprints(&Rate18, "rate-18_load_current");
        assert_eq!(
            found,
            [
                "RATE-18:part K1|pin U1.3",
                "RATE-18:part M1|part Q2",
                "RATE-18:part M3|pin U2.16",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn transistors_of_one_package() {
        // Q1 has two transistors of 180 mA: one switches M1 with a stated 400 mA, the other K1 with 31 mA. Not judged:
        // Q2, whose two transistors share M2
        let found = crate::testing::fingerprints(&Rate18, "rate-18_dual_transistors");
        assert_eq!(found, ["RATE-18:part M1|part Q1"], "{found:?}");
    }

    #[test]
    fn coils_on_the_wrong_supply() {
        // K1: a 5 V relay on 3.3 V; K2: a 5 V relay on 12 V; K6: a 12 V relay of at most 12.6 V on a battery of 10.5 V
        // to 14 V. Right or not judged: K3 (5 V on 5 V), K4 (12 V on 12 V), K5 (a relay that stands 20.4 V, on the
        // battery), K7 (no coil data)
        let found = crate::testing::fingerprints(&Rate18, "rate-18_coil_voltage");
        assert_eq!(
            found,
            [
                "RATE-18:net +12V|part K2",
                "RATE-18:net +3V3|part K1",
                "RATE-18:net +BATT|part K6",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_recommended_coil_voltage_is_no_limit_in_words() {
        // The highest voltage of an EC2 relay is the recommended one, not a maximum rating
        let report = crate::testing::report_with(
            &Rate18,
            "rate-18_coil_voltage",
            &crate::testing::with_project("rate-18_coil_voltage"),
        );
        let told = "that its datasheet gives for the coil";
        let found = report.findings.iter().filter(|f| f.message.contains(told));
        assert_eq!(found.count(), 2);
    }

    #[test]
    fn all_outputs_of_an_array() {
        // U1 sinks 7 times 400 mA, its limit is 2.5 A; U2 sinks 6 times 400 mA
        let found = crate::testing::fingerprints(&Rate18, "rate-18_array_total");
        assert_eq!(found, ["RATE-18:part U1"], "{found:?}");
    }
}
