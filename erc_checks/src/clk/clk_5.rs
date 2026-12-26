//! `CLK-5` No pull-up on a reset input

use super::{active_low_reset_nets, push_pull_outputs};
use crate::board_facts::{Damage, Fact, FactRules, Follows, leads_to_host};
use crate::io::{net_pulls, pulled_inside};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_model::part_data::PullSide;

pub struct Clk5;

static META: CheckMeta = CheckMeta {
    id: "CLK-5",
    category: "CLK",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::Values],
    overlaps: &[],
    params: &[],
};

const FACTS: FactRules = FactRules {
    damage: Damage::UnlessHost("the host board holds the line"),
    follows: &[Follows::toned_where(
        Fact::HostBoard,
        "on a reset that a connector to the host carries",
        "the pull-up is on the host board, which drives the line",
    )],
};

impl Check for Clk5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// An active-low reset net (reset inputs by name, [`super::is_active_low`]) with no fitted pull-up and no
    /// push-pull output holding it. A pull-up inside a part on the net ([`pulled_inside`]: part data, or a known part
    /// such as the STM32G0B1) holds it: no finding. A pull-down on a line that a
    /// controller has a pin on holds the part in reset on purpose: no finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, pins) in active_low_reset_nets(cx) {
            let p = net_pulls(cx, net);
            if !p.up.is_empty()
                || !push_pull_outputs(cx, net).is_empty()
                || pulled_inside(cx, net, PullSide::Up)
            {
                continue;
            }
            // Held in reset on purpose until the controller releases it (IO-13, ETH-12)
            let controlled =
                net_pins(b, net).any(|pin| cx.classes().get(b.pin(pin).part).is_programmable());
            if !p.down.is_empty() && controlled {
                continue;
            }
            out.push(
                pins.iter()
                    .fold(cx.finding(&META).net(net), |f, p| f.pin(*p))
                    .message(format!(
                        "{} on {}: an active-low reset with no pull-up; only an internal pull (if the part has one) holds it out of reset",
                        pin_list(cx, &pins),
                        b.net(net).name
                    ))
                    .follows(Fact::HostBoard, leads_to_host(cx, net))
                    .fix("10 kΩ to the part's IO rail, with a capacitor to ground (CLK-7)")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Clk5));

#[cfg(test)]
mod tests {
    #[test]
    fn reset_without_pull_up() {
        let found = crate::testing::fingerprints(&super::Clk5, "clk-5_reset_pull_ups");
        assert_eq!(
            found,
            ["CLK-5:net /ESP_EN|pin U3.3", "CLK-5:net /NRST|pin U1.3"],
            "{found:?}"
        );
    }

    /// The STM32G0B1 NRST has a permanent internal pull-up (DS13560 rev 6 Table 60): no finding. The same reset
    /// pin on a part the table does not know still fires.
    #[test]
    fn internal_pull_up_holds_reset() {
        let found = crate::testing::fingerprints(&super::Clk5, "clk-5_internal_pull");
        assert_eq!(found, ["CLK-5:net /NRST_FIX|pin U2.1"], "{found:?}");
    }

    /// NRST of the STM32H743 and STM32H725 is pulled up inside (DS12110 p. 144, RM0468 p. 312)
    #[test]
    fn known_parts_hold_their_reset() {
        let found = crate::testing::fingerprints(&super::Clk5, "clk-5_known_parts");
        assert_eq!(found, ["CLK-5:net /NRST_X|pin U3.1"], "{found:?}");
    }

    /// Quiet: `ITH/RUN` of the converter U1 and the flash U2, whose `HOLD/RESET/IO3` goes to the MCU as a data line
    /// beside IO2. The MCU drives the reset of U3 and `HOLD/RESET/IO3` of U6, whose IO2 is tied to its supply. The one
    /// of U4 reaches a test point only
    #[test]
    fn pins_with_another_job() {
        assert_eq!(
            crate::testing::fingerprints(&super::Clk5, "clk-5_other_functions"),
            [
                "CLK-5:net /FLASH_HOLD|pin U4.5",
                "CLK-5:net /FLASH_RST|pin U3.5",
                "CLK-5:net /SPI_HOLD|pin U6.5"
            ]
        );
    }
}
