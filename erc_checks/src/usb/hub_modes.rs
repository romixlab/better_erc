//! What the straps of a USB hub say of its supply and its ports, against the board: for `USB-14`

use super::usb_14::{Hub, vbus_contacts};
use super::usb_vbus::joined;
use crate::boot::boot_pins::{Level, level};
use crate::meta::Severity;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::feed::{Link, LinkKind};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::class::ConnectorKind;
use erc_model::part_data::PartEntry;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

/// Most converters followed from a supply back to its source
const CONVERTERS_MAX: usize = 4;

/// The lowest pull-up taken for one that turns a port off. A device's own pull-up on D+ is 1.5 kΩ.
const DISABLE_OHMS_MIN: f64 = 2e3;

/// The power that a hub reports to the host against where its supply comes from
pub(super) fn power_mode(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    if !hub.reads_straps(cx) {
        return None;
    }
    let strap = hub.data.bus_powered_when_high.as_ref()?;
    let bus_powered = hub.reads(cx, strap)?;
    let host = hub.reached(cx, &hub.data.upstream);
    // A host on the same board gives no VBUS
    if host.connectors.len() != 1 || !host.devices.is_empty() {
        return None;
    }
    let upstream = *host.connectors.first()?;
    let pin = hub.pin(cx, strap)?;
    if bus_powered {
        bus_powered_on_own_supply(cx, hub, upstream, pin)
    } else {
        self_powered_from_vbus(cx, hub, upstream, pin)
    }
}

/// A hub that calls itself bus-powered, with a battery or a supply jack as its only source
fn bus_powered_on_own_supply(cx: &Ctx, hub: &Hub, upstream: PartId, pin: PinId) -> Option<Finding> {
    let b = cx.board();
    let name = &b.part(hub.part).designator;
    let contacts = vbus_contacts(cx, upstream);
    if contacts.is_empty() {
        return None;
    }
    let rail = hub.supply(cx)?;
    let root = Chain::of(cx, rail)?.root;
    // Whatever joins the two, a diode or a switch included, may feed the hub from VBUS
    let near = cx.feeds().region([root], &|_: &Link| true);
    if contacts.iter().any(|n| near.contains_key(n)) {
        return None;
    }
    let source = joined(cx, [root], true)
        .into_iter()
        .flat_map(|n| net_pins(b, n))
        .map(|p| b.pin(p).part)
        .find(|part| cx.fitted(*part) && is_source(cx, *part))?;
    Some(
        hub.finding(cx, "bus powered")
            .severity(Severity::Warning)
            .related_pins([pin])
            .related_parts([source])
            .related_nets([rail])
            .message(format!(
                "{} makes {name} report itself as bus-powered, but its supply {} comes from {}: the host gives each \
                 port 100 mA only and refuses devices that ask for more",
                pin_list(cx, &[pin]),
                b.net(rail).name,
                b.part(source).designator
            ))
            .fix("the level at this pin that selects self-powered operation")
            .build(),
    )
}

/// A hub that calls itself self-powered, with its supply and the VBUS of every port from the host's VBUS alone
fn self_powered_from_vbus(cx: &Ctx, hub: &Hub, upstream: PartId, pin: PinId) -> Option<Finding> {
    let b = cx.board();
    let name = &b.part(hub.part).designator;
    let rail = hub.supply(cx)?;
    let ports: BTreeSet<PartId> = hub
        .data
        .ports
        .iter()
        .flat_map(|lines| hub.reached(cx, lines).connectors)
        .collect();
    if ports.is_empty() || ports.contains(&upstream) {
        return None;
    }
    let mut own = ports.clone();
    own.insert(upstream);
    let host = joined(cx, vbus_contacts(cx, upstream), true);
    let from_host = |net: NetId| {
        Chain::of(cx, net).is_some_and(|chain| {
            host.contains(&chain.root) && !chain.inputs.iter().any(|n| fed_elsewhere(cx, *n, &own))
        })
    };
    let port_supplies: Vec<NetId> = ports.iter().flat_map(|c| vbus_contacts(cx, *c)).collect();
    if port_supplies.is_empty() || !from_host(rail) || !port_supplies.into_iter().all(from_host) {
        return None;
    }
    Some(
        hub.finding(cx, "self powered")
            .severity(Severity::Warning)
            .related_pins([pin])
            .related_parts(own.iter().copied())
            .related_nets([rail])
            .message(format!(
                "{} makes {name} report itself as self-powered, but the hub and the VBUS of {} have no supply other \
                 than the host's VBUS at {}: the host allows 500 mA at each port, more than it gives to the hub",
                pin_list(cx, &[pin]),
                designators(cx, ports.iter().copied()),
                b.part(upstream).designator
            ))
            .fix("the level at this pin that selects bus-powered operation, or a supply of the board's own")
            .build(),
    )
}

