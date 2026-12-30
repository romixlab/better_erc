//! The overload current of a shunt for `RATE-3`: what the fuse in front of it carries without opening, unless a
//! controller at the shunt limits the current.

use crate::Ctx;
use crate::component::candidates;
use crate::losses::{SeriesCurrent, datasheet, rail_of, series_current};
use erc_analysis::access::series_neighbours;
use erc_analysis::feed::{LinkKind, SourceKind};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::PinUse;
use erc_model::class::FuseKind;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

/// The parts snapshot's key of a one-time fuse's rated current
const RATED_CURRENT: &str = "rated_current";

/// A fuse with the current it carries for good
pub(super) struct Fuse {
    pub part: PartId,
    pub amperes: f64,
    pub source: Provenance,
}

/// The fuse in front of `net` that opens first. Only fuses count that a connector or a battery feeds: a supply made on
/// the board may limit its current before a fuse opens.
pub(super) fn fuse_before(cx: &Ctx, net: NetId) -> Option<Fuse> {
    cx.feeds()
        .links
        .iter()
        .filter(|l| l.kind == LinkKind::Fuse)
        .filter(|l| is_before(cx, l.part, net))
        .filter_map(|l| carries(cx, l.part))
        .min_by(|a, b| a.amperes.total_cmp(&b.amperes))
}

/// Whether a part that measures the current at a shunt also drives the gate of a MOSFET, on its net or behind one series
/// part: a hot-swap or eFuse controller, which may limit the current before a fuse opens
pub(super) fn is_limited(cx: &Ctx, one: NetId, other: NetId) -> bool {
    let b = cx.board();
    let parts_on = |net: NetId| -> BTreeSet<PartId> {
        net_pins(b, net)
            .map(|pin| b.pin(pin).part)
            .filter(|part| {
                let class = cx.classes().get(*part);
                cx.fitted(*part) && (class.is_ic() || class == PartClass::Unknown)
            })
            .collect()
    };
    let is_gate = |pin: PinId| {
        let part = b.pin(pin).part;
        cx.fitted(part)
            && cx.classes().get(part).is_mosfet()
            && cx.pins().what(pin) == Some(PinUse::Gate)
    };
    let drives_gate = |part: PartId| {
        let own = part_nets(b, part).into_iter();
        own.filter(|net| ![one, other].contains(net) && !cx.power().is_power_net(*net))
            .any(|net| {
                let far = series_neighbours(cx.view(), cx.classes(), cx.power(), net);
                far.into_iter()
                    .map(|(_, far)| far)
                    .chain([net])
                    .any(|net| net_pins(b, net).any(is_gate))
            })
    };
    parts_on(one)
        .intersection(&parts_on(other))
        .any(|part| drives_gate(*part))
}

fn is_before(cx: &Ctx, fuse: PartId, net: NetId) -> bool {
    let Some(SeriesCurrent { from, to, .. }) = series_current(cx, fuse) else {
        return false;
    };
    let from_outside = |supply: &NetId| {
        cx.power_tree().made_by(*supply).is_none()
            && cx
                .feeds()
                .sources_on(*supply)
                .iter()
                .all(|s| matches!(s.kind, SourceKind::Connector | SourceKind::Battery))
    };
    rail_of(cx, to, Some(fuse)).contains(&net)
        && rail_of(cx, from, Some(fuse)).iter().all(from_outside)
}

/// The hold current of a resettable fuse; the lowest rated current of another's MPNs, else the one its value states
fn carries(cx: &Ctx, part: PartId) -> Option<Fuse> {
    let resettable = PartClass::Fuse {
        kind: Some(FuseKind::Resettable),
    };
    let (amperes, source) = if cx.classes().get(part) == resettable {
        let figure = cx.part_data().get(part)?.data.figures.get("hold_current")?;
        (figure.max?, datasheet(figure))
    } else {
        let mpns = candidates(cx, part);
        let lowest = mpns
            .iter()
            .filter_map(|mpn| Some((mpn.number(RATED_CURRENT)?, mpn.source(RATED_CURRENT))))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let value = cx.values().get(part);
        let stated = || {
            let amperes = value.value.filter(|_| value.unit == Some(Unit::Ampere))?;
            Some((amperes, value.source.clone()?))
        };
        lowest.or_else(stated)?
    };
    Some(Fuse {
        part,
        amperes,
        source,
    })
}
