//! `RAIL-18` Two regulator outputs tied together

use super::{designators, fed_from_outside};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::feed::{LinkKind, Source, SourceKind};
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::class::RegulatorKind;
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rail18;

/// One regulator: a part, or a module's own regulator by the index of its join (CFG-11)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Unit {
    Part(PartId),
    Module(usize),
}

static META: CheckMeta = CheckMeta {
    id: "RAIL-18",
    category: "RAIL",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[Param {
        name: "internal_supply",
        default: 4.5,
        unit: "V",
        doc: "a rail below this is under what a regulator's internal supply (VCC, INTVCC) makes, so the pin drives the rail",
        choices: &[],
    }],
};

impl Check for Rail18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A rail driven by the outputs of two or more fitted regulators: their output pins on it, or (a buck or a
    /// converter of unknown kind) the far side of the inductor on their switching node. No part data says which
    /// parts are made for paralleling yet, so every such rail is reported. A module's own regulator (part internals,
    /// CFG-11) counts as one regulator however many of its pins and header parts reach the rail.
    ///
    /// The pin of a regulator's own internal supply (`VCC`, `INTVCC`) may take an external supply of about 5 V. It
    /// still drives a rail of a lower voltage, and it fights another such pin where nothing else feeds the net. On a
    /// rail of unknown voltage it is a warning.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let internal = internal_supplies(cx);
        let outputs = outputs(cx);
        let nets: BTreeSet<NetId> = internal.keys().chain(outputs.keys()).copied().collect();
        let none = BTreeSet::new();
        nets.into_iter()
            .filter_map(|net| {
                let outputs = outputs.get(&net).unwrap_or(&none);
                let internal = internal.get(&net).unwrap_or(&none);
                match units(outputs).len() {
                    0 if units(internal).len() > 1 && !fed_from_outside(cx, net) => {
                        Some(tied_supplies(cx, net, internal))
                    }
                    0 => None,
                    1 => backfed(cx, net, outputs, internal),
                    _ => Some(parallel(cx, net, outputs)),
                }
            })
            .collect()
    }
}

/// The regulators on a net, each as its part, or as its module's join when it is a module's own regulator reaching
/// the net through several pins and parts (one Blue Pill's two 3V3 pins)
type Drivers = BTreeSet<(Unit, PartId)>;

fn units(drivers: &Drivers) -> BTreeSet<Unit> {
    drivers.iter().map(|(unit, _)| *unit).collect()
}

fn parts(drivers: &Drivers) -> BTreeSet<PartId> {
    drivers.iter().map(|(_, part)| *part).collect()
}

fn driver(cx: &Ctx, s: &Source) -> (Unit, PartId) {
    let joins = &cx.board().internals.joins;
    let unit = joins
        .iter()
        .position(|j| j.pins.contains(&s.pin))
        .map_or(Unit::Part(s.part), Unit::Module);
    (unit, s.part)
}

fn is_internal(cx: &Ctx, s: &Source) -> bool {
    cx.pins().what(s.pin) == Some(PinUse::InternalSupply)
}

/// The regulators whose internal supply pin gives power onto each net
fn internal_supplies(cx: &Ctx) -> BTreeMap<NetId, Drivers> {
    let mut by_net: BTreeMap<NetId, Drivers> = BTreeMap::new();
    for (net, sources) in &cx.feeds().sources {
        for s in sources {
            if s.kind == SourceKind::Regulator && is_internal(cx, s) {
                by_net.entry(*net).or_default().insert(driver(cx, s));
            }
        }
    }
    by_net
}

/// The regulators whose output drives each rail
fn outputs(cx: &Ctx) -> BTreeMap<NetId, Drivers> {
    let power = cx.power();
    let feeds = cx.feeds();
    let mut by_rail: BTreeMap<NetId, Drivers> = BTreeMap::new();
    for (net, sources) in &feeds.sources {
        for s in sources {
            if s.kind != SourceKind::Regulator || is_internal(cx, s) {
                continue;
            }
            if power.is_rail(*net) {
                by_rail.entry(*net).or_default().insert(driver(cx, s));
            } else if power.switching_nodes.contains(net)
                && !matches!(
                    cx.classes().get(s.part),
                    PartClass::Regulator {
                        kind: Some(RegulatorKind::Boost | RegulatorKind::BuckBoost)
                    }
                )
            {
                for l in feeds
                    .links_at(*net)
                    .filter(|l| l.kind == LinkKind::Inductor)
                {
                    let far = if l.a == *net { l.b } else { l.a };
                    if power.is_rail(far) {
                        by_rail.entry(far).or_default().insert(driver(cx, s));
                    }
                }
            }
        }
    }
    by_rail
}

fn parallel(cx: &Ctx, rail: NetId, outputs: &Drivers) -> Finding {
    let parts = parts(outputs);
    cx.finding(&META)
        .net(rail)
        .parts(parts.iter().copied())
        .message(format!(
            "the outputs of {} all drive {}: parallel regulators fight, the higher one takes the load",
            designators(cx, parts.iter().copied()),
            cx.board().net(rail).name
        ))
        .fix("one regulator for the current needed, a part made for paralleling with ballast, or ORing diodes when two sources are meant (PIN-12)")
        .build()
}