/// The way of a supply back to its source, through converters with one power input each
struct Chain {
    /// The net that no converter makes
    root: NetId,
    /// The nets that feed the converters, the root included
    inputs: BTreeSet<NetId>,
}

impl Chain {
    /// `None` when a converter on the way has several inputs, or the way is too long
    fn of(cx: &Ctx, rail: NetId) -> Option<Chain> {
        let mut net = rail;
        let mut inputs = BTreeSet::new();
        for _ in 0..=CONVERTERS_MAX {
            let near = joined(cx, [net], true);
            let Some(converter) = near.iter().find_map(|n| cx.power_tree().made_by(*n)) else {
                inputs.insert(net);
                return Some(Chain { root: net, inputs });
            };
            net = converter.power_input?;
            inputs.insert(net);
        }
        None
    }
}

/// Whether anything but the `own` connectors may feed a net: another connector, a battery, or a rail behind a diode, a
/// transistor or a switch
fn fed_elsewhere(cx: &Ctx, net: NetId, own: &BTreeSet<PartId>) -> bool {
    let b = cx.board();
    let near = joined(cx, [net], true);
    let other_part = near.iter().flat_map(|n| net_pins(b, *n)).any(|p| {
        let part = b.pin(p).part;
        let class = cx.classes().get(part);
        !own.contains(&part)
            && cx.fitted(part)
            && (class.is_connector() || matches!(class, PartClass::Battery | PartClass::Unknown))
    });
    let blocks = |l: &Link| {
        matches!(
            l.kind,
            LinkKind::Diode | LinkKind::Switch | LinkKind::Transistor
        )
    };
    other_part
        || cx.feeds().links.iter().filter(|l| blocks(l)).any(|l| {
            let far = match (near.contains(&l.a), near.contains(&l.b)) {
                (true, false) => l.b,
                (false, true) => l.a,
                _ => return false,
            };
            // A diode feeds the net it points at
            let feeds = l.kind != LinkKind::Diode || l.forward != Some(far);
            feeds && !cx.power().is_ground(far)
        })
}

/// A part that can only be a source of power: a battery or a supply jack
fn is_source(cx: &Ctx, part: PartId) -> bool {
    matches!(
        cx.classes().get(part),
        PartClass::Battery
            | PartClass::Connector {
                kind: Some(ConnectorKind::Barrel)
            }
    )
}

/// A port that its straps turn off, although a connector or a device is on it
pub(super) fn disabled_ports(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    if !hub.data.lines_high_disable || !hub.reads_straps(cx) {
        return None;
    }
    let b = cx.board();
    let mut pins: Vec<PinId> = Vec::new();
    let mut numbers: Vec<String> = Vec::new();
    let mut users: BTreeSet<PartId> = BTreeSet::new();
    for (i, names) in hub.data.ports.iter().enumerate() {
        let lines = named_pins(cx.view(), hub.part, names);
        let pulled = |pin: &PinId| {
            let Some(net) = b.pin(*pin).net else {
                return false;
            };
            let held = level(cx, net);
            held.down.is_empty()
                && Level::strongest(&held.up)
                    .and_then(|tie| tie.ohms)
                    .is_some_and(|ohms| ohms >= DISABLE_OHMS_MIN)
        };
        if lines.len() != 2 || !lines.iter().all(pulled) {
            continue;
        }
        let reached = hub.reached(cx, names);
        if reached.connectors.is_empty() && reached.devices.is_empty() {
            continue;
        }
        pins.extend(lines);
        numbers.push((i + 1).to_string());
        users.extend(reached.connectors);
        users.extend(reached.devices);
    }
    if pins.is_empty() {
        return None;
    }
    let name = &b.part(hub.part).designator;
    let (ports, them) = match &numbers[..] {
        [one] => (format!("port {one}"), "it goes"),
        _ => (format!("ports {}", numbers.join(", ")), "they go"),
    };
    Some(
        hub.finding(cx, "disabled")
            .related_pins(pins.iter().copied())
            .related_parts(users.iter().copied())
            .message(format!(
                "pull-ups on both data lines turn {ports} of {name} off at reset ({}), but {them} to {}: nothing \
                 connects there",
                pin_list(cx, &pins),
                designators(cx, users)
            ))
            .fix("no pull-ups at the data lines of a port in use")
            .build(),
    )
}

