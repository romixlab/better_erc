//! `DRV-20` Rds(on) only specified above the available gate voltage

use super::designators;
use super::drv_1::too_low;
use super::drv_driver::{GateDriver, gate_drivers};
use super::drv_gate::{GateDrive, SAME_VOLTS, gate_drives, rated};
use crate::meta::*;
use crate::required::joined;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::{PartClass, PartId, Unit};
use std::collections::BTreeSet;

pub struct Drv20;

static META: CheckMeta = CheckMeta {
    id: "DRV-20",
    category: "DRV",
    severity: Severity::Warning,
    tier: Tier::Mid,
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
    ],
    overlaps: &["DRV-1"],
    params: &[
        Param {
            name: "drive_tolerance",
            default: 0.1,
            unit: "",
            doc: "how far the drive may be below the gate voltage RDS(on) is specified at, as a fraction of it",
            choices: &[],
        },
        Param {
            name: "load_ohms",
            default: 100.0,
            unit: "Ω",
            doc: "a resistor from the drain to a rail or ground of at least this limits the current so far that RDS(on) does not matter",
            choices: &[],
        },
    ],
};

impl Check for Drv20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET that switches a load, with its source on a rail or ground, straight or behind a shunt: the
    /// largest gate-source voltage its drivers give it, against the lowest one its on-resistance is specified at. One
    /// whose drive does not clear the threshold is `DRV-1`'s. Then the gate drivers that still work on a supply below
    /// that voltage, as candidates: whether the supply stays there is not in the schematic.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let tolerance = cx.param(&META, "drive_tolerance");
        let drives = gate_drives(cx);
        let drivers = gate_drivers(cx);
        let low = drivers.iter().filter_map(|d| low_lockout(cx, d, tolerance));
        drives
            .iter()
            .filter_map(|gate| {
                if !gate.complete
                    || !switches_load(cx, gate)
                    || too_low(cx, gate).is_some()
                    || gate.starved_high_side(cx).is_some()
                {
                    return None;
                }
                let on = gate.vgs(cx)?.on;
                let rated = rated(cx, gate.part, "rds_on_vgs")?;
                let specified = rated.figure.min?;
                if on <= SAME_VOLTS || on >= specified * (1.0 - tolerance) {
                    return None;
                }
                let b = cx.board();
                let name = &b.part(gate.part).designator;
                let drive = format_si(on, Unit::Volt);
                let f = gate
                    .subjects(cx, cx.finding(&META))
                    .message(format!(
                        "{name} switches {} with {drive} between gate and source from {}, but its RDS(on) is specified from {} up",
                        b.net(gate.drain).name,
                        gate.driven_by(cx),
                        format_si(specified, Unit::Volt)
                    ))
                    .input(format!("{name}.vgs_on"), drive);
                Some(
                    rated
                        .fact(f, &format!("{name} lowest VGS of RDS(on)"), specified)
                        .fix("a MOSFET with RDS(on) specified at this drive, or a higher gate voltage")
                        .build(),
                )
            })
            .chain(low)
            .collect()
    }
}

/// A gate driver whose undervoltage lockout lets it switch a MOSFET with less than the gate voltage that its
/// on-resistance is specified from
fn low_lockout(cx: &Ctx, driver: &GateDriver, tolerance: f64) -> Option<Finding> {
    let b = cx.board();
    let lockout = rated(cx, driver.part, "gate_uvlo")?;
    // A typical threshold is no limit, and the message says so
    let (stops, typically) = match (lockout.figure.min, lockout.figure.typ) {
        (Some(lowest), _) => (lowest, ""),
        (None, typical) => (typical?, ", its typical lockout"),
    };
    let outputs = driver.outputs.iter().filter_map(|p| b.pin(*p).net);
    let nets = joined(cx, outputs, true);
    let gates = nets
        .iter()
        .filter(|n| !cx.power().is_power_net(**n))
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| cx.pins().what(*p) == Some(PinUse::Gate))
        .map(|p| b.pin(p).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_mosfet());
    let parts: BTreeSet<PartId> = gates.collect();
    let specified = |part: &PartId| {
        let least = rated(cx, *part, "rds_on_vgs")?.figure.min?;
        (stops < least * (1.0 - tolerance)).then_some((*part, least))
    };
    let starved: Vec<(PartId, f64)> = parts.iter().filter_map(specified).collect();
    let (worst, least) = starved.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let name = &b.part(driver.part).designator;
    let needs = rated(cx, worst, "rds_on_vgs")?;
    let worst = &b.part(worst).designator;
    let finding = cx
        .finding(&META)
        .part(driver.part)
        .related_parts(starved.iter().map(|(part, _)| *part))
        .message(format!(
            "{name} may still switch {} when its supply has dropped to {}{typically}, but RDS(on) is specified from {} up: at such a supply it may be much higher",
            designators(cx, starved.iter().map(|(part, _)| *part)),
            format_si(stops, Unit::Volt),
            format_si(least, Unit::Volt),
        ));
    let finding = lockout.fact(finding, &format!("{name} undervoltage lockout"), stops);
    let finding = needs.fact(finding, &format!("{worst} lowest VGS of RDS(on)"), least);
    Some(
        finding
            .fix("a driver with a higher undervoltage lockout, an enable from a supervisor of the driver's supply, or a MOSFET with RDS(on) specified at the lockout voltage")
            .candidate()
            .build(),
    )
}

