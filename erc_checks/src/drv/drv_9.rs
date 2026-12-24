//! `DRV-9` Relay without a flyback diode

use super::{designators, relay_coil, unclamped};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::{NetId, PartClass, PartId};
use std::collections::BTreeSet;

pub struct Drv9;

static META: CheckMeta = CheckMeta {
    id: "DRV-9",
    category: "DRV",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Drv9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A fitted electromechanical relay with a pin switched by a transistor or an IC output and no diode, TVS or
    /// RC across the coil or the switch. The coil's pins are read from the part data, the symbol's drawing or their
    /// names. Where none tells them from the contacts, one warning per relay says so. A relay no switch drives is
    /// not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for k in cx.view().fitted_components() {
            if cx.classes().get(k) != PartClass::Relay {
                continue;
            }
            let switched = unclamped(cx, k, true);
            if switched.is_empty() {
                continue;
            }
            if relay_coil::coil_pins(cx, k).is_none() {
                out.push(unknown_coil(cx, k, &switched));
                continue;
            }
            for (net, switches) in switched {
                out.push(
                    cx.finding(&META)
                        .part(k)
                        .net(net)
                        .related_parts(switches.iter().copied())
                        .message(format!(
                            "relay {} is switched on {} by {} with no flyback diode, TVS or RC: the coil's kick takes the switch into avalanche",
                            b.part(k).designator,
                            b.net(net).name,
                            designators(cx, switches.iter().copied())
                        ))
                        .fix("a diode across the coil (cathode to the supply side), with a Zener in series for fast release; or a TVS where the driver has the headroom")
                        .build(),
                );
            }
        }
        out
    }
}

/// The one finding on a relay whose coil is not known, with the switched nets that may be the coil's
fn unknown_coil(cx: &Ctx, relay: PartId, switched: &[(NetId, BTreeSet<PartId>)]) -> Finding {
    let b = cx.board();
    let nets: Vec<&str> = switched
        .iter()
        .map(|(net, _)| b.net(*net).name.as_str())
        .collect();
    let switches = switched.iter().flat_map(|(_, parts)| parts).copied();
    let switches: BTreeSet<PartId> = switches.collect();
    cx.finding(&META)
        .severity(Severity::Warning)
        .part(relay)
        .related_nets(switched.iter().map(|(net, _)| *net))
        .related_parts(switches.iter().copied())
        .message(format!(
            "which pins of relay {} are its coil is not known, and {} switched with no flyback diode, TVS or RC: {}",
            b.part(relay).designator,
            if nets.len() == 1 { "a pin of it is" } else { "pins of it are" },
            nets.join(", ")
        ))
        .fix("the coil's pads in the part data ([[part.coil]]), or a symbol with the coil's pins named A1 and A2; and a diode across the coil where it has none")
        .build()
}

inventory::submit!(Registered(&Drv9));

#[cfg(test)]
mod tests {
    use crate::{RunOptions, Severity, run_with};

    #[test]
    fn relay_without_flyback() {
        let found = crate::testing::fingerprints(&super::Drv9, "drv-9_relay_flyback");
        assert_eq!(found, ["DRV-9:net /K1_COIL|part K1"], "{found:?}");
    }

    #[test]
    fn contacts_are_no_coil() {
        // K1's set coil has a diode and its reset coil none; its contacts carry a transceiver's CAN lines and a load
        // transistor. K2 has its coil on A1 and A2 with a diode, and a transistor on contact 14.
        let found = crate::testing::fingerprints(&super::Drv9, "drv-9_relay_contacts");
        assert_eq!(found, ["DRV-9:net /K1_RESET|part K1"], "{found:?}");
    }

    #[test]
    fn a_linked_board_keeps_its_drawn_coils() {
        let (host, relays) = ("drv-9_relay_flyback", "drv-9_relay_contacts");
        let design = crate::testing::linked(host, relays);
        let report = run_with(&[&super::Drv9], &design, &RunOptions::default()).unwrap();
        let mut found: Vec<&str> = report.findings.iter().map(|f| &*f.fingerprint).collect();
        found.sort_unstable();
        let on_linked = format!("DRV-9:net {relays}/K1_RESET|part {relays}/K1");
        assert_eq!(found, ["DRV-9:net /K1_COIL|part K1", &on_linked]);
    }

    #[test]
    fn an_unknown_coil_is_one_warning_for_the_relay() {
        // Relays with unnamed pins and nothing drawn, some of them with two pins on switched lines
        let report = crate::testing::report_with(
            &super::Drv9,
            "ser-25_termination_without_power",
            &RunOptions::default(),
        );
        assert!(!report.findings.is_empty());
        for f in &report.findings {
            assert_eq!(f.severity, Severity::Warning, "{}", f.message);
            let kinds: Vec<&str> = f.subjects.iter().map(|s| s.kind.as_str()).collect();
            assert_eq!(kinds, ["part"], "{}", f.message);
        }
        let mut relays: Vec<&str> = report.findings.iter().map(|f| &*f.fingerprint).collect();
        relays.dedup();
        assert_eq!(relays.len(), report.findings.len());
    }

    #[test]
    fn the_part_data_tells_the_coil() {
        // K2 has the pins 1 and 12 of its coil in the part data, its symbol names and draws nothing
        let report = crate::testing::report_with(
            &super::Drv9,
            "rate-18_load_current",
            &RunOptions::default(),
        );
        let known: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .collect();
        assert!(
            known
                .iter()
                .any(|f| f.fingerprint == "DRV-9:net /K2_LOW|part K2"),
            "{:#?}",
            report.findings
        );
    }
}
