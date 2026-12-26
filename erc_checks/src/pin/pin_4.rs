//! `PIN-4` No overcurrent protection on a power input

use super::{Port, Way, designators, loads_on, pin_list, ports, power_path};
use crate::bat::lithium::{names_any, texts, words};
use crate::board_facts::{Damage, Fact, FactRules, Follows};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::feed::LinkKind;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::class::RegulatorKind;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Pin4;

static META: CheckMeta = CheckMeta {
    id: "PIN-4",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::PinRoles,
    ],
    overlaps: &[],
    params: &[],
};

const FACTS: FactRules = FactRules {
    damage: Damage::UnlessHost("the host board limits the current it hands out"),
    follows: &[Follows::toned_where(
        Fact::HostBoard,
        "at a power input on a connector to the host",
        "the fuse or current limit is on the host board",
    )],
};

impl Check for Pin4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// A connector or battery pin that brings power in and reaches the power pins of a part (a regulator's input,
    /// an IC) with no fuse on the way; a load switch or eFuse is the protection, not a load, and
    /// a reference input draws no supply current. A coin cell limits its own current ([`self_limited`]). Self-limiting
    /// sources (a USB host port) are reported too until the project file can exempt them (CFG-2).
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let feeds = cx.feeds();
        let mut out = Vec::new();
        for (port, way) in ports(cx) {
            if way != Way::In {
                continue;
            }
            let reached = feeds.reach([port.net], &|l| power_path(l) && l.kind != LinkKind::Fuse);
            let loads: Vec<_> = loads_on(cx, reached.keys().copied())
                .into_iter()
                .filter(|p| {
                    cx.classes().get(b.pin(*p).part) != PartClass::LoadSwitch
                        && cx.pins().what(*p) != Some(PinUse::Reference)
                })
                .collect();
            if loads.is_empty() || self_limited(cx, &port, &loads) {
                continue;
            }
            let load_nets: BTreeSet<NetId> = loads.iter().filter_map(|p| b.pin(*p).net).collect();
            let between: BTreeSet<PartId> = load_nets
                .iter()
                .flat_map(|n| reached[n].iter().copied())
                .collect();
            let path = if between.is_empty() {
                String::new()
            } else {
                format!(" through {}", designators(cx, between.iter().copied()))
            };
            out.push(
                cx.finding(&META)
                    .pins(port.pins.iter().copied())
                    .net(port.net)
                    .related_parts(between.iter().copied())
                    .related_parts(loads.iter().map(|p| b.pin(*p).part))
                    .message(format!(
                        "power comes in on {} ({}) and reaches {}{path} with no fuse, polyfuse or eFuse on the way",
                        pin_list(cx, &port.pins),
                        b.net(port.net).name,
                        designators(cx, loads.iter().map(|p| b.pin(*p).part)),
                    ))
                    .follows(Fact::HostBoard, cx.host_connectors().contains(&port.part))
                    .fix("a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage")
                    .build(),
            );
        }
        out
    }
}

/// Whether a port is a battery whose own resistance limits its current: a coin cell by its texts, or a cell of no
/// stated type, with no charger on its net, that keeps only backup domains alive
fn self_limited(cx: &Ctx, port: &Port, loads: &[PinId]) -> bool {
    if cx.classes().get(port.part) != PartClass::Battery {
        return false;
    }
    let texts: Vec<String> = texts(cx, port.part)
        .into_iter()
        .map(|(text, _)| text.to_uppercase())
        .collect();
    texts.iter().any(|t| coin_cell(t))
        || !texts.iter().any(|t| large_cell(t))
            && !charged(cx, port.net)
            && loads.iter().all(|p| backup_pin(cx, *p))
}

/// Whether an upper-case text names a coin cell: `CR2032`, `BR1632A`, `LIR2450`, `coin cell`. `CR123A` and `CR17345`
/// are cylinders that give amperes.
fn coin_cell(text: &str) -> bool {
    let words: Vec<&str> = words(text).collect();
    let sized = |word: &str| {
        ["CR", "BR", "LIR", "ML", "VL"].iter().any(|code| {
            word.strip_prefix(code).is_some_and(|rest| {
                let suffix = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                rest.len() - suffix.len() == 4
                    && suffix.len() <= 3
                    && suffix.chars().all(|c| c.is_ascii_alphabetic())
            })
        })
    };
    words.iter().any(|w| sized(w)) || names_any(&words, &["COINCELL", "BUTTONCELL"])
}

