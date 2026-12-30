//! The circuits of `ERR-1` that a microcontroller's debug port, reference buffer, backup domain and Ethernet pins show

use super::err_1::{Circuit, crystals_at, on_line, signal_pins};
use crate::Ctx;
use crate::dbg::debug_pins::{DebugLine, DebugPort};
use crate::dbg::pin_reach;
use crate::dbg::power_paths::supply as same_supply;
use crate::text::{designators, pin_list};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::class::TransceiverKind;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The test reset pin in another use, when one connector carries the four other lines of the JTAG port
pub(super) fn jtag_without_reset(cx: &Ctx, part: PartId, reset: &str) -> Option<Circuit> {
    let port = DebugPort::of(cx, part)?;
    let connectors = port.jtag_connectors(cx);
    if connectors.is_empty() {
        return None;
    }
    let pins: Vec<PinId> = signal_pins(cx, part, &[reset.to_owned()])
        .into_iter()
        .filter(|pin| {
            let reached = pin_reach(cx, *pin);
            !reached
                .iter()
                .any(|reach| connectors.contains(&cx.board().pin(reach.pin).part))
        })
        .collect();
    if pins.is_empty() {
        return None;
    }
    let lines: Vec<PinId> = [
        DebugLine::Data,
        DebugLine::Clock,
        DebugLine::Tdi,
        DebugLine::Tdo,
    ]
    .into_iter()
    .flat_map(|line| port.of_line(line))
    .collect();
    let text = format!(
        "used for something other than NJTRST, while {} brings out the four-wire JTAG port ({})",
        designators(cx, connectors.iter().copied()),
        pin_list(cx, &lines)
    );
    Some(Circuit {
        pins,
        named: lines,
        parts: connectors,
        text,
    })
}

/// The signal pins in use, when the reference pin has capacitors and nothing else, so that only the buffer inside the
/// part can drive it
pub(super) fn own_reference_beside_signal(
    cx: &Ctx,
    part: PartId,
    reference: &str,
    signal: &[String],
) -> Option<Circuit> {
    let b = cx.board();
    let [pin] = named_pins(cx.view(), part, &[reference.to_owned()])[..] else {
        return None;
    };
    let net = b.pin(pin).net?;
    let others: BTreeSet<PartId> = net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|p| *p != part && cx.fitted(*p) && cx.classes().get(*p) != PartClass::TestPoint)
        .collect();
    let own = |p: &PinId| b.pin(*p).part == part && *p != pin;
    // A supply pin of the part on the net feeds it, and so does whatever is no capacitor
    let fed = net_pins(b, net).any(|p| own(&p))
        || others.iter().any(|p| !cx.classes().get(*p).is_capacitor())
        || cx.power().is_ground(net);
    if fed || !has_capacitor_to_ground(cx, net) {
        return None;
    }
    let pins = signal_pins(cx, part, signal);
    if pins.is_empty() {
        return None;
    }
    let text = format!(
        "in use while {} has only {} on it, so that the reference buffer inside the part drives it",
        pin_list(cx, &[pin]),
        designators(cx, others.iter().copied())
    );
    Some(Circuit {
        pins,
        named: vec![pin],
        parts: others,
        text,
    })
}

fn has_capacitor_to_ground(cx: &Ctx, net: NetId) -> bool {
    cx.conduction().edges_at(net).any(|edge| {
        matches!(edge.element, Element::Capacitor(_)) && cx.power().is_ground(edge.far(net))
    })
}

/// The backup supply pin of a part that runs a low-speed crystal, when it has the part's own supply (`shared`) or
/// another one
pub(super) fn backup_supply(
    cx: &Ctx,
    part: PartId,
    backup: &str,
    supply: &[String],
    crystal: &[String],
    shared: bool,
) -> Option<Circuit> {
    let b = cx.board();
    let nets = |names: &[String]| -> BTreeSet<NetId> {
        named_pins(cx.view(), part, names)
            .into_iter()
            .filter_map(|pin| b.pin(pin).net)
            .filter(|net| b.net(*net).kind != NetKind::Unconnected)
            .collect()
    };
    let backup_name = [backup.to_owned()];
    let backup_nets = nets(&backup_name);
    let main = nets(supply);
    if backup_nets.is_empty() || main.is_empty() {
        return None;
    }
    let joined = !same_supply(cx, backup_nets).is_disjoint(&main);
    let (_, crystals) = crystals_at(cx, part, crystal);
    if crystals.is_empty() || joined != shared {
        return None;
    }
    let how = if shared {
        "on the supply of the part itself"
    } else {
        "on a supply of its own"
    };
    Some(Circuit {
        named: Vec::new(),
        pins: named_pins(cx.view(), part, &backup_name),
        text: format!(
            "{how}, and crystal {} runs the clock of the backup domain",
            designators(cx, crystals.iter().copied())
        ),
        parts: crystals,
    })
}

/// The pins that an Ethernet PHY is on, straight or behind a series resistor
pub(super) fn phy_on(cx: &Ctx, part: PartId, names: &[String]) -> Option<Circuit> {
    let b = cx.board();
    let is_phy = |other: PartId| {
        let stated = PartClass::Transceiver {
            kind: Some(TransceiverKind::EthPhy),
        };
        cx.classes().get(other) == stated
            || cx
                .part_data()
                .get(other)
                .is_some_and(|entry| entry.data.ethernet_phy.is_some())
    };
    let mut phys = BTreeSet::new();
    let pins: Vec<PinId> = signal_pins(cx, part, names)
        .into_iter()
        .filter(|pin| {
            let Some(net) = b.pin(*pin).net else {
                return false;
            };
            let there: Vec<PartId> = on_line(cx, part, net)
                .into_iter()
                .filter(|other| is_phy(*other))
                .collect();
            phys.extend(there.iter().copied());
            !there.is_empty()
        })
        .collect();
    (!pins.is_empty()).then(|| Circuit {
        named: Vec::new(),
        text: format!("wired to the PHY {}", designators(cx, phys.iter().copied())),
        pins,
        parts: phys,
    })
}
