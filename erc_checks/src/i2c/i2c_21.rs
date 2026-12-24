//! `I2C-21` I2C bus capacitance over 400 pF

use super::i2c_capacitance::{
    BUS_SPEED, CABLE_CAPACITANCE, Mode, PIN_CAPACITANCE, TRACE_CAPACITANCE, assumed, breakdown,
    mode, networks, picofarads,
};
use super::{lines, names};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::i2c::BusIdx;
use erc_analysis::i2c_capacitance::{LineCapacitance, SegmentCapacitance};
use erc_model::PartId;
use std::collections::BTreeSet;

pub struct I2c21;

static META: CheckMeta = CheckMeta {
    id: "I2C-21",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &[],
    params: &[
        BUS_SPEED,
        PIN_CAPACITANCE,
        TRACE_CAPACITANCE,
        CABLE_CAPACITANCE,
    ],
};

impl Check for I2c21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Direct segments (buses joined by ties) with a line whose estimated capacitance is over the limit of the bus
    /// mode; and the segments on the sides of pass transistors, each within the limit and together over it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mode = mode(cx, &META);
        let mut out = Vec::new();
        for network in networks(cx, &META) {
            let alone: Vec<Finding> = network
                .sides
                .iter()
                .filter_map(|s| finding(cx, s.segment, &s.capacitance, &BTreeSet::new(), &mode))
                .collect();
            if alone.is_empty()
                && network.sides.len() > 1
                && let Some(sum) = network.capacitance()
            {
                out.extend(finding(cx, &network.buses(), &sum, &network.through, &mode));
            }
            out.extend(alone);
        }
        out
    }
}

/// The finding on `buses` when a line of theirs is over the limit. `through` are the pass transistors that join
/// them, when it takes more than one segment to get there.
fn finding(
    cx: &Ctx,
    buses: &BTreeSet<BusIdx>,
    capacitance: &SegmentCapacitance,
    through: &BTreeSet<PartId>,
    mode: &Mode,
) -> Option<Finding> {
    let max = mode.capacitance_max;
    let over: Vec<(&str, &LineCapacitance)> =
        [("SCL", &capacitance.scl), ("SDA", &capacitance.sda)]
            .into_iter()
            .filter(|(_, line)| line.total() > max)
            .collect();
    if over.is_empty() {
        return None;
    }
    let shown: Vec<String> = over
        .iter()
        .map(|(name, line)| format!("{} on {name}", picofarads(line.total())))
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
        .nets(buses.iter().flat_map(|i| lines(&cx.i2c().buses[*i])))
        .related_parts(through.iter().copied())
        .message(format!(
            "I2C bus {}{joined}: an estimated {}, over the {} allowed at {}",
            names(cx, buses),
            shown.join(" and "),
            picofarads(max),
            mode.speed
        ));
    for (name, line) in &over {
        f = f.related_parts(line.capacitors.iter().copied()).fact(
            format!("{name} capacitance"),
            breakdown(cx, line),
            assumed(),
        );
    }
    Some(
        f.fact(
            BUS_SPEED.name,
            mode.speed,
            cx.param_source(&META, BUS_SPEED.name),
        )
        .fix("split the bus with a buffer (TI SCPA054), put fewer devices on it, shorten it, or remove capacitors from the lines")
        .build(),
    )
}

inventory::submit!(Registered(&I2c21));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};
    use crate::{Confidence, RunOptions};

    #[test]
    fn over_the_limit() {
        // /I2C1 has 470 pF capacitors on its lines, /I2C3 three devices and the project's 380 pF cable; /I2C2 has
        // 100 pF capacitors, /I2C4 one device and the cable. Q1 and Q2 join /I2C5 (220 pF) and /I2C6 (220 pF),
        // Q3 and Q4 /I2C7 (120 pF) and /I2C8 (120 pF)
        let case = "i2c-21_bus_capacitance";
        assert_eq!(
            fingerprints(&super::I2c21, case),
            [
                "I2C-21:net /SCL1|net /SDA1",
                "I2C-21:net /SCL3|net /SDA3",
                "I2C-21:net /SCL5|net /SCL6|net /SDA5|net /SDA6"
            ]
        );
        let report = report_with(&super::I2c21, case, &with_project(case));
        assert!(
            report
                .findings
                .iter()
                .all(|f| f.confidence == Confidence::Estimate)
        );
        let joined = |m: &str| {
            m.contains("pass transistors of Q1 and Q2")
                && m.contains("440 pF on SCL and 440 pF on SDA")
        };
        assert!(
            report.findings.iter().any(|f| joined(&f.message)),
            "{:?}",
            report.findings
        );
        assert_eq!(
            fingerprints_with(&super::I2c21, case, &RunOptions::default()),
            [
                "I2C-21:net /SCL1|net /SDA1",
                "I2C-21:net /SCL5|net /SCL6|net /SDA5|net /SDA6"
            ],
            "no cable without the project file"
        );
    }

    #[test]
    fn fast_mode_plus_allows_550_pf() {
        // /I2C1 is at 490 pF, /I2C5 and /I2C6 together at 440 pF
        let mut opts = RunOptions::default();
        opts.config.set_text("i2c.bus_speed", "1M").unwrap();
        let case = "i2c-21_bus_capacitance";
        assert!(fingerprints_with(&super::I2c21, case, &opts).is_empty());
    }
}