/// The ports that their straps let charge a device, each behind a power switch that gives less than the hub asks for
pub(super) fn charging_ports(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    let charging = hub.data.charging.as_ref()?;
    if !hub.reads_straps(cx) {
        return None;
    }
    let b = cx.board();
    let name = &b.part(hub.part).designator;
    let mut said = Vec::new();
    let mut found = hub.finding(cx, "charging").severity(Severity::Warning);
    let mut switches = BTreeSet::new();
    let ports = charging.pins.iter().zip(&hub.data.ports);
    for (strap, lines) in ports.filter(|(strap, _)| hub.reads(cx, strap) == Some(true)) {
        let Some(weak) = weak_switch(cx, hub, strap, lines, charging.amps) else {
            continue;
        };
        let who = &b.part(weak.switch).designator;
        let amps = weak.amps;
        said.push(format!(
            "{} lets {name} offer charging at {}, where a device may take {} A, but {who} gives {amps:.2} A at most",
            pin_list(cx, &[weak.strap]),
            b.part(weak.connector).designator,
            charging.amps
        ));
        found = found
            .related_pins([weak.strap])
            .related_parts([weak.connector, weak.switch]);
        // One switch can feed several ports
        if switches.insert(weak.switch) {
            found = found.fact(
                format!("{who} highest current"),
                format!("{amps:.2} A"),
                Provenance::PartDb {
                    file: weak.entry.file.clone(),
                    entry: weak.entry.entry.clone(),
                },
            );
        }
    }
    if said.is_empty() {
        return None;
    }
    Some(
        found
            .input("charging current", charging.amps)
            .message(format!(
                "{}: the port turns off when a phone starts to charge",
                said.join("; ")
            ))
            .fix("a power switch and a limit for the charging current, or the strap left low")
            .build(),
    )
}

/// The power switch of a port that gives less than charging takes
struct WeakSwitch<'a> {
    strap: PinId,
    connector: PartId,
    switch: PartId,
    amps: f64,
    entry: &'a PartEntry,
}

/// The switch that feeds the port on `lines`, when it gives less than `needed` amperes
fn weak_switch<'a>(
    cx: &'a Ctx,
    hub: &Hub,
    strap: &str,
    lines: &[String],
    needed: f64,
) -> Option<WeakSwitch<'a>> {
    let connector = hub.reached(cx, lines).connectors.into_iter().next()?;
    let near = joined(cx, vbus_contacts(cx, connector), false);
    let switch = near.iter().find_map(|n| cx.power_tree().made_by(*n))?.part;
    let entry = cx.part_data().get(switch)?;
    let amps = most_amps(cx, switch, entry)?;
    (amps < needed).then_some(WeakSwitch {
        strap: hub.pin(cx, strap)?,
        connector,
        switch,
        amps,
        entry,
    })
}

/// The highest current a power switch gives: its rating, or the limit that the resistor at its limit pin sets
fn most_amps(cx: &Ctx, part: PartId, entry: &PartEntry) -> Option<f64> {
    let rated = entry.data.figures.get("iout_max").and_then(|f| f.max);
    let set = entry.data.current_limit.as_ref().and_then(|limit| {
        // A sense resistor on the board changes the limit
        if limit.sense.is_some() {
            return None;
        }
        let [pin] = named_pins(cx.view(), part, std::slice::from_ref(&limit.pin))[..] else {
            return None;
        };
        let held = level(cx, cx.board().pin(pin).net?);
        let [tie] = &held.down[..] else {
            return None;
        };
        let ohms = tie.ohms.filter(|ohms| *ohms > 0.0 && held.up.is_empty())?;
        Some(limit.max.as_ref().unwrap_or(&limit.typ).amps(ohms))
    });
    match (rated, set) {
        (Some(rated), Some(set)) => Some(rated.min(set)),
        (rated, set) => rated.or(set),
    }
}
