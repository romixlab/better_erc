//! `IO-10` Input driven only from a connector

use super::{outside_pins, undriven_inputs};
use crate::board_facts::{Damage, Fact, FactRules, Follows, leads_to_host};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};

pub struct Io10;

static META: CheckMeta = CheckMeta {
    id: "IO-10",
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
    overlaps: &["IO-6"],
    params: &[],
};

const FACTS: FactRules = FactRules {
    damage: Damage::UnlessHost(
        "the host board is there and drives the input whenever this board has power",
    ),
    follows: &[Follows::toned_where(
        Fact::HostBoard,
        "at an input that a connector to the host carries",
        "the host board drives the input, and this board has no power without it",
    )],
};

impl Check for Io10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// An IO-1 net (inputs nothing on the board drives) with a connector pin on it or one series element away
    /// ([`outside_pins`]): its only driver is off the board
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, pins) in undriven_inputs(cx) {
            let connectors: Vec<_> = outside_pins(cx, net)
                .into_iter()
                .filter(|p| cx.classes().get(b.pin(*p).part).is_connector())
                .collect();
            if connectors.is_empty() {
                continue;
            }
            out.push(
                pins.iter()
                    .fold(cx.finding(&META).net(net), |f, p| f.pin(*p))
                    .related_pins(connectors.iter().copied())
                    .message(format!(
                        "{} on {}: only {} can drive it, the input floats while nothing is plugged in",
                        pin_list(cx, &pins),
                        b.net(net).name,
                        pin_list(cx, &connectors)
                    ))
                    .follows(Fact::HostBoard, leads_to_host(cx, net))
                    .fix("a pull to the inactive level on this board; ESD protection at the connector")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Io10));

#[cfg(test)]
mod tests {
    #[test]
    fn connector_only_inputs() {
        let found = crate::testing::fingerprints(&super::Io10, "io-10_connector_inputs");
        assert_eq!(
            found,
            [
                "IO-10:net /EXT_IN|pin U1.5",
                "IO-10:net /REMOTE_EN|pin U1.3"
            ],
            "{found:?}"
        );
    }

    /// Quiet: the hot-plug input of U1 and the debug clock of U2 are pulled inside the part. U3 has no known pull
    #[test]
    fn inputs_pulled_inside() {
        let found = crate::testing::fingerprints(&super::Io10, "io-10_internal_pulls");
        assert_eq!(found, ["IO-10:net /HPD_X|pin U3.1"], "{found:?}");
    }

    /// The connector is on the current pins of a shunt, the inputs on its sense pins
    #[test]
    fn connector_behind_sense_terminals() {
        let found = crate::testing::fingerprints(&super::Io10, "pas-25_shunt_technology");
        let kelvin: Vec<&String> = found.iter().filter(|f| f.contains("/KELVIN5")).collect();
        assert_eq!(
            kelvin,
            [
                "IO-10:net /KELVIN5_N|pin U5.2",
                "IO-10:net /KELVIN5_P|pin U5.1"
            ],
            "{found:?}"
        );
    }
}