/// Whether the drain carries a load current: it is a rail, or has a winding, a fuse, an IC's supply pin, a load a
/// connector's internals state, or a small resistor to a rail or ground on it
fn switches_load(cx: &Ctx, gate: &GateDrive) -> bool {
    let b = cx.board();
    let power = cx.power();
    let load_ohms = cx.param(&META, "load_ohms");
    power.is_rail(gate.drain)
        || cx.conduction().edges_at(gate.drain).any(|e| {
            matches!(e.element, Element::Resistor(Some(ohms)) if ohms < load_ohms)
                && power.is_power_net(e.far(gate.drain))
        })
        || net_pins(b, gate.drain).any(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            cx.fitted(part)
                && (class.is_fuse()
                    || matches!(
                        class,
                        PartClass::Relay
                            | PartClass::Motor
                            | PartClass::Solenoid
                            | PartClass::Inductor
                            | PartClass::FerriteBead
                            | PartClass::Transformer
                    )
                    || (class.is_ic() && cx.pins().what(p) == Some(PinUse::Supply))
                    || b.internals.role(p).is_some_and(|r| r.inductive))
        })
}

inventory::submit!(Registered(&Drv20));

#[cfg(test)]
mod tests {
    #[test]
    fn on_resistance_not_specified() {
        // Q1 a relay on a MOSFET specified at 10 V, driven with 3.3 V; Q4 a 4.5 V PMOS that switches 3.3 V. Right: Q2
        // (specified at 1.5 V), Q3 (the part of Q1, on a 10 kΩ pull-up), Q5 (does not reach its threshold: DRV-1).
        // Q6 is Q1 again with a shunt in its source, Q7 (right) the part of Q2 with a shunt
        let found = crate::testing::fingerprints(&super::Drv20, "drv-20_on_resistance");
        assert_eq!(
            found,
            [
                "DRV-20:net /GATE1|part Q1",
                "DRV-20:net /GATE4|part Q4",
                "DRV-20:net /GATE6|part Q6"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn drivers_with_a_low_lockout() {
        // U1 works down to 3.45 V and drives a MOSFET specified at 10 V. Right: U2 drives one specified at 2.5 V
        let sheet = "drv-20_driver_lockout";
        let report =
            crate::testing::report_with(&super::Drv20, sheet, &crate::RunOptions::default());
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        let found: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint.as_str())
            .collect();
        assert_eq!(found, ["DRV-20:part U1"]);
        // The datasheet of the UCC27517A gives the lowest threshold
        assert!(!report.candidates[0].message.contains("typical"));
    }

    #[test]
    fn a_typical_lockout_is_named_as_typical() {
        // The datasheet of the UCC27211A gives the falling threshold by typical values only
        const P: &str = "passive";
        let design = crate::testing::netlist(&[
            (
                "U1",
                "Driver_FET:UCC27211A",
                "UCC27211A",
                &[
                    ("LO", "output", "/GATE"),
                    ("VSS", "power_in", "GND"),
                    ("VDD", "power_in", "+12V"),
                ],
            ),
            (
                "Q1",
                "Transistor_FET:Q_NMOS_GSD",
                "PSMN4R8-100BSE",
                &[("G", "input", "/GATE"), ("S", P, "GND"), ("D", P, "/LOAD")],
            ),
        ]);
        let options = crate::RunOptions::default();
        let report = crate::run_with(&[&super::Drv20], &design, &options).unwrap();
        let messages: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.message.as_str())
            .collect();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("dropped to 5.6 V, its typical lockout")),
            "{messages:?}"
        );
    }
}