/// Whether an upper-case text names a cell that gives amperes into a short
fn large_cell(text: &str) -> bool {
    let words: Vec<&str> = words(text).collect();
    ["CR123", "14500", "18650", "21700"]
        .iter()
        .any(|size| words.iter().any(|w| w.contains(size)))
        || names_any(
            &words,
            &[
                "LIION",
                "LITHIUMION",
                "LIPO",
                "LIFEPO",
                "NIMH",
                "NICD",
                "ALKALINE",
            ],
        )
}

/// Whether a fitted charger is on a battery's net: the cell is large enough to be worth charging
fn charged(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let charger = PartClass::Regulator {
        kind: Some(RegulatorKind::Charger),
    };
    net_pins(b, net)
        .map(|p| b.pin(p).part)
        .any(|part| cx.fitted(part) && cx.classes().get(part) == charger)
}

/// Whether a part is a real-time clock by its texts
fn real_time_clock(cx: &Ctx, part: PartId) -> bool {
    texts(cx, part).into_iter().any(|(text, _)| {
        let text = text.to_uppercase();
        let words: Vec<&str> = words(&text).collect();
        words.contains(&"RTC") || names_any(&words, &["REALTIMECLOCK"])
    })
}

/// Whether a load is the backup supply of a programmable part or a clock that runs from another supply: `VBAT`
/// beside a `VDD` or `VCC` on another net. The `VBAT` of other parts can be the main supply (a display's pump input).
fn backup_pin(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let p = b.pin(pin);
    p.name == "VBAT"
        && (cx.classes().get(p.part).is_programmable() || real_time_clock(cx, p.part))
        && b.part(p.part).pins.iter().map(|q| b.pin(*q)).any(|q| {
            matches!(q.name.as_str(), "VDD" | "VCC")
                && q.etype.get() == Some(&EcadPinType::PowerIn)
                && q.net.is_some()
                && q.net != p.net
        })
}

inventory::submit!(Registered(&Pin4));

#[cfg(test)]
mod tests {
    #[test]
    fn cells_by_their_texts() {
        for text in [
            "CR2032",
            "BR1632A",
            "LIR2450",
            "HOLDER FOR A COIN CELL",
            "COIN-CELL",
        ] {
            assert!(super::coin_cell(text), "{text}");
        }
        for text in ["CR123A", "CR17345", "18650", "LI-ION", "BATTERY CELL"] {
            assert!(!super::coin_cell(text), "{text}");
        }
        for text in ["CR123A", "INR18650-35E", "LI-ION", "2X AA ALKALINE"] {
            assert!(super::large_cell(text), "{text}");
        }
        assert!(!super::large_cell("BATTERY HOLDER"));
    }

    #[test]
    fn unfused_inputs() {
        let found = crate::testing::fingerprints(&super::Pin4, "pin-4_unfused_inputs");
        assert_eq!(
            found,
            ["PIN-4:net +12V_IN|pin J1.1", "PIN-4:net /VBAT|pin BT1.1"],
            "{found:?}"
        );
    }

    #[test]
    fn cells_that_run_the_board() {
        // Reported: a cell on the pump input of a display, a cell with a charger. Quiet: a cell behind a clock chip
        let found = crate::testing::fingerprints(&super::Pin4, "pin-4_main_cells");
        assert_eq!(
            found,
            [
                "PIN-4:net /+VCHARGED|pin BT2.1",
                "PIN-4:net /+VDISP|pin BT1.1"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn coin_cells_and_references() {
        // Quiet: a CR2032, a holder that only backs up VBAT, a reference input. Reported: an 18650, a cell that runs U5
        let found = crate::testing::fingerprints(&super::Pin4, "pin-4_small_cells");
        assert_eq!(
            found,
            ["PIN-4:net /+VCELL|pin BT3.1", "PIN-4:net /+VMAIN|pin BT4.1",],
            "{found:?}"
        );
    }
}
