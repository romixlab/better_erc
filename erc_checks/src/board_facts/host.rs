//! The connectors to the host board, for `host_board = true`. The project file does not name them, so every connector
//! counts that nothing says is for something else.

use crate::bat::lithium::packs;
use crate::bkf::bkf_9::debug_connectors;
use crate::conn::conn_1::external;
use crate::conn::contacts;
use crate::ctx::Ctx;
use crate::io::outside_pins;
use crate::link::name_of;
use crate::pin::{Way, ports};
use crate::project_file::nets::NetUse;
use crate::project_file::stated_facts::PowerSource;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId};
use std::collections::BTreeSet;

/// The most signals on a connector that is there for a debug port: JTAG has nine lines. One with more carries the
/// port among the lines to the host.
const DEBUG_SIGNALS_MAX: usize = 9;

/// The most signals on the connector of a battery: a thermistor and the two lines of a gauge. One with more carries the
/// battery of the host among the lines to it.
const BATTERY_SIGNALS_MAX: usize = 3;

/// The connectors of the board that lead to its host. Left out:
/// - one that a linked board is on: the parts on both sides are judged
/// - one that a cable or plug from outside goes into, by its kind or the project file, and an antenna's
/// - one for a battery, and one for a debug probe
/// - one that the project file says carries a passive part (`own_supply = false`), such as a sensor element
/// - one that brings no power in, where another does: a sensor, or a board below this one
pub(crate) fn host_connectors(cx: &Ctx) -> BTreeSet<PartId> {
    let config = cx.config();
    if config.intent.host_board != Some(true) {
        return BTreeSet::new();
    }
    let b = cx.board();
    let linked = linked_connectors(cx);
    let plugs: BTreeSet<PartId> = packs(cx).into_iter().flat_map(|p| p.plugs).collect();
    let debug = debug_connectors(cx);
    let is_to_host = |part: PartId| {
        let designator = &b.part(part).designator;
        let nets: BTreeSet<NetId> = contacts(cx, part).into_iter().map(|(_, n)| n).collect();
        let signals = nets
            .iter()
            .filter(|n| !cx.power().is_power_net(**n))
            .count();
        let is_antenna = cx.classes().get(part)
            == PartClass::Connector {
                kind: Some(ConnectorKind::Coax),
            };
        let is_passive = config
            .connectors
            .get(designator)
            .is_some_and(|c| c.own_supply == Some(false));
        !linked.contains(designator)
            && !is_passive
            && super::linked_intent(&config.linked_intents, designator).is_none()
            && !is_antenna
            && !external(cx, part)
            && !plugs.contains(&part)
            && !(signals <= BATTERY_SIGNALS_MAX && nets.iter().any(|n| is_battery(cx, *n)))
            && !(signals <= DEBUG_SIGNALS_MAX && debug.contains(&part))
    };
    let found: BTreeSet<PartId> = cx
        .view()
        .fitted_components()
        .filter(|p| cx.classes().get(*p).is_connector() && is_to_host(*p))
        .collect();
    let ports = ports(cx).into_iter();
    let inputs: BTreeSet<PartId> = ports
        .filter(|(port, way)| *way == Way::In && found.contains(&port.part))
        .map(|(port, _)| port.part)
        .collect();
    match inputs.is_empty() {
        true => found,
        false => inputs,
    }
}

/// Whether connectors carry a signal between the board and its host: one leads there, and the others are only there for
/// a debug probe
pub(crate) fn are_to_host(cx: &Ctx, connectors: impl IntoIterator<Item = PartId>) -> bool {
    let host = cx.host_connectors();
    if host.is_empty() {
        return false;
    }
    let (to_host, others): (BTreeSet<PartId>, BTreeSet<PartId>) =
        connectors.into_iter().partition(|p| host.contains(p));
    !to_host.is_empty() && (others.is_empty() || others.is_subset(&debug_connectors(cx)))
}

/// Whether the connectors that a net gets to, directly or through one series part, are those to the host
pub(crate) fn leads_to_host(cx: &Ctx, net: NetId) -> bool {
    if cx.host_connectors().is_empty() {
        return false;
    }
    let parts = outside_pins(cx, net)
        .into_iter()
        .map(|p| cx.board().pin(p).part);
    are_to_host(cx, parts.filter(|p| cx.classes().get(*p).is_connector()))
}

/// The connectors that linked boards are on, by their names on the joined boards. A board that is detached in the state
/// looked at still stands for the host.
fn linked_connectors(cx: &Ctx) -> BTreeSet<String> {
    let design = cx.linked().design;
    let ends = design.links.iter().flat_map(|link| [link.a, link.b]);
    ends.map(|end| name_of(design, end)).collect()
}

/// Whether the project calls a net a battery, and does not say that the board has none
fn is_battery(cx: &Ctx, net: NetId) -> bool {
    let is_stated = cx.project_net(net).and_then(|n| n.kind) == Some(NetUse::Battery);
    let power = cx.config().intent.power.as_ref();
    is_stated && power.is_none_or(|p| p.contains(&PowerSource::Battery))
}
