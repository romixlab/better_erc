//! `DBG-12` No 0R series resistor where one would help debugging

use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::class::TranslatorClass;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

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

/// The most parts or pins of a kind the message names
const NAMED_MAX: usize = 8;

impl Check for Dbg12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Candidates of two kinds, in one finding for the board: the channels of a translator without a direction pin that
    /// no resistor or jumper footprint, fitted or not, goes around, and the strap pins that are tied to a rail or a
    /// ground with no resistor between. Whether a footprint is worth its place is the reviewer's decision.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let channels = bare_channels(cx);
        let straps: Vec<PinId> = cx
            .view()
            .fitted_components()
            .flat_map(|part| tied_straps(cx, part))
            .collect();
        finding(cx, &channels, &straps).into_iter().collect()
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

/// Whether a resistor, jumper or net tie, fitted or not, has one end on each net. Of a resistor array one element must:
/// an array with pull-ups for both nets goes around nothing.
fn bypassed(cx: &Ctx, x: NetId, y: NetId) -> bool {
    let b = cx.board();
    net_pins(b, x).any(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        let on_both = b.part(part).pins.iter().any(|p| b.pin(*p).net == Some(y));
        // No edges: the array is not fitted, or its elements are not known
        let mut ends = cx
            .conduction()
            .edges_at(x)
            .filter(|edge| edge.part == part)
            .map(|edge| edge.far(x))
            .peekable();
        on_both
            && (class.is_dc_tie()
                || class.is_resistor() && (ends.peek().is_none() || ends.any(|end| end == y)))
    })
}

/// The one finding of the board; `None` without a place of either kind
fn finding(
    cx: &Ctx,
    channels: &BTreeMap<PartId, Vec<[PinId; 2]>>,
    straps: &[PinId],
) -> Option<Finding> {
    let b = cx.board();
    let mut places: Vec<String> = Vec::new();
    let mut fixes: Vec<&str> = Vec::new();
    if !channels.is_empty() {
        let mut names: Vec<&str> = channels
            .keys()
            .map(|part| b.part(*part).designator.as_str())
            .collect();
        names.sort_by(|x, y| natural_cmp(x, y));
        places.push(format!(
            "no footprint bypasses a channel of {}",
            first_of(&names, NAMED_MAX)
        ));
        fixes.push("an unfitted 0 Ω footprint across a translator channel, where both sides stand the higher level");
    }
    if !straps.is_empty() {
        let mut names: Vec<String> = straps
            .iter()
            .map(|pin| format!("{} ({})", b.pin_name(*pin), b.pin(*pin).name))
            .collect();
        names.sort_by(|x, y| natural_cmp(x, y));
        places.push(format!(
            "no resistor to move between a rail or ground and {}",
            first_of(&names, NAMED_MAX)
        ));
        fixes.push("a resistor from an uncertain strap to the level in use, and an unfitted footprint to the other");
    }
    if places.is_empty() {
        return None;
    }
    let strapped = straps.iter().map(|pin| b.pin(*pin).part);
    let parts: BTreeSet<PartId> = channels.keys().copied().chain(strapped).collect();
    let pins = channels.values().flatten().flatten().chain(straps);
    Some(
        cx.finding(&META)
            .parts(parts)
            .related_pins(pins.copied())
            .message(format!(
                "places where a change after assembly takes a wire or a cut trace: {}",
                places.join("; ")
            ))
            .fix(fixes.join("; "))
            .candidate()
            .build(),
    )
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

inventory::submit!(Registered(&Dbg12));

#[cfg(test)]
mod tests {
    #[test]
    fn places_for_a_resistor() {
        // U1: no footprint around its two channels. U3: its strap is on ground. Right or not judged: U2 (unfitted
        // 0 Ω around both channels), U4 (its strap has a pull-down), U5 (a translator with a direction pin)
        let found = crate::testing::fingerprints(&super::Dbg12, "dbg-12_rework_footprints");
        assert_eq!(found, ["DBG-12:part U1|part U3"], "{found:?}");
    }

    #[test]
    fn an_array_of_pull_ups_is_no_bypass() {
        // RN1 pulls up both sides of both channels of U1
        let found = crate::testing::fingerprints(&super::Dbg12, "dbg-12_pull_up_array");
        assert_eq!(found, ["DBG-12:part U1"], "{found:?}");
    }

    #[test]
    fn both_kinds_in_one_message() {
        let name = "dbg-12_rework_footprints";
        let report =
            crate::testing::report_with(&super::Dbg12, name, &crate::RunOptions::default());
        let message = &report.candidates[0].message;
        assert!(message.contains("a channel of U1;"), "{message}");
        assert!(message.contains("and U3.3 ("), "{message}");
    }
}
