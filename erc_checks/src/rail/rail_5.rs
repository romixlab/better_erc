//! `RAIL-5` Power net with loads but no source

use super::{MAX_FEED, designators, fed, ground_named, one_part};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::feed::power_in_on;
use erc_analysis::supply::caps_to_ground;

pub struct Rail5;

static META: CheckMeta = CheckMeta {
    id: "RAIL-5",
    category: "RAIL",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &["RAIL-1"],
    params: &[MAX_FEED],
};

impl Check for Rail5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A rail with power-input pins of two or more parts (or of one part and a capacitor) that no source reaches:
    /// no regulator or load-switch output, power-output pin, connector or battery on it, nor behind a ferrite,
    /// inductor, fuse, diode, switch, jumper, net tie, transistor or a resistor of at most `max_feed`, nor through
    /// the other parts [`fed`] knows
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let fed = fed(cx, &META);
        let mut out = Vec::new();
        for net in cx.power().rails.keys() {
            if fed.contains_key(net) {
                continue;
            }
            let loads: Vec<_> = power_in_on(cx.view(), *net)
                .into_iter()
                .filter(|p| !ground_named(cx, *p))
                .collect();
            if loads.is_empty() || one_part(cx, *net).is_some() {
                continue;
            }
            let caps = caps_to_ground(cx.view(), cx.classes(), cx.power(), *net);
            let with_caps = if caps.is_empty() {
                String::new()
            } else {
                format!(" and {}", designators(cx, caps.iter().copied()))
            };
            out.push(
                cx.finding(&META)
                    .net(*net)
                    .related_parts(loads.iter().map(|p| b.pin(*p).part))
                    .related_parts(caps)
                    .message(format!(
                        "{} has loads ({}{with_caps}) but no source: no regulator, connector, switch or series part brings power to it",
                        b.net(*net).name,
                        designators(cx, loads.iter().map(|p| b.pin(*p).part)),
                    ))
                    .fix("add the missing link (a ferrite or 0 Ω from the rail meant to feed it); put a test point on every rail")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Rail5));

#[cfg(test)]
mod tests {
    #[test]
    fn rail_without_source() {
        let found = crate::testing::fingerprints(&super::Rail5, "rail-5_unsourced_rail");
        assert_eq!(
            found,
            ["RAIL-5:net +3V3_WEAK", "RAIL-5:net +5V0_FLT"],
            "{found:?}"
        );
    }

    #[test]
    fn zener_shunt_sources_its_rail() {
        let found = crate::testing::fingerprints(&super::Rail5, "rail-5_zener_shunt");
        assert_eq!(
            found,
            ["RAIL-5:net /+V_ISO", "RAIL-5:net /+V_NOZ"],
            "{found:?}"
        );
    }

    #[test]
    fn diode_from_a_rail_feeds_its_cathode() {
        let found = crate::testing::fingerprints(&super::Rail5, "rail-5_diode_feed");
        assert_eq!(found, ["RAIL-5:net /VIN_REV"], "{found:?}");
    }

    #[test]
    fn own_supply_that_does_not_run() {
        // U2's strap is pulled up and U4's is on the rail: both core regulators are off. U3's is pulled down and
        // U5's is open: both run. One of U6's two flying capacitors is not fitted.
        let found = crate::testing::fingerprints(&super::Rail5, "rail-5_own_supply_off");
        assert_eq!(
            found,
            [
                "RAIL-5:net /+VCORE_A",
                "RAIL-5:net /+VCORE_C",
                "RAIL-5:net /+VPANEL_HALF",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn power_through_other_parts() {
        // Quiet: a selector's COM behind a fed throw, supplies the chips make themselves, a charge pump's nets, a fed bridge,
        // a bidirectional switch fed from its other side. Reported: COM and a throw behind no fed throw, a panel supply with no
        // charge pump, a bridge and a switch nothing feeds.
        let found = crate::testing::fingerprints(&super::Rail5, "rail-5_power_through_parts");
        assert_eq!(
            found,
            [
                "RAIL-5:net /+VBUS_B",
                "RAIL-5:net /+VPANEL_B",
                "RAIL-5:net /+VPORT_B",
                "RAIL-5:net /+VREF_B",
                "RAIL-5:net /+VTHROW",
                "RAIL-5:net /-VPORT_B",
            ],
            "{found:?}"
        );
    }
}
