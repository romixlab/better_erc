//! `RAIL` - power rails: what feeds them and what they feed, on the rails of [`erc_analysis::power`] and the
//! sources and links of [`erc_analysis::feed`]

pub(crate) mod enable_net;
mod fed;
mod rail_1;
mod rail_10;
mod rail_11;
mod rail_12;
mod rail_13;
mod rail_14;
pub(crate) mod rail_15;
mod rail_16;
mod rail_17;
mod rail_18;
mod rail_19;
pub(crate) mod rail_2;
mod rail_20;
mod rail_21;
pub(crate) mod rail_22;
mod rail_23;
mod rail_24;
mod rail_25;
mod rail_26;
mod rail_27;
mod rail_3;
mod rail_4;
mod rail_5;
pub(crate) mod rail_6;
mod rail_7;
mod rail_8;
mod rail_9;
mod rail_input;
pub(crate) mod rail_switching;

use crate::Ctx;
use crate::meta::{CheckMeta, Param};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::power::{NameRole, is_bootstrap_pin, read_name};
use erc_model::{NetId, PartId, PinId};

pub(crate) use fed::{bridges, fed, fed_from_outside};

pub(crate) use crate::text::{designators, pin_list};

/// The threshold of what a rail check accepts as a feed
pub(crate) const MAX_FEED: Param = Param {
    name: "max_feed",
    default: MAX_FEED_OHMS,
    unit: "Ω",
    doc: "the largest series resistor that still feeds a rail (an RC filter, a shunt)",
    choices: &[],
};

/// Whether a link carries power for the rail checks: anything but a resistor above `max_feed` (or of unknown
/// value)
pub(crate) fn feeds_power(cx: &Ctx, meta: &CheckMeta) -> impl Fn(&Link) -> bool {
    let max = cx.param(meta, MAX_FEED.name);
    move |l: &Link| l.kind != LinkKind::Resistor || l.ohms.is_some_and(|r| r <= max)
}

/// Whether a pin is named like a ground (`GND`, `VSS`, `AGND`)
pub(crate) fn ground_named(cx: &Ctx, pin: PinId) -> bool {
    matches!(
        read_name(&cx.board().pin(pin).name, false).role,
        NameRole::Ground(_)
    )
}

/// Whether a pin is a regulator's bootstrap pin (`BST`, `CBOOT`): some libraries type it a power input, yet its net
/// is no rail
pub(crate) fn bootstrap(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    cx.classes().get(p.part).is_regulator() && is_bootstrap_pin(&p.name)
}

/// Whether all component pins on a net belong to one part (a pin alone, or a part's pins joined to nothing else)
pub(crate) fn one_part(cx: &Ctx, net: NetId) -> Option<PartId> {
    let b = cx.board();
    let mut parts = erc_analysis::graph::net_pins(b, net).map(|p| b.pin(p).part);
    let first = parts.next()?;
    parts.all(|p| p == first).then_some(first)
}
