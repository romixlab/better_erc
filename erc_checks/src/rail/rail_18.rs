//! `RAIL-18` Two regulator outputs tied together

use super::designators;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::feed::{LinkKind, Source, SourceKind};
use erc_analysis::pins::PinUse;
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
    params: &[],
};

impl Check for Rail18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A rail driven by the outputs of two or more fitted regulators: their output pins on it, or (a buck or a
    /// converter of unknown kind) the far side of the inductor on their switching node. No part data says which
    /// parts are made for paralleling yet, so every such rail is reported. A module's own regulator (part internals,
    /// CFG-11) counts as one regulator however many of its pins and header parts reach the rail. The pin of a
    /// regulator's own internal supply (`VCC`, `INTVCC`) is no output: many take an external 5 V there instead.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let feeds = cx.feeds();
        let output = |s: &&Source| {
            s.kind == SourceKind::Regulator && cx.pins().what(s.pin) != Some(PinUse::InternalSupply)
        };
        // The regulators on each rail, each as its part, or as its module's join when it is a module's own regulator
        // reaching the rail through several pins and parts (one Blue Pill's two 3V3 pins)
        let mut by_rail: BTreeMap<NetId, BTreeSet<(Unit, PartId)>> = BTreeMap::new();
        for (net, sources) in &feeds.sources {
            for s in sources.iter().filter(output) {
                let unit = b
                    .internals
                    .joins
                    .iter()
                    .position(|j| j.pins.contains(&s.pin))
                    .map_or(Unit::Part(s.part), Unit::Module);
                if power.is_rail(*net) {
                    by_rail.entry(*net).or_default().insert((unit, s.part));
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
                            by_rail.entry(far).or_default().insert((unit, s.part));
                        }
                    }
                }
            }
        }
        by_rail
            .into_iter()
            .filter(|(_, units)| {
                units.iter().map(|(u, _)| u).collect::<BTreeSet<_>>().len() > 1
            })
            .map(|(rail, units)| {
                let parts: BTreeSet<PartId> = units.into_iter().map(|(_, p)| p).collect();
                cx.finding(&META)
                    .net(rail)
                    .parts(parts.iter().copied())
                    .message(format!(
                        "the outputs of {} all drive {}: parallel regulators fight, the higher one takes the load",
                        designators(cx, parts.iter().copied()),
                        b.net(rail).name
                    ))
                    .fix("one regulator for the current needed, a part made for paralleling with ballast, or ORing diodes when two sources are meant (PIN-12)")
                    .build()
            })
            .collect()
    }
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
    fn internal_supply_on_an_external_rail() {
        // U2 takes its VCC from the 5 V of U1; U3 and U4 share a rail
        let found = crate::testing::fingerprints(&super::Rail18, "rail-18_external_vcc");
        assert_eq!(found, ["RAIL-18:net +3V3|part U3|part U4",], "{found:?}");
    }
}
