//! `SHORT-7` IO pins shorted together

use super::{drives, programmable};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_model::{Board, EcadPinType, NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Short7;

static META: CheckMeta = CheckMeta {
    id: "SHORT-7",
    category: "SHORT",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

impl Check for Short7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Signal nets with two or more IO pins (bidirectional, tri-state) of fitted MCUs, SoCs or FPGAs and no other
    /// driver; I2C lines (open drain by design) are left out, and so is a Type-C dead-battery strap
    /// ([`dead_battery_strap`]). A line between two parts is how they talk to each other: a suggestion.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        let power = cx.power();
        let i2c: BTreeSet<NetId> = cx
            .i2c()
            .buses
            .iter()
            .flat_map(|bus| [bus.scl, bus.sda])
            .collect();
        let mut out = Vec::new();
        for i in 0..b.nets.len() {
            let net = NetId::from_index(i);
            if power.is_power_net(net) || i2c.contains(&net) {
                continue;
            }
            let pins: Vec<PinId> = net_pins(b, net)
                .filter(|q| cx.fitted(b.pin(*q).part))
                .collect();
            let io: Vec<PinId> = pins
                .iter()
                .copied()
                .filter(|q| {
                    let pin = b.pin(*q);
                    programmable(classes.get(pin.part))
                        && matches!(
                            pin.etype.get(),
                            Some(EcadPinType::Bidirectional | EcadPinType::TriState)
                        )
                })
                .collect();
            let other_driver = pins
                .iter()
                .any(|q| !io.contains(q) && drives(b.pin(*q).etype.get()));
            if io.len() < 2 || other_driver || dead_battery_strap(b, &io) {
                continue;
            }
            let names: Vec<String> = io
                .iter()
                .map(|q| format!("{} ({})", b.pin_name(*q), b.pin(*q).name))
                .collect();
            let parts: BTreeSet<PartId> = io.iter().map(|q| b.pin(*q).part).collect();
            let severity = if parts.len() == io.len() {
                Severity::Suggestion
            } else {
                META.severity
            };
            out.push(
                cx.finding(&META)
                    .severity(severity)
                    .net(net)
                    .pins(io.iter().copied())
                    .message(format!(
                        "{}: IOs {} are tied together; firmware must never drive them against each other",
                        b.net(net).name,
                        names.join(", ")
                    ))
                    .fix("note which pin drives and which stays an input, on the schematic and in the pin map; or put ≥ 330 Ω in series")
                    .build(),
            );
        }
        out
    }
}

/// Whether the pins are a CC pin of an STM32 UCPD and its own dead-battery pin (`UCPD1_CC2`, `UCPD1_DBCC2`), which a
/// sink ties together to show Rd while it has no supply
fn dead_battery_strap(b: &Board, io: &[PinId]) -> bool {
    let [one, other] = io else { return false };
    let functions = |pin: PinId| -> Vec<String> {
        b.pin(pin)
            .name
            .split('/')
            .map(|n| n.trim().to_uppercase())
            .filter(|n| n.starts_with("UCPD"))
            .collect()
    };
    let straps = |cc: PinId, dead_battery: PinId| {
        functions(dead_battery)
            .iter()
            .any(|f| f.contains("_DBCC") && functions(cc).contains(&f.replace("_DBCC", "_CC")))
    };
    b.pin(*one).part == b.pin(*other).part && (straps(*one, *other) || straps(*other, *one))
}

inventory::submit!(Registered(&Short7));

#[cfg(test)]
mod tests {
    #[test]
    fn ios_tied_together() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short7, "short-7_shorted_ios"),
            ["SHORT-7:net /SPI_SCK|pin U1.3|pin U2.3"]
        );
    }

    #[test]
    fn one_part_warns_and_straps_are_quiet() {
        // Two IOs of U1 on /TWO_PINS, a line from U1 to U2 on /LINK, U1's CC2 on DBCC1 of the other line. Right: CC1
        // on its own DBCC1
        let report = crate::testing::report_with(
            &super::Short7,
            "short-7_linked_parts",
            &crate::RunOptions::default(),
        );
        let mut found: Vec<_> = report
            .findings
            .iter()
            .map(|f| (f.subject_names()[0].clone(), f.severity()))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                ("net /CC_CROSSED".to_owned(), crate::Severity::Warning),
                ("net /LINK".to_owned(), crate::Severity::Suggestion),
                ("net /TWO_PINS".to_owned(), crate::Severity::Warning),
            ]
        );
    }
}
