//! Pins that carry the supply a chip makes for itself (VCAP, INTVCC, VDDCR), for `DEC-5`: left open, led to a
//! connector, or loaded with another chip. What the datasheet allows there is rarely in the part data, so these are
//! candidates to look up.

use crate::meta::CheckMeta;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::feed::{LinkKind, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::power_tree::VoltageBy;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The findings on the internal supplies of every fitted IC
pub(super) fn judge(cx: &Ctx, meta: &'static CheckMeta) -> Vec<Finding> {
    let b = cx.board();
    let mut out = Vec::new();
    for part in cx.view().fitted_components() {
        if !cx.classes().get(part).is_ic() {
            continue;
        }
        let asked = asked_pins(cx, part);
        let mut open: Vec<PinId> = Vec::new();
        let mut by_net: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
        for pin in cx
            .pins()
            .of_part(cx.view(), part, |u| u == PinUse::InternalSupply)
        {
            match b.pin(pin).net {
                Some(net) if supplied_from_outside(cx, part, net) => {}
                Some(net) if !is_open(cx, part, net) => by_net.entry(net).or_default().push(pin),
                _ if !asked.contains(&pin) => open.push(pin),
                _ => {}
            }
        }
        if !open.is_empty() {
            out.push(left_open(cx, meta, &open));
        }
        out.extend(
            by_net
                .iter()
                .filter_map(|(net, pins)| used_outside(cx, meta, part, *net, pins)),
        );
    }
    out
}

/// The pins at which the part data asks for a part: the checks on required parts judge these
fn asked_pins(cx: &Ctx, part: PartId) -> BTreeSet<PinId> {
    cx.part_data()
        .get(part)
        .into_iter()
        .flat_map(|entry| &entry.data.required)
        .flat_map(|required| named_pins(cx.view(), part, &required.pins))
        .collect()
}

/// Whether only the part's own pins and test points are on a net
fn is_open(cx: &Ctx, part: PartId, net: NetId) -> bool {
    net_pins(cx.board(), net).all(|p| {
        let other = cx.board().pin(p).part;
        other == part || !cx.fitted(other) || cx.classes().get(other) == PartClass::TestPoint
    })
}

/// Whether the internal regulator is not used: the pin is tied to a supply of the part, or something else feeds its
/// net. A connector feeds it only when the net has the voltage of a rail; else the chip's supply is led out there.
fn supplied_from_outside(cx: &Ctx, part: PartId, net: NetId) -> bool {
    let b = cx.board();
    let feeds = cx.feeds();
    let rail = cx
        .power_tree()
        .voltage(net)
        .is_some_and(|v| matches!(v.value.1, VoltageBy::Name | VoltageBy::Project));
    cx.power().is_ground(net)
        || feeds
            .sources_on(net)
            .iter()
            .any(|s| s.part != part && (rail || s.kind != SourceKind::Connector))
        || feeds.links_at(net).any(|l| {
            matches!(
                l.kind,
                LinkKind::Inductor | LinkKind::Ferrite | LinkKind::NetTie
            )
        })
        || net_pins(b, net)
            .any(|p| b.pin(p).part == part && cx.pins().what(p) == Some(PinUse::Supply))
}

fn left_open(cx: &Ctx, meta: &'static CheckMeta, pins: &[PinId]) -> Finding {
    cx.finding(meta)
        .pins(pins.iter().copied())
        .message(format!(
            "{} {} connected to nothing: a chip's internal supply usually needs a capacitor there",
            pin_list(cx, pins),
            if pins.len() == 1 { "is" } else { "are" }
        ))
        .fix("the capacitor the datasheet gives for this pin; if it allows an open pin, waive this")
        .candidate()
        .build()
}

/// An internal supply that a connector or another chip is on
fn used_outside(
    cx: &Ctx,
    meta: &'static CheckMeta,
    part: PartId,
    net: NetId,
    pins: &[PinId],
) -> Option<Finding> {
    let b = cx.board();
    let others: Vec<PinId> = net_pins(b, net)
        .filter(|p| b.pin(*p).part != part && cx.fitted(b.pin(*p).part))
        .collect();
    let of = |wanted: &dyn Fn(PinId) -> bool| -> BTreeSet<PartId> {
        others
            .iter()
            .filter(|p| wanted(**p))
            .map(|p| b.pin(*p).part)
            .collect()
    };
    let connectors = of(&|p| cx.classes().get(b.pin(p).part).is_connector());
    let loads = of(&|p| {
        cx.classes().get(b.pin(p).part).is_ic() && cx.pins().what(p) == Some(PinUse::Supply)
    });
    let mut said = Vec::new();
    if !connectors.is_empty() {
        said.push(format!(
            "goes to {}",
            designators(cx, connectors.iter().copied())
        ));
    }
    if !loads.is_empty() {
        said.push(format!(
            "supplies {}",
            designators(cx, loads.iter().copied())
        ));
    }
    if said.is_empty() {
        return None;
    }
    Some(
        cx.finding(meta)
            .net(net)
            .pins(pins.iter().copied())
            .related_parts(connectors.into_iter().chain(loads))
            .message(format!(
                "{} is the supply a chip makes for itself, and {} {}: noise, a discharge or a load there disturbs the chip",
                pin_list(cx, pins),
                b.net(net).name,
                and_list(&said)
            ))
            .fix("keep the net to the chip and its capacitor, unless the datasheet allows an external load")
            .candidate()
            .build(),
    )
}
