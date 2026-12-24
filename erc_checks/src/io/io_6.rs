//! `IO-6` High-impedance net that acts as a touch button

use super::{outside_pins, undriven_inputs};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;

pub struct Io6;

static META: CheckMeta = CheckMeta {
    id: "IO-6",
    category: "IO",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &["IO-1"],
    params: &[],
};

impl Check for Io6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// An IO-1 net (inputs nothing drives) that a finger, cable or probe reaches: a test point or connector pin on
    /// it or one series element away ([`outside_pins`]), or a switch on it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, pins) in undriven_inputs(cx) {
            let mut touch: Vec<_> = outside_pins(cx, net)
                .into_iter()
                .map(|p| b.pin(p).part)
                .collect();
            touch.extend(
                net_pins(b, net)
                    .map(|p| b.pin(p).part)
                    .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_switch()),
            );
            if touch.is_empty() {
                continue;
            }
            out.push(
                pins.iter()
                    .fold(cx.finding(&META).net(net), |f, p| f.pin(*p))
                    .related_parts(touch.iter().copied())
                    .message(format!(
                        "{} on {} float and {} can touch the net: a touch sensor, it flips with a finger or ESD",
                        pin_list(cx, &pins),
                        b.net(net).name,
                        designators(cx, touch)
                    ))
                    .fix("a pull (10-100 kΩ) on the board side, and ESD protection where it leaves the enclosure")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Io6));

#[cfg(test)]
mod tests {
    #[test]
    fn touchable_inputs() {
        let found = crate::testing::fingerprints(&super::Io6, "io-6_touch_inputs");
        assert_eq!(
            found,
            [
                "IO-6:net /TOUCH_FAR|pin U1.5",
                "IO-6:net /TOUCH_TP|pin U1.3"
            ],
            "{found:?}"
        );
    }

    /// The ID pin of the USB3315 is pulled up inside (datasheet p. 29); the same pin of an unknown PHY floats
    #[test]
    fn internal_pull_up_holds_the_input() {
        let found = crate::testing::fingerprints(&super::Io6, "io-6_internal_pull_up");
        assert_eq!(found, ["IO-6:net /ID_B|pin U2.1"], "{found:?}");
    }
}
