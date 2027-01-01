//! `DRV-10` Gate drive beyond Vgs(max)

use super::drv_gate::{GateDrive, SAME_VOLTS, gate_drives, rated};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Drv10;

static META: CheckMeta = CheckMeta {
    id: "DRV-10",
    category: "DRV",
    severity: Severity::Error,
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
    overlaps: &[],
    params: &[],
};

impl Check for Drv10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET with its source on a rail or ground, straight or behind a shunt: the largest gate-source
    /// voltage of any known state, with the rails at their highest and a gate zener counted, against the rating in the
    /// part data. The voltage against the direction that turns it on also against the smaller rating of that direction,
    /// where the datasheet has one.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        gate_drives(cx)
            .iter()
            .filter_map(|gate| beyond(cx, gate).or_else(|| beyond_reverse(cx, gate)))
            .collect()
    }
}

/// Above the rating that holds for both directions, or for the one that turns the MOSFET on
fn beyond(cx: &Ctx, gate: &GateDrive) -> Option<Finding> {
    let peak = gate.vgs(cx)?.peak;
    // The other direction may have a smaller rating of its own
    let both_ways = rated(cx, gate.part, "vgs_reverse_max").is_none();
    let rated = rated(cx, gate.part, "vgs_max")?;
    let limit = rated.figure.max?;
    if peak <= limit + SAME_VOLTS {
        return None;
    }
    let name = &cx.board().part(gate.part).designator;
    let reached = format_si(peak, Unit::Volt);
    let f = gate
        .subjects(cx, cx.finding(&META))
        .message(format!(
            "{name} sees up to {reached} between gate and {} (gate set by {}), above its rating of {}{}",
            cx.board().net(gate.source).name,
            gate.driven_by(cx),
            if both_ways { "±" } else { "" },
            format_si(limit, Unit::Volt)
        ))
        .input(format!("{name}.vgs_peak"), reached);
    Some(
        rated
            .fact(f, &format!("{name} VGS(max)"), limit)
            .fix("a zener from gate to source with a resistor in the gate drive, a divider in the gate drive, or a MOSFET with a higher gate rating")
            .build(),
    )
}

/// Above the smaller rating of the direction that turns the MOSFET off
fn beyond_reverse(cx: &Ctx, gate: &GateDrive) -> Option<Finding> {
    let reverse = gate.reverse(cx)?;
    let rated = rated(cx, gate.part, "vgs_reverse_max")?;
    let limit = rated.figure.max?;
    if reverse <= limit + SAME_VOLTS {
        return None;
    }
    let name = &cx.board().part(gate.part).designator;
    let reached = format_si(reverse, Unit::Volt);
    let f = gate
        .subjects(cx, cx.finding(&META))
        .message(format!(
            "{name} sees up to {reached} between gate and {} in the direction that turns it off (gate set by {}), above its rating of {} for that direction",
            cx.board().net(gate.source).name,
            gate.driven_by(cx),
            format_si(limit, Unit::Volt)
        ))
        .input(format!("{name}.vgs_reverse"), reached);
    Some(
        rated
            .fact(f, &format!("{name} reverse VGS(max)"), limit)
            .fix("a smaller negative gate supply, or 0 V to turn the transistor off")
            .build(),
    )
}

inventory::submit!(Registered(&Drv10));

#[cfg(test)]
mod tests {
    #[test]
    fn gates_beyond_their_rating() {
        // Q1 a ±20 V PMOS on 24 V with its gate pulled to ground; Q7 an NMOS with its gate pulled to 24 V. Right: Q3
        // (a divider halves it), Q5 (a 12 V zener), Q2, Q4 and Q6, which pull the gates down.
        // Q8 has its gate pulled to 24 V and a shunt in its source, Q9 (right) its gate pulled to 3.3 V
        let found = crate::testing::fingerprints(&super::Drv10, "drv-10_gate_rating");
        assert_eq!(
            found,
            [
                "DRV-10:net /GATE1|part Q1",
                "DRV-10:net /GATE7|part Q7",
                "DRV-10:net /GATE8|part Q8"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn reverse_ratings() {
        // The EPC2001C stands 6 V one way and 4 V the other. Q1 is turned off with -5 V, Q3 (right) with -3.3 V
        let found = crate::testing::fingerprints(&super::Drv10, "drv-10_reverse_rating");
        assert_eq!(found, ["DRV-10:net /GATE1|part Q1"], "{found:?}");
    }

    #[test]
    fn a_rating_for_one_direction_is_not_told_for_both() {
        // 12 V on the gate of an EPC2001C: 6 V that way, 4 V the other
        let design = crate::testing::netlist(&[
            (
                "Q1",
                "Transistor_FET:Q_NMOS_GDS",
                "EPC2001C",
                &[
                    ("G", "input", "/GATE"),
                    ("D", "passive", "/LOAD"),
                    ("S", "passive", "GND"),
                ],
            ),
            (
                "R1",
                "Device:R",
                "1k",
                &[("~", "passive", "+12V"), ("~", "passive", "/GATE")],
            ),
        ]);
        let options = crate::RunOptions::default();
        let report = crate::run_with(&[&super::Drv10], &design, &options).unwrap();
        let [found] = &report.findings[..] else {
            panic!("one finding: {:#?}", report.findings);
        };
        assert!(
            found.message.ends_with("above its rating of 6 V"),
            "{}",
            found.message
        );
    }
}
