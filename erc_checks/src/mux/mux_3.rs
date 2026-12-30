//! `MUX-3` GreenPAK with unused pins

use crate::meta::*;
use crate::text::{first_of, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Mux3;

static META: CheckMeta = CheckMeta {
    id: "MUX-3",
    category: "MUX",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[],
};

/// How the names of configurable mixed-signal parts begin: Renesas GreenPAK, TI TPLD. `SLG59` are load switches.
const FAMILIES: [&str; 3] = ["SLG46", "SLG47", "TPLD"];

/// How the names of their free pins begin, the longest first
const PORTS: [&str; 4] = ["GPIO", "GPI", "GPO", "IO"];

/// Most nets the message names
const NAMED_MAX: usize = 8;

impl Check for Mux3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One candidate for each GreenPAK with unconnected ports on a sheet that has enables, power-goods or resets it is
    /// not on
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|part| is_configurable(cx, *part))
            .filter_map(|part| candidate(cx, part))
            .collect()
    }
}

fn is_configurable(cx: &Ctx, part: PartId) -> bool {
    let lib_id = cx.board().part(part).lib_id.as_str();
    let symbol = lib_id.rsplit(':').next().unwrap_or(lib_id);
    let value = cx.view().value_text(part).unwrap_or("");
    [symbol, value].iter().any(|name| {
        let name = name.trim().to_uppercase();
        FAMILIES.iter().any(|family| name.starts_with(family))
    })
}

/// `IO4`, `GPIO`, `GPI0 [PIN 2]`
fn is_port(name: &str) -> bool {
    let name = name.to_uppercase();
    PORTS
        .iter()
        .find_map(|port| name.strip_prefix(port))
        .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphabetic()))
}

fn candidate(cx: &Ctx, part: PartId) -> Option<Finding> {
    let b = cx.board();
    let p = b.part(part);
    let free: Vec<PinId> = p
        .pins
        .iter()
        .copied()
        .filter(|pin| is_port(&b.pin(*pin).name) && connected(cx, *pin).is_none())
        .collect();
    let nets = controls(cx, part);
    if free.is_empty() || nets.is_empty() {
        return None;
    }
    let names: Vec<&str> = nets.iter().map(|net| b.net(*net).name.as_str()).collect();
    Some(
        cx.finding(&META)
            .part(part)
            .related_pins(free.iter().copied())
            .related_nets(nets.iter().copied())
            .message(format!(
                "{} is configurable and has {} without a use: {}. Its sheet has {} that it could watch, delay or drive",
                p.designator,
                if free.len() == 1 { "a pin" } else { "pins" },
                pin_list(cx, &free),
                first_of(&names, NAMED_MAX)
            ))
            .fix("route the enables, power-goods and resets that a later fix may need to the free pins, with a 0 Ω resistor where the direct way stays the default")
            .candidate()
            .build(),
    )
}

/// The enables, power-goods and resets of the other parts on the sheet of `part` that it has no pin on
fn controls(cx: &Ctx, part: PartId) -> BTreeSet<NetId> {
    let b = cx.board();
    let own: BTreeSet<NetId> = b
        .part(part)
        .pins
        .iter()
        .filter_map(|pin| b.pin(*pin).net)
        .collect();
    let is_control = |what: PinUse| {
        matches!(
            what,
            PinUse::Enable { .. } | PinUse::Reset { .. } | PinUse::PowerGood
        )
    };
    cx.view()
        .fitted_components()
        .filter(|other| *other != part && b.part(*other).sheet == b.part(part).sheet)
        .flat_map(|other| cx.pins().of_part(cx.view(), other, is_control))
        .filter_map(|pin| connected(cx, pin))
        .filter(|net| !cx.power().is_power_net(*net) && !own.contains(net))
        .collect()
}

inventory::submit!(Registered(&Mux3));

#[cfg(test)]
mod tests {
    #[test]
    fn free_ports_near_control_nets() {
        // U1 has free ports beside the enable and power-good of U2. Right: U3 has none free, U4 is a load switch
        let found = crate::testing::fingerprints(&super::Mux3, "mux-3_free_pins");
        assert_eq!(found, ["MUX-3:part U1"], "{found:?}");
    }

    #[test]
    fn names_of_ports() {
        assert!(
            ["IO4", "GPIO", "GPI0", "IO12_SCL"]
                .iter()
                .all(|n| super::is_port(n))
        );
        assert!(
            !["VDD", "IOUT", "GND", "SCL"]
                .iter()
                .any(|n| super::is_port(n))
        );
    }
}
