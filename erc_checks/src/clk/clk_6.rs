//! `CLK-6` Reset button without a capacitor

use super::{capacitor_rule, reset_nets};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::net_pins;
use erc_analysis::supply::caps_to_ground;
use erc_model::part_data::ResetCapacitor;

pub struct Clk6;

static META: CheckMeta = CheckMeta {
    id: "CLK-6",
    category: "CLK",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Clk6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A reset net (reset inputs by name) with a fitted switch on it or one series resistor away, and no fitted
    /// capacitor to a ground there or at the switch: no hardware debounce (the programmer report, RPT-13, will say
    /// so). A pin that the part database wants without a capacitor of its own gets another fix; one behind the series
    /// resistor counts there.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, pins) in reset_nets(cx) {
            let mut nets = vec![net];
            nets.extend(
                series_neighbours(cx.view(), cx.classes(), cx.power(), net)
                    .into_iter()
                    .map(|(_, n)| n),
            );
            let filtered =
                |net| !caps_to_ground(cx.view(), cx.classes(), cx.power(), net).is_empty();
            // A capacitor at the button takes the bounce away before the series resistor
            let buttons: Vec<_> = nets
                .iter()
                .filter(|n| !filtered(**n))
                .flat_map(|n| net_pins(b, *n))
                .map(|p| b.pin(p).part)
                .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_switch())
                .collect();
            let rule = capacitor_rule(cx, &pins);
            let behind = matches!(rule, Some((ResetCapacitor::BehindResistor, _)));
            if buttons.is_empty()
                || filtered(net)
                || behind && nets.iter().any(|far| filtered(*far))
            {
                continue;
            }
            let fix = match rule {
                None => {
                    "100 nF to ground on the reset net (with the pull-up, a time constant in the ms range)"
                }
                Some((ResetCapacitor::BehindResistor, _)) => {
                    "100 nF to ground at the button, with 470 Ω to 1 kΩ between it and the reset pin: a capacitor straight on the pin keeps a programmer from moving it fast enough"
                }
                Some((ResetCapacitor::None, _)) => {
                    "a debounce circuit with a Schmitt trigger or a reset supervisor between the button and the pin: with a capacitor on the pin its edge is too slow"
                }
            };
            let found = pins
                .iter()
                .fold(cx.finding(&META).net(net), |f, p| f.pin(*p))
                .related_parts(buttons.iter().copied())
                .message(format!(
                    "{} on {}: reset button {} with no capacitor; each bounce is a reset (hw debounce: none)",
                    pin_list(cx, &pins),
                    b.net(net).name,
                    designators(cx, buttons)
                ))
                .fix(fix);
            let found = match rule {
                Some((_, source)) => {
                    found.fact("capacitor on the reset pin", "not allowed", source)
                }
                None => found,
            };
            out.push(found.build());
        }
        out
    }
}

inventory::submit!(Registered(&Clk6));

#[cfg(test)]
mod tests {
    #[test]
    fn reset_button_without_capacitor() {
        let found = crate::testing::fingerprints(&super::Clk6, "clk-6_reset_buttons");
        assert_eq!(
            found,
            ["CLK-6:net /NRST|pin U1.3", "CLK-6:net /PHY_RESET|pin U3.3"],
            "{found:?}"
        );
    }

    /// U4 takes no capacitor at all and needs another circuit. Quiet: U2 and U5, each with a capacitor at the button
    /// behind 470 Ω, which the maker of U2 asks for
    #[test]
    fn pins_that_take_no_capacitor() {
        let sheet = "clk-7_reset_capacitor_rules";
        let found = crate::testing::fingerprints(&super::Clk6, sheet);
        assert_eq!(found, ["CLK-6:net /RST4|pin U4.3"], "{found:?}");
        let report =
            crate::testing::report_with(&super::Clk6, sheet, &crate::testing::with_project(sheet));
        let fixes: Vec<bool> = report
            .findings
            .iter()
            .map(|f| f.fix.as_ref().is_some_and(|t| t.contains("Schmitt")))
            .collect();
        assert_eq!(fixes.iter().filter(|other| **other).count(), 1, "{fixes:?}");
    }

    /// U5 again, with the capacitor at its button not fitted: the series resistor alone takes no bounce away
    #[test]
    fn button_behind_a_resistor_only() {
        let sheet =
            include_str!("../../../test_schematics/sources/clk-7_reset_capacitor_rules.kicad_sch");
        let capacitor = "(dnp no) (uuid \"c1c70b22-0000-4000-8000-000000000114\")";
        assert!(sheet.contains(capacitor));
        let sheet = sheet.replace(capacitor, &capacitor.replace("dnp no", "dnp yes"));
        let found = crate::testing::fingerprints_of(&super::Clk6, &sheet);
        assert_eq!(
            found,
            ["CLK-6:net /RST4|pin U4.3", "CLK-6:net /RST5|pin U5.3"],
            "{found:?}"
        );
    }
}