/// Internal supplies tied to each other, with nothing else on the net
fn tied_supplies(cx: &Ctx, net: NetId, internal: &Drivers) -> Finding {
    let parts = parts(internal);
    cx.finding(&META)
        .net(net)
        .parts(parts.iter().copied())
        .message(format!(
            "the internal supplies of {} all drive {}: each regulates it for its own chip, and they fight",
            designators(cx, parts.iter().copied()),
            cx.board().net(net).name
        ))
        .fix("a net and a capacitor of its own for each internal supply pin")
        .build()
}

/// The internal supplies of other regulators on the rail of one, where the rail is lower than they are or its
/// voltage is not known
fn backfed(cx: &Ctx, rail: NetId, outputs: &Drivers, internal: &Drivers) -> Option<Finding> {
    let owner = units(outputs);
    let others: Drivers = internal
        .iter()
        .filter(|(unit, _)| !owner.contains(unit))
        .copied()
        .collect();
    let least = cx.param(&META, "internal_supply");
    let volts = cx.power_tree().volts(rail);
    if others.is_empty() || volts.is_some_and(|v| v >= least) {
        return None;
    }
    let (driving, pins) = (parts(outputs), parts(&others));
    let name = &cx.board().net(rail).name;
    let (severity, why) = match volts {
        Some(v) => (
            Severity::Error,
            format!(
                "it is at {}, below what such a supply makes, so the pin feeds the whole rail",
                format_si(v, erc_model::Unit::Volt)
            ),
        ),
        None => (
            Severity::Warning,
            "its voltage is not known, and below the internal supply the pin feeds the whole rail"
                .to_owned(),
        ),
    };
    Some(
        cx.finding(&META)
            .severity(severity)
            .net(rail)
            .parts(driving.iter().chain(&pins).copied())
            .message(format!(
                "the internal supply of {} is on {name}, which {} drives: {why}",
                designators(cx, pins.iter().copied()),
                designators(cx, driving.iter().copied()),
            ))
            .fact("internal_supply", least, cx.param_source(&META, "internal_supply"))
            .fix("only a capacitor on the pin, or an external supply in the range its datasheet allows")
            .build(),
    )
}

inventory::submit!(Registered(&Rail18));

#[cfg(test)]
mod tests {
    #[test]
    fn parallel_regulators() {
        let found = crate::testing::fingerprints(&super::Rail18, "rail-18_parallel_regulators");
        assert_eq!(
            found,
            [
                "RAIL-18:net +1V8|part U3|part U4",
                "RAIL-18:net +3V3|part U1|part U2"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn module_regulator_paralleled() {
        // J5 is header J1 of a sensor board linked from its own schematic (the project file's
        // [internals.sensor-board], NET-13): its AMS1117 U1 drives J1.1, and U3 drives the same pin from the host
        let found = crate::testing::fingerprints(&super::Rail18, "rail-18_module_schematic");
        assert_eq!(
            found,
            ["RAIL-18:net /3V3_SENSOR = sensor-board/+3V3|part U3|part sensor-board/U1"],
            "{found:?}"
        );
    }

    #[test]
    fn bluepill_regulator_paralleled() {
        // Blue Pill A (J2 = header P4, J3 = P3): AMS1117 U1 drives its 3V3 pin P3.18 while its own regulator drives
        // it too; Blue Pill B (J4, J5) runs on its own regulator alone
        let found = crate::testing::fingerprints(&super::Rail18, "rail-18_bluepill_regulator");
        assert_eq!(found, ["RAIL-18:net /3V3_EXT|part J3|part U1"], "{found:?}");
    }

    #[test]
    fn internal_supply_that_drives_the_rail() {
        // U3's VCC on +3V3 and the tied VCC pins of U6 and U7 are errors, U5's on a rail of unknown voltage is a
        // warning. Quiet: U9's on the +5V of U8, U10's on a net of its own
        let case = "rail-18_internal_supply_low";
        let found = crate::testing::fingerprints(&super::Rail18, case);
        assert_eq!(
            found,
            [
                "RAIL-18:net +3V3|part U2|part U3",
                "RAIL-18:net /+VAUX|part U4|part U5",
                "RAIL-18:net /+VCC_TIED|part U6|part U7",
            ],
            "{found:?}"
        );
        let report =
            crate::testing::report_with(&super::Rail18, case, &crate::RunOptions::default());
        let warnings: Vec<&str> = report
            .findings
            .iter()
            .filter(|f| f.severity() == crate::Severity::Warning)
            .map(|f| f.message.as_str())
            .collect();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("U5"), "{warnings:?}");
    }

    #[test]
    fn internal_supply_on_an_external_rail() {
        // U2 takes its VCC from the 5 V of U1; U3 and U4 share a rail
        let found = crate::testing::fingerprints(&super::Rail18, "rail-18_external_vcc");
        assert_eq!(found, ["RAIL-18:net +3V3|part U3|part U4",], "{found:?}");
    }
}
