//! `CONN-10` Many pins and few grounds on a connector

use super::conn_18_rows::own_pinout;
use super::{connectors, contacts, position};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power::RailKind;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeMap;

pub struct Conn10;

static META: CheckMeta = CheckMeta {
    id: "CONN-10",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[
        Param {
            name: "min_signals",
            default: 10.0,
            unit: "pins",
            doc: "a connector with fewer signal pins is not judged",
            choices: &[],
        },
        Param {
            name: "max_signals_per_ground",
            default: 6.0,
            unit: "pins",
            doc: "signal pins per ground pin above this are too few grounds",
            choices: &[],
        },
        Param {
            name: "max_distance",
            default: 8.0,
            unit: "pins",
            doc: "a signal pin further than this from the nearest ground in pin order has a large loop",
            choices: &[],
        },
    ],
};

impl Check for Conn10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A connector with at least `min_signals` signal pins (on a net that is no rail or ground) and some ground
    /// pins (none is `CONN-4`): more than `max_signals_per_ground` signals per ground, or, where pins are numbered,
    /// a signal pin more than `max_distance` pins from the nearest ground. A jack with its magnetics inside (part data)
    /// is left out: the windings isolate its pairs, which return in each other and not in a ground.
    /// Then the power connectors with more contacts for a supply than for its return.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let min_signals = cx.param(&META, "min_signals");
        let max_ratio = cx.param(&META, "max_signals_per_ground");
        let max_distance = cx.param(&META, "max_distance");
        let mut out = Vec::new();
        for part in connectors(cx) {
            let entry = cx.part_data().get(part);
            if entry.is_some_and(|e| e.data.magnetics.is_some()) {
                continue;
            }
            let pins = contacts(cx, part);
            out.extend(few_returns(cx, part, &pins));
            let grounds: Vec<_> = pins
                .iter()
                .filter(|(_, n)| power.is_ground(*n))
                .map(|(p, _)| *p)
                .collect();
            let signals: Vec<_> = pins
                .iter()
                .filter(|(_, n)| !power.is_power_net(*n))
                .map(|(p, _)| *p)
                .collect();
            if grounds.is_empty() || (signals.len() as f64) < min_signals {
                continue;
            }
            let ratio = signals.len() as f64 / grounds.len() as f64;
            let ground_at: Vec<u32> = grounds.iter().filter_map(|p| position(cx, *p)).collect();
            let far = (ground_at.len() == grounds.len())
                .then(|| {
                    signals
                        .iter()
                        .filter_map(|s| {
                            let at = position(cx, *s)?;
                            let d = ground_at.iter().map(|g| g.abs_diff(at)).min()?;
                            Some((d, *s))
                        })
                        .max()
                })
                .flatten()
                .filter(|(d, _)| f64::from(*d) > max_distance);
            let mut what = Vec::new();
            if ratio > max_ratio {
                what.push(format!(
                    "{} signal pins on {} ground{} ({ratio:.1} per ground)",
                    signals.len(),
                    grounds.len(),
                    if grounds.len() == 1 { "" } else { "s" }
                ));
            }
            if let Some((d, s)) = far {
                what.push(format!(
                    "pin {} is {d} pins from the nearest ground",
                    b.pin(s).number
                ));
            }
            if what.is_empty() {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .part(part)
                    .message(format!(
                        "connector {}: {}: every edge shows up as ground bounce on the others, and the far signals have a large loop",
                        b.part(part).designator,
                        what.join("; ")
                    ))
                    .fact("max_signals_per_ground", max_ratio, cx.param_source(&META, "max_signals_per_ground"))
                    .fact("max_distance", max_distance, cx.param_source(&META, "max_distance"))
                    .fix("more grounds, spread between the signal groups; for fast interfaces one per pair or per two to three single-ended lines (CONN-5)")
                    .build(),
            );
        }
        out
    }
}

/// A connector that carries one supply and its ground and nothing else, with fewer contacts for the ground. With a
/// signal or a second supply on it, the current may come back another way, such as through switched outputs. Nothing
/// for a connector whose kind fixes its pins.
fn few_returns(cx: &Ctx, part: PartId, pins: &[(PinId, NetId)]) -> Option<Finding> {
    if !own_pinout(cx, part) {
        return None;
    }
    let b = cx.board();
    let power = cx.power();
    let mut contacts_on: BTreeMap<NetId, usize> = BTreeMap::new();
    for (_, net) in pins {
        *contacts_on.entry(*net).or_default() += 1;
    }
    let (grounds, others): (Vec<_>, Vec<_>) = contacts_on
        .into_iter()
        .partition(|(net, _)| power.is_ground(*net));
    let [(supply, supplies)] = others[..] else {
        return None;
    };
    let returns: usize = grounds.iter().map(|(_, count)| count).sum();
    let is_supply = power
        .rails
        .get(&supply)
        .is_some_and(|rail| rail.kind != RailKind::Reference);
    if !is_supply || returns == 0 || returns >= supplies {
        return None;
    }
    let name = &b.net(supply).name;
    Some(
        cx.finding(&META)
            .part(part)
            .net(supply)
            .related_nets(grounds.iter().map(|(net, _)| *net))
            .severity(Severity::Suggestion)
            .message(format!(
                "connector {} carries {name} on {supplies} contacts and its return on {returns}: each ground contact takes more current than one of the supply",
                b.part(part).designator
            ))
            .input(format!("{name} contacts"), supplies)
            .input("ground contacts", returns)
            .fix("as many contacts for the ground as for the supply")
            .build(),
    )
}

inventory::submit!(Registered(&Conn10));

#[cfg(test)]
mod tests {
    /// The same contacts as a network jack with its transformers inside
    #[test]
    fn magnetics_inside() {
        let sheet = include_str!("../../../test_schematics/sources/conn-10_few_grounds.kicad_sch");
        let value = "\"Value\" \"Conn_01x20\"";
        assert!(sheet.contains(value));
        let sheet = sheet.replace(value, "\"Value\" \"ARJM11D7-114-AB-EW2\"");
        let found = crate::testing::fingerprints_of(&super::Conn10, &sheet);
        assert_eq!(found, ["CONN-10:part J2"], "{found:?}");
    }

    #[test]
    fn few_grounds() {
        let found = crate::testing::fingerprints(&super::Conn10, "conn-10_few_grounds");
        assert_eq!(found, ["CONN-10:part J1", "CONN-10:part J2",], "{found:?}");
    }

    #[test]
    fn supplies_with_few_returns() {
        // J1 +24V on three contacts and ground on one. Right: J2 two of each, J3 switched outputs beside three contacts
        // of +24V, which the current comes back through
        let found = crate::testing::fingerprints(&super::Conn10, "conn-10_few_returns");
        assert_eq!(found, ["CONN-10:net +24V|part J1"], "{found:?}");
    }
}
