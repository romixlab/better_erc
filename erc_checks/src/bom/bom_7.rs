//! `BOM-7` Spare or debug part still fitted for release

use crate::bkf::bkf_9::debug_connectors;
use crate::dbg::programmable;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::connector::is_tag_connect;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::{NetId, PartId, PinId, VariantId};
use std::collections::BTreeSet;

pub struct Bom7;

static META: CheckMeta = CheckMeta {
    id: "BOM-7",
    category: "BOM",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[],
};

/// Whether a part is placed in every build of the board. One that a variant leaves out has been decided on.
fn in_every_build(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let variants = (0..b.variants.len()).map(|i| b.view(Some(VariantId::from_index(i))));
    cx.view().in_bom(part)
        && variants
            .chain(std::iter::once(b.view(None)))
            .all(|view| view.fitted(part))
}

/// The connectors of the debug ports; pads for a probe cable are no part
fn debug_headers(cx: &Ctx) -> BTreeSet<PartId> {
    debug_connectors(cx)
        .into_iter()
        .filter(|part| {
            let footprint = cx.view().field(*part, "Footprint").unwrap_or_default();
            !is_tag_connect(footprint)
        })
        .collect()
}

/// The LEDs that a port pin of an MCU drives, straight or through a series resistor
fn firmware_leds(cx: &Ctx) -> BTreeSet<PartId> {
    let b = cx.board();
    let is_port = |pin: PinId| {
        cx.pins().what(pin) == Some(PinUse::Gpio)
            || cx.pins().drive(pin) == Some(Drive::Bidirectional)
    };
    let mut nets: BTreeSet<NetId> = programmable(cx)
        .into_iter()
        .flat_map(|part| b.part(part).pins.iter().copied())
        .filter(|pin| is_port(*pin))
        .filter_map(|pin| b.pin(pin).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .collect();
    let behind: Vec<NetId> = nets
        .iter()
        .flat_map(|net| series_neighbours(cx.view(), cx.classes(), cx.power(), *net))
        .map(|(_, far)| far)
        .collect();
    nets.extend(behind);
    nets.into_iter()
        .flat_map(|net| net_pins(b, net))
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.classes().get(*part).is_led())
        .collect()
}

impl Check for Bom7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One candidate for the board with the parts of two kinds: the connectors of debug ports, and the LEDs that
    /// firmware drives. Only parts that every build places. `SHORT-3` reports a link fitted across a part.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let placed = |parts: BTreeSet<PartId>| -> BTreeSet<PartId> {
            let kept = parts.into_iter().filter(|p| in_every_build(cx, *p));
            kept.collect()
        };
        let headers = placed(debug_headers(cx));
        let leds = placed(firmware_leds(cx));
        let kinds = [
            (
                &headers,
                "for a debug probe",
                "leave the debug connector out of the production build, unless production or service uses it",
            ),
            (
                &leds,
                "driven by firmware",
                "leave out the LEDs that only bring-up needs",
            ),
        ];
        let (said, fixes): (Vec<String>, Vec<&str>) = kinds
            .into_iter()
            .filter(|(parts, ..)| !parts.is_empty())
            .map(|(parts, what, fix)| {
                let refs = designators(cx, parts.iter().copied());
                (format!("{refs} {what}"), fix)
            })
            .unzip();
        if said.is_empty() {
            return Vec::new();
        }
        vec![
            cx.finding(&META)
                .parts(headers.union(&leds).copied())
                .message(format!("placed in every build: {}", said.join("; ")))
                .fix(fixes.join("; "))
                .candidate()
                .build(),
        ]
    }
}

inventory::submit!(Registered(&Bom7));

#[cfg(test)]
mod tests {
    // One candidate: J1 on the SWD pins, D1 behind R2 on a port pin. Not: J2, a connector for other signals, D2 at the
    // supply, and D3 on a port pin, which the build `Release` leaves out.
    #[test]
    fn bring_up_parts() {
        let found = crate::testing::fingerprints(&super::Bom7, "bom-7_bring_up_parts");
        assert_eq!(found, ["BOM-7:part D1|part J1"], "{found:?}");
    }
}
