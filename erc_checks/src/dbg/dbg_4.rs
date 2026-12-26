//! `DBG-4` No LED on a power rail

use super::{led_ends, leds};
use crate::board_facts::{Damage, Fact, FactRules, Follows};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::power::{PowerSignal, RailKind};
use erc_model::{NetId, PartClass};
use std::collections::BTreeSet;

pub struct Dbg4;

static META: CheckMeta = CheckMeta {
    id: "DBG-4",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

const FACTS: FactRules = FactRules {
    damage: Damage::Never("a missing LED leaves the rail as it is"),
    follows: &[
        Follows::toned(
            Fact::Study,
            "a study is brought up on the bench, where a meter shows what an LED would",
        ),
        Follows::toned(
            Fact::LowLeakageBattery,
            "an LED takes more than the board may draw at rest",
        ),
    ],
};

impl Check for Dbg4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// Every rail with no fitted LED between it and a ground, directly or through a resistor at either end; an IC's
    /// regulator filter pin (a rail by its name alone, with only that IC and capacitors on it) and a reference (`VREF`,
    /// `AREF`), which an LED would pull off its value, are left out. So is a net of one pin. Rails that a ferrite,
    /// 0 Ω, net tie or closed jumper joins ([`one_rail`]) carry the same voltage: one LED shows them all.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let ends: Vec<_> = leds(cx).into_iter().map(|l| led_ends(cx, l)).collect();
        let shown = |rail: &NetId| {
            ends.iter().any(|e| {
                e.len() == 2
                    && ((e[0].contains(rail) && e[1].iter().any(|n| power.is_ground(*n)))
                        || (e[1].contains(rail) && e[0].iter().any(|n| power.is_ground(*n))))
            })
        };
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        for rail in power.rails.keys() {
            if seen.contains(rail) {
                continue;
            }
            let joined = one_rail(cx, *rail);
            seen.extend(joined.iter().copied());
            if joined.iter().any(shown) {
                continue;
            }
            let dark: Vec<NetId> = joined
                .into_iter()
                .filter(|n| {
                    power.rails[n].kind != RailKind::Reference
                        && net_pins(b, *n).nth(1).is_some()
                        && !filter_pin(cx, *n)
                })
                .collect();
            if dark.is_empty() {
                continue;
            }
            let names: Vec<&str> = dark.iter().map(|n| b.net(*n).name.as_str()).collect();
            out.push(
                cx.finding(&META)
                    .nets(dark.iter().copied())
                    .message(format!("no LED shows {}", and_list(&names)))
                    .fix("an LED with its resistor from the rail to ground (DNP on battery boards); the input rail and switched rails first")
                    .build(),
            );
        }
        out
    }
}

/// `rail` and the rails that ferrites, 0 Ω resistors, net ties and closed jumpers join to it
fn one_rail(cx: &Ctx, rail: NetId) -> BTreeSet<NetId> {
    let mut joined = BTreeSet::from([rail]);
    let mut open = vec![rail];
    while let Some(net) = open.pop() {
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            let joins = match edge.element {
                Element::Short | Element::Ferrite => true,
                Element::Resistor(ohms) => ohms == Some(0.0),
                _ => false,
            };
            if joins && cx.power().is_rail(far) && joined.insert(far) {
                open.push(far);
            }
        }
    }
    joined
}

/// A rail by its name alone whose fitted parts are one IC and capacitors: the IC's internal regulator brought out
/// for its filter capacitor (`CRFILT`, `PLLFILT`, `VCAP`), which an LED would load
fn filter_pin(cx: &Ctx, rail: NetId) -> bool {
    let b = cx.board();
    let view = cx.view();
    let classes = cx.classes();
    let by_name_only = cx.power().rails[&rail]
        .signals
        .iter()
        .all(|s| s.value == PowerSignal::Name);
    let others: BTreeSet<_> = net_pins(b, rail)
        .map(|p| b.pin(p).part)
        .filter(|p| view.fitted(*p) && !matches!(classes.get(*p), PartClass::Capacitor { .. }))
        .collect();
    by_name_only && others.len() == 1 && others.iter().all(|p| classes.get(*p).is_ic())
}

inventory::submit!(Registered(&Dbg4));

#[cfg(test)]
mod tests {
    #[test]
    fn rails_without_leds() {
        let found = crate::testing::fingerprints(&super::Dbg4, "dbg-4_power_leds");
        assert_eq!(found, ["DBG-4:net +5V"], "{found:?}");
    }

    #[test]
    fn one_led_shows_the_rail_behind_a_ferrite() {
        // D1 shows +3V3 and so +3V3_A behind FB1. +5V and +5V_F behind R2 are one dark rail, +1V8 is another
        assert_eq!(
            crate::testing::fingerprints(&super::Dbg4, "dbg-4_joined_rails"),
            ["DBG-4:net +1V8", "DBG-4:net +5V|net +5V_F"]
        );
    }

    #[test]
    fn filter_pins_and_sense_nets_need_no_led() {
        let found = crate::testing::fingerprints(&super::Dbg4, "short-6_sense_nets");
        assert_eq!(
            found,
            ["DBG-4:net +3V3", "DBG-4:net /+1V8", "DBG-4:net /+5V_S"],
            "{found:?}"
        );
    }

    #[test]
    fn references_need_no_led() {
        let found = crate::testing::fingerprints(&super::Dbg4, "rail-20_reference_inputs");
        // Right: VREF_A, VREF_D and AREF_E are references by name
        assert_eq!(
            found,
            [
                "DBG-4:net +3V3",
                "DBG-4:net +3V3_F",
                "DBG-4:net +5V",
                "DBG-4:net /REF_A"
            ],
            "{found:?}"
        );
    }
}
