//! `DBG-12` No 0R series resistor where one would help debugging

use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::class::TranslatorClass;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId};
use std::collections::BTreeMap;

pub struct Dbg12;

static META: CheckMeta = CheckMeta {
    id: "DBG-12",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Dbg12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Candidates of two kinds, one finding per part: the channels of a translator without a direction pin that no
    /// resistor or jumper footprint, fitted or not, goes around, and the strap pins that are tied to a rail or a
    /// ground with no resistor between. Whether a footprint is worth its place is the reviewer's decision.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let channels = bare_channels(cx)
            .into_iter()
            .map(|(part, pins)| channel_finding(cx, part, &pins));
        let straps = cx.view().fitted_components().filter_map(|part| {
            let pins = tied_straps(cx, part);
            (!pins.is_empty()).then(|| strap_finding(cx, part, &pins))
        });
        channels.chain(straps).collect()
    }
}

/// The pins of the channels in use of each translator that finds the direction by itself, or is a pass gate, where
/// nothing joins the two sides around it
fn bare_channels(cx: &Ctx) -> BTreeMap<PartId, Vec<[PinId; 2]>> {
    let b = cx.board();
    let mut out: BTreeMap<PartId, Vec<[PinId; 2]>> = BTreeMap::new();
    for edge in &cx.conduction().edges {
        let PartClass::Translator { class } = cx.classes().get(edge.part) else {
            continue;
        };
        if !cx.fitted(edge.part)
            || !matches!(edge.element, Element::PassGate | Element::Buffered)
            || matches!(
                class,
                None | Some(TranslatorClass::Buffer | TranslatorClass::DirectionPin)
            )
        {
            continue;
        }
        let pins = [edge.pins.0, edge.pins.1];
        let [Some(x), Some(y)] = pins.map(|pin| b.pin(pin).net) else {
            continue;
        };
        let used = |net: NetId| {
            !cx.power().is_power_net(net)
                && b.net(net).kind != NetKind::Unconnected
                && net_pins(b, net).any(|pin| b.pin(pin).part != edge.part)
        };
        if x != y && used(x) && used(y) && !bypassed(cx, x, y) {
            out.entry(edge.part).or_default().push(pins);
        }
    }
    out
}

/// Whether a resistor, jumper or net tie, fitted or not, has one end on each net
fn bypassed(cx: &Ctx, x: NetId, y: NetId) -> bool {
    let b = cx.board();
    net_pins(b, x).any(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        (class.is_resistor() || class.is_dc_tie())
            && b.part(part).pins.iter().any(|p| b.pin(*p).net == Some(y))
    })
}

fn channel_finding(cx: &Ctx, part: PartId, channels: &[[PinId; 2]]) -> Finding {
    let b = cx.board();
    let name = &b.part(part).designator;
    let shown: Vec<String> = channels
        .iter()
        .map(|pins| {
            let ends = pins.map(|pin| {
                let net = b.pin(pin).net.map_or("", |net| b.net(net).name.as_str());
                format!("{} on {net}", b.pin_name(pin))
            });
            ends.join(" to ")
        })
        .collect();
    cx.finding(&META)
        .part(part)
        .key("bypass")
        .related_pins(channels.iter().flatten().copied())
        .message(format!(
            "no footprint bypasses {name} ({}): when the translator turns out too weak or too slow for a signal, the way around it is a wire",
            and_list(&shown)
        ))
        .fix("an unfitted 0 Ω footprint from one side of each such channel to the other, where both sides stand the higher of the two levels")
        .candidate()
        .build()
}

/// The strap pins of a part straight on a rail or a ground
fn tied_straps(cx: &Ctx, part: PartId) -> Vec<PinId> {
    if !cx.classes().get(part).is_ic() {
        return Vec::new();
    }
    cx.pins()
        .of_part(cx.view(), part, |u| u == PinUse::Strap)
        .filter(|pin| {
            let net = cx.board().pin(*pin).net;
            net.is_some_and(|net| cx.power().is_power_net(net))
        })
        .collect()
}

fn strap_finding(cx: &Ctx, part: PartId, pins: &[PinId]) -> Finding {
    let (is, has) = if pins.len() == 1 {
        ("is", "its strap has")
    } else {
        ("are", "these straps have")
    };
    cx.finding(&META)
        .part(part)
        .key("strap")
        .related_pins(pins.iter().copied())
        .message(format!(
            "{} {is} tied straight to a rail or ground: the other level takes a cut trace, since {has} no resistor to move",
            pin_list(cx, pins)
        ))
        .fix("a resistor to the level in use, and an unfitted footprint to the other one, where the datasheet or the need is not certain")
        .candidate()
        .build()
}

inventory::submit!(Registered(&Dbg12));

#[cfg(test)]
mod tests {
    #[test]
    fn places_for_a_resistor() {
        // U1: no footprint around its two channels. U3: its strap is on ground. Right or not judged: U2 (unfitted
        // 0 Ω around both channels), U4 (its strap has a pull-down), U5 (a translator with a direction pin)
        let found = crate::testing::fingerprints(&super::Dbg12, "dbg-12_rework_footprints");
        assert_eq!(found, ["DBG-12:part U1", "DBG-12:part U3"], "{found:?}");
    }
}
