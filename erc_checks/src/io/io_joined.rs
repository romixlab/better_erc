//! What goes wrong through transistors and bus switches that are on while every port is in its default state, for `IO-4`
//! and `IO-5`: a half bridge with both transistors on, and a bus switch that joins two nets that are driven already.

use super::io_9::always_drives;
use super::io_default::{
    Deciding, Rests, at_level, drives_by_default, leaves, ports_text, together, with_states,
};
use super::io_levels::on_level;
use crate::drv::drv_15::half_bridges;
use crate::drv::drv_gate::Fet;
use crate::meta::CheckMeta;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::class::Channel;
use erc_model::{NetId, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// Two supplies whose voltages differ by less than this share count as one level
const EQUAL_VOLTS: f64 = 0.05;

/// The half bridges whose two transistors are on together, a short from the rail to ground
pub(super) fn bridges(cx: &Ctx, meta: &'static CheckMeta, wanted: Rests) -> Vec<Finding> {
    let b = cx.board();
    let mut out = Vec::new();
    let mut nodes = BTreeSet::new();
    for (high, low) in half_bridges(cx) {
        let (Some(of_high), Some(of_low)) = (turned_on(cx, &high), turned_on(cx, &low)) else {
            continue;
        };
        let Some(deciding) = together([&of_high, &of_low]) else {
            continue;
        };
        if deciding.is_empty() || !nodes.insert(low.drain) || Rests::of(&deciding, false) != wanted {
            continue;
        }
        let rail = match high.channel {
            Channel::P => high.base,
            Channel::N => high.drain,
        };
        let f = cx
            .finding(meta)
            .net(low.drain)
            .parts([high.part, low.part])
            .related_nets([rail, low.base, high.gate, low.gate])
            .related_pins(deciding.keys().copied())
            .message(format!(
                "{}: before firmware runs, {}, {} {} on together: a short from {} to {}",
                b.net(low.drain).name,
                ports_text(cx, &deciding),
                leaves(&deciding),
                designators(cx, [high.part, low.part]),
                b.net(rail).name,
                b.net(low.base).name,
            ))
            .fix("pulls that hold both transistors off while nothing drives their gates");
        out.push(with_states(cx, f, &deciding).build());
    }
    out
}

/// The pins that leave a transistor on in the default state
fn turned_on(cx: &Ctx, fet: &Fet) -> Option<Deciding> {
    let b = cx.board();
    let gate = net_pins(b, fet.gate).find(|pin| b.pin(*pin).part == fet.part)?;
    at_level(cx, gate, fet.channel == Channel::N)
}

/// What holds one side of a bus switch at a level of its own
enum Side {
    Rail(NetId),
    Outputs(Vec<PinId>, Deciding),
}

impl Side {
    fn of(cx: &Ctx, net: NetId, switch: PartId) -> Option<Side> {
        if cx.power().is_ground(net) {
            return None;
        }
        if cx.power().is_rail(net) {
            return Some(Side::Rail(net));
        }
        let b = cx.board();
        let mut outputs = Vec::new();
        let mut deciding = Deciding::new();
        for pin in net_pins(b, net).filter(|pin| b.pin(*pin).part != switch) {
            if !cx.fitted(b.pin(pin).part) {
                continue;
            }
            if let Some(ports) = drives_by_default(cx, pin) {
                deciding = together([&deciding, &ports])?;
                outputs.push(pin);
            } else if always_drives(cx, pin) {
                outputs.push(pin);
            }
        }
        (!outputs.is_empty()).then_some(Side::Outputs(outputs, deciding))
    }

    fn deciding(&self) -> Deciding {
        match self {
            Side::Rail(_) => Deciding::new(),
            Side::Outputs(_, deciding) => deciding.clone(),
        }
    }

    fn pins(&self) -> &[PinId] {
        match self {
            Side::Rail(_) => &[],
            Side::Outputs(pins, _) => pins,
        }
    }

    fn text(&self, cx: &Ctx) -> String {
        match self {
            Side::Rail(net) => {
                let volts = cx.power_tree().volts(*net);
                let volts = volts.map(|v| format!(" ({})", format_si(v, Unit::Volt)));
                format!("{}{}", cx.board().net(*net).name, volts.unwrap_or_default())
            }
            Side::Outputs(pins, _) => pin_list(cx, pins),
        }
    }
}

/// Whether two sides work against each other once they are joined. Two rails of one level may be one supply.
fn clash(cx: &Ctx, one: &Side, other: &Side) -> bool {
    let (Side::Rail(one), Side::Rail(other)) = (one, other) else {
        return true;
    };
    let volts = |net: &NetId| cx.power_tree().volts(*net);
    match (volts(one), volts(other)) {
        (Some(a), Some(b)) => (a - b).abs() > EQUAL_VOLTS * a.abs().max(b.abs()),
        _ => false,
    }
}

/// The bus and analog switches with one enable that is on by default, and that join two nets which are both held at a
/// level of their own: one finding for each switch
pub(super) fn closed_switches(
    cx: &Ctx,
    meta: &'static CheckMeta,
    wanted: Rests,
) -> Vec<Finding> {
    let mut by_part: BTreeMap<PartId, Vec<&Edge>> = BTreeMap::new();
    for edge in &cx.conduction().edges {
        let is_translator = || cx.classes().get(edge.part).is_translator();
        if edge.element == Element::PassGate && cx.fitted(edge.part) && !is_translator() {
            by_part.entry(edge.part).or_default().push(edge);
        }
    }
    let found = by_part
        .into_iter()
        .filter_map(|(part, edges)| closed_switch(cx, meta, wanted, part, &edges));
    found.collect()
}

fn closed_switch(
    cx: &Ctx,
    meta: &'static CheckMeta,
    wanted: Rests,
    part: PartId,
    edges: &[&Edge],
) -> Option<Finding> {
    let mut enables = cx
        .pins()
        .of_part(cx.view(), part, |what| what.runs_high().is_some());
    let (Some(enable), None) = (enables.next(), enables.next()) else {
        return None;
    };
    let enabling = at_level(cx, enable, on_level(cx, enable)?)?;
    // Which throw of a multiplexer is closed depends on its select inputs
    let is_throw = |edge: &Edge| {
        let ends = [edge.pins.0, edge.pins.1];
        edges.iter().any(|other| {
            *other != edge && (ends.contains(&other.pins.0) || ends.contains(&other.pins.1))
        })
    };
    let (edge, one, other, deciding) = edges
        .iter()
        .filter(|edge| edge.a != edge.b && !is_throw(edge))
        .find_map(|edge| {
            let one = Side::of(cx, edge.a, part)?;
            let other = Side::of(cx, edge.b, part)?;
            let deciding = together([&enabling, &one.deciding(), &other.deciding()])?;
            clash(cx, &one, &other).then_some((edge, one, other, deciding))
        })?;
    if deciding.is_empty() || Rests::of(&deciding, false) != wanted {
        return None;
    }
    let b = cx.board();
    let nets: BTreeSet<NetId> = BTreeSet::from([edge.a, edge.b]);
    let f = cx
        .finding(meta)
        .part(part)
        .nets(nets)
        .related_pins([enable])
        .related_pins(one.pins().iter().chain(other.pins()).copied())
        .related_pins(deciding.keys().copied())
        .message(format!(
            "{}: before firmware runs, {}, {} it closed: {} and {} work against each other",
            b.part(part).designator,
            ports_text(cx, &deciding),
            leaves(&deciding),
            one.text(cx),
            other.text(cx),
        ))
        .fix("a pull that holds the switch open while nothing drives its enable");
    Some(with_states(cx, f, &deciding).build())
}
