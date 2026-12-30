//! `CLK-7` No capacitor on a reset input

use super::{active_low_reset_nets, capacitor_rule};
use crate::board_facts::{Damage, Fact, FactRules, Follows, leads_to_host};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::pull::series_ohms;
use erc_analysis::supply::caps_to_ground;
use erc_model::part_data::ResetCapacitor;

pub struct Clk7;

static META: CheckMeta = CheckMeta {
    id: "CLK-7",
    category: "CLK",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &["CLK-6"],
    params: &[Param {
        name: "series_ohms",
        default: 1e3,
        unit: "Ω",
        doc: "the largest series resistor through which a capacitor on its far side still filters the pin",
        choices: &[],
    }],
};

const FACTS: FactRules = FactRules {
    damage: Damage::UnlessHost("the host board filters the line"),
    follows: &[Follows::toned_where(
        Fact::HostBoard,
        "on a reset that a connector to the host carries",
        "the capacitor is on the host board, beside what drives the line",
    )],
};

impl Check for Clk7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// An active-low reset net (reset inputs by name, [`super::is_active_low`]) with no fitted capacitor to a
    /// ground. One behind a small series resistor counts, and so does one behind a resistor whose value does not read.
    /// Quiet on a pin that the part database wants without one; where it wants the capacitor behind a series resistor,
    /// one behind any counts and the fix says so.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, pins) in active_low_reset_nets(cx) {
            let filtered =
                |net| !caps_to_ground(cx.view(), cx.classes(), cx.power(), net).is_empty();
            if filtered(net) {
                continue;
            }
            let largest = cx.param(&META, "series_ohms");
            let filtered_behind = |limit: f64| {
                series_neighbours(cx.view(), cx.classes(), cx.power(), net)
                    .into_iter()
                    .filter(|(_, far)| filtered(*far))
                    .any(|(part, _)| {
                        series_ohms(cx.classes(), cx.values(), part)
                            .is_none_or(|ohms| ohms <= limit)
                    })
            };
            let rule = match capacitor_rule(cx, &pins) {
                Some((ResetCapacitor::None, _)) => continue,
                Some((ResetCapacitor::BehindResistor, source)) => {
                    if filtered_behind(f64::INFINITY) {
                        continue;
                    }
                    Some(source)
                }
                None if filtered_behind(largest) => continue,
                None => None,
            };
            let found = pins
                .iter()
                .fold(cx.finding(&META).net(net), |f, p| f.pin(*p))
                .message(format!(
                    "{} on {}: an active-low reset with no capacitor to ground; noise, ESD and slow supply ramps reach it unfiltered",
                    pin_list(cx, &pins),
                    b.net(net).name
                ))
                .follows(Fact::HostBoard, leads_to_host(cx, net));
            let found = match rule {
                Some(source) => found
                    .fact("capacitor on the reset pin", "behind a series resistor", source)
                    .fix("100 nF to ground behind a series resistor of 470 Ω to 1 kΩ, with the programmer on the side of the pin: a capacitor straight on the pin keeps it from moving fast enough"),
                None => found.fix("10-100 nF to ground (1 µF where a power-up delay is wanted), within what the drivers can pull low"),
            };
            out.push(found.build());
        }
        out
    }
}

inventory::submit!(Registered(&Clk7));

#[cfg(test)]
mod tests {
    #[test]
    fn reset_without_capacitor() {
        let found = crate::testing::fingerprints(&super::Clk7, "clk-7_reset_capacitors");
        assert_eq!(
            found,
            ["CLK-7:net /NRST|pin U1.3", "CLK-7:net /PHY_RST|pin U2.3"],
            "{found:?}"
        );
    }

    /// U1 takes its capacitor behind a resistor and has none. Quiet: U2 with one there, U3 and U4, which take none,
    /// and U5 with one behind 470 Ω
    #[test]
    fn pins_that_take_no_capacitor() {
        let sheet = "clk-7_reset_capacitor_rules";
        let found = crate::testing::fingerprints(&super::Clk7, sheet);
        assert_eq!(found, ["CLK-7:net /RST1|pin U1.3"], "{found:?}");
        let report =
            crate::testing::report_with(&super::Clk7, sheet, &crate::testing::with_project(sheet));
        let fixes: Vec<bool> = report
            .findings
            .iter()
            .map(|f| {
                f.fix
                    .as_ref()
                    .is_some_and(|t| t.contains("behind a series"))
            })
            .collect();
        assert_eq!(fixes, [true]);
    }

    /// U5 again, whose capacitor filters nothing at the pin through 47 kΩ
    #[test]
    fn capacitor_behind_a_large_resistor() {
        let sheet =
            include_str!("../../../test_schematics/sources/clk-7_reset_capacitor_rules.kicad_sch");
        let resistor = "\"470\" (at 150.61 177.53 0)";
        assert!(sheet.contains(resistor), "the value of R7 has moved");
        let with = |value: &str| {
            let sheet = sheet.replace(resistor, &resistor.replace("470", value));
            crate::testing::fingerprints_of(&super::Clk7, &sheet)
        };
        assert_eq!(
            with("47k"),
            ["CLK-7:net /RST1|pin U1.3", "CLK-7:net /RST5|pin U5.3"]
        );
        assert_eq!(with("1k"), ["CLK-7:net /RST1|pin U1.3"]);
        assert_eq!(with("tbd"), ["CLK-7:net /RST1|pin U1.3"]);
    }

    /// Quiet: `ITH/RUN` of the converter U1 and the flash U2, whose `HOLD/RESET/IO3` goes to the MCU as a data line
    /// beside IO2. The MCU drives the reset of U3 and `HOLD/RESET/IO3` of U6, whose IO2 is tied to its supply. The one
    /// of U4 reaches a test point only
    #[test]
    fn pins_with_another_job() {
        assert_eq!(
            crate::testing::fingerprints(&super::Clk7, "clk-5_other_functions"),
            [
                "CLK-7:net /FLASH_HOLD|pin U4.5",
                "CLK-7:net /FLASH_RST|pin U3.5",
                "CLK-7:net /SPI_HOLD|pin U6.5"
            ]
        );
    }
}
