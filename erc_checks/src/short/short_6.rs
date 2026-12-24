//! `SHORT-6` Input shorted to ground or power without a resistor

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power::{NameRole, read_name};
use erc_model::{EcadPinType, PartClass};

pub struct Short6;

static META: CheckMeta = CheckMeta {
    id: "SHORT-6",
    category: "SHORT",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Short6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// IO pins (bidirectional or tri-state, as the symbol types them) of fitted ICs straight on a rail or a ground:
    /// a pin that can drive becomes a short when it drives the other level. Input pins of configurable parts wait
    /// for pin roles (NET-7). On a regulator or load switch, whose pins no firmware sets, the symbol's type may be
    /// all that is wrong: a warning.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        let power = cx.power();
        let mut out = Vec::new();
        for p in cx.view().fitted_components() {
            let class = classes.get(p);
            if !(class.is_ic() || class == PartClass::Unknown) {
                continue;
            }
            for q in &b.part(p).pins {
                let pin = b.pin(*q);
                let Some(net) = pin.net else { continue };
                let io = matches!(
                    pin.etype.get(),
                    Some(EcadPinType::Bidirectional | EcadPinType::TriState)
                );
                if !io
                    || !power.is_power_net(net)
                    || matches!(
                        read_name(&pin.name, false).role,
                        NameRole::Rail(_) | NameRole::Ground(_)
                    )
                {
                    continue;
                }
                let to = if power.is_ground(net) {
                    "ground"
                } else {
                    "rail"
                };
                let severity =
                    if matches!(class, PartClass::Regulator { .. } | PartClass::LoadSwitch) {
                        Severity::Warning
                    } else {
                        META.severity
                    };
                out.push(
                    cx.finding(&META)
                        .severity(severity)
                        .pin(*q)
                        .part(p)
                        .net(net)
                        .message(format!(
                            "{} ({}, {}) is tied straight to the {to} {}: a short when it drives the other level",
                            b.pin_name(*q),
                            pin.name,
                            pin.etype.get().map_or("?", |t| t.name()),
                            b.net(net).name
                        ))
                        .fix("tie through 1-10 kΩ, or leave it open and set it to analog or output-low in firmware (LEAK-3)")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Short6));

#[cfg(test)]
mod tests {
    #[test]
    fn ios_tied_hard() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short6, "short-6_io_tied_to_rail"),
            ["SHORT-6:net GND|part U1|pin U1.3"]
        );
    }

    #[test]
    fn pins_of_a_power_controller_warn() {
        // U1 is a load switch with its mode pin typed bidirectional on ground, U2 a controller with an IO there
        let report = crate::testing::report_with(
            &super::Short6,
            "short-6_power_controller",
            &crate::RunOptions::default(),
        );
        let mut found: Vec<_> = report
            .findings
            .iter()
            .map(|f| (f.subject_names().join(" "), f.severity()))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                (
                    "net GND part U1 pin U1.4".to_owned(),
                    crate::Severity::Warning
                ),
                (
                    "net GND part U2 pin U2.2".to_owned(),
                    crate::Severity::Error
                ),
            ]
        );
    }

    #[test]
    fn sense_and_control_nets_are_no_rails() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short6, "short-6_sense_nets"),
            [
                "SHORT-6:net +3V3|part U1|pin U1.6",
                "SHORT-6:net /+5V_S|part U2|pin U2.3"
            ]
        );
    }
}
