//! Parts that the board holds off or in reset for good, for the candidates of `IO-3`

use super::io_3::turned_on;
use super::io_levels::{level_name, on_fact, on_level};
use super::pulled_inside;
use crate::boot::boot_pins::{Level, Tie, level};
use crate::clk::active_low_reset_nets;
use crate::mem::card_parts;
use crate::meta::{CheckMeta, Severity};
use crate::rail::enable_net::OwnGround;
use crate::rail::rail_15;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

/// A control pin that stands at the off level for good
struct Held {
    pin: PinId,
    high: bool,
    /// The resistors that hold it; empty for a pin on the rail or ground itself
    parts: Vec<PartId>,
}

/// One candidate for each part whose enables are all held off, or with a reset that is held, and that nothing on the
/// board can release
pub(super) fn held_off(cx: &Ctx, meta: &'static CheckMeta) -> Vec<Finding> {
    cx.view()
        .fitted_components()
        .filter(|part| cx.classes().get(*part).is_ic() && !is_spare(cx, *part))
        .filter_map(|part| {
            let held = held_pins(cx, part);
            (!held.is_empty()).then(|| finding(cx, meta, part, &held))
        })
        .collect()
}

/// The held enables of a part when all of them are, with its held resets. Without those that another check reports: an
/// enable of `RAIL-15`, a reset of `CLK-5`, the reset of an eMMC, which does nothing until the host turns it on
/// (`MEM-6`).
fn held_pins(cx: &Ctx, part: PartId) -> Vec<Held> {
    let of = |wanted: fn(PinUse) -> bool| -> Vec<Option<Held>> {
        cx.pins()
            .of_part(cx.view(), part, wanted)
            .filter(|pin| !is_debug_reset(cx, *pin) && !names_no_polarity(cx, *pin))
            .map(|pin| held(cx, pin))
            .collect()
    };
    let enables = of(PinUse::is_enable)
        .into_iter()
        .collect::<Option<Vec<Held>>>()
        .filter(|held| !held.iter().any(|h| rail_15::reports(cx, h.pin)))
        .unwrap_or_default();
    let resets = if card_parts(cx).contains(&part) {
        Vec::new()
    } else {
        of(|what| matches!(what, PinUse::Reset { .. }))
    };
    enables
        .into_iter()
        .chain(
            resets
                .into_iter()
                .flatten()
                .filter(|h| !lacks_pull_up(cx, h)),
        )
        .collect()
}

/// Whether the name alone tells the level of a shutdown or standby pin, and has no active-low mark: many symbols leave
/// it out (`SHDN` of a part that runs with the pin high)
fn names_no_polarity(cx: &Ctx, pin: PinId) -> bool {
    cx.pins()
        .get(pin)
        .and_then(|p| p.what.as_ref())
        .is_some_and(|what| {
            what.value == PinUse::Standby { active_low: false }
                && !matches!(what.source, Provenance::PartDb { .. })
        })
}

/// Whether the pin is an active-low reset on a signal net that nothing pulls up, which `CLK-5` reports. It leaves out a
/// net with a pin of a controller, since a pull-down there may be meant.
fn lacks_pull_up(cx: &Ctx, held: &Held) -> bool {
    !held.high
        && !held.parts.is_empty()
        && cx.board().pin(held.pin).net.is_some_and(|net| {
            let b = cx.board();
            active_low_reset_nets(cx).contains_key(&net)
                && !pulled_inside(cx, net, PullSide::Up)
                && !net_pins(b, net).any(|p| cx.classes().get(b.pin(p).part).is_programmable())
        })
}

/// The reset of a JTAG port may stay low for good
fn is_debug_reset(cx: &Ctx, pin: PinId) -> bool {
    cx.board()
        .pin(pin)
        .function_text()
        .to_uppercase()
        .contains("TRST")
}

fn held(cx: &Ctx, pin: PinId) -> Option<Held> {
    let net = cx.board().pin(pin).net?;
    let on = on_level(cx, pin)?;
    // The level counts from the part's own ground: an inverting converter has that on its negative rail
    let part = cx.board().pin(pin).part;
    let ground = OwnGround::of(cx, part);
    if ground.rail.is_none() && !stands_on_ground(cx, part) {
        return None;
    }
    let level = level(cx, net);
    if !level.nets.iter().all(|net| nothing_else(cx, *net, pin)) {
        return None;
    }
    let is_off = |tie: &Tie| {
        if on {
            ground.is_low(cx, tie.to)
        } else {
            ground.is_high(cx, tie.to)
        }
    };
    if !level.up.iter().chain(&level.down).all(is_off) {
        return None;
    }
    let tie = Level::strongest(&level.up)
        .into_iter()
        .chain(Level::strongest(&level.down))
        .min_by_key(|tie| tie.parts.len())?;
    Some(Held {
        pin,
        high: !on,
        parts: tie.parts.clone(),
    })
}

/// Whether the ground pins of a part are all on a ground. Of one on a net that is no supply, or of pins on several
/// nets, it is not known what the levels count from.
fn stands_on_ground(cx: &Ctx, part: PartId) -> bool {
    cx.pins()
        .of_part(cx.view(), part, |what| what == PinUse::Ground)
        .filter_map(|pin| cx.board().pin(pin).net)
        .all(|net| cx.power().is_ground(net))
}

/// Whether a net has only resistors, capacitors and inputs of parts on it besides `own`. Anything else, a resistor that
/// is not fitted included, could change the level or shows that somebody means to
fn nothing_else(cx: &Ctx, net: NetId, own: PinId) -> bool {
    let b = cx.board();
    net_pins(b, net).filter(|pin| *pin != own).all(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        class.is_capacitor()
            || (cx.fitted(part)
                && (class.is_resistor()
                    || (class.is_ic() && cx.pins().drive(pin) == Some(Drive::Input))))
    })
}

/// Whether every output of the part is open or has only capacitors and test points: a spare one, which is right to be
/// off
fn is_spare(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let mut outputs = b
        .part(part)
        .pins
        .iter()
        .filter(|pin| {
            cx.pins().what(**pin) == Some(PinUse::PowerOutput)
                || matches!(
                    cx.pins().drive(**pin),
                    Some(Drive::PushPull | Drive::OpenDrain | Drive::OpenSource | Drive::Tristate)
                )
        })
        .peekable();
    outputs.peek().is_some()
        && outputs.all(|pin| {
            b.pin(*pin).net.is_none_or(|net| {
                net_pins(b, net).all(|other| {
                    let part_there = b.pin(other).part;
                    let class = cx.classes().get(part_there);
                    part_there == part || class.is_capacitor() || class == PartClass::TestPoint
                })
            })
        })
}

fn finding(cx: &Ctx, meta: &'static CheckMeta, part: PartId, held: &[Held]) -> Finding {
    let b = cx.board();
    let (on, rails) = turned_on(cx, &BTreeSet::from([part]));
    let pins: Vec<String> = held
        .iter()
        .map(|h| {
            let pin = pin_list(cx, &[h.pin]);
            let level = level_name(h.high);
            if h.parts.is_empty() {
                let net = b.pin(h.pin).net.map_or("", |net| b.net(net).name.as_str());
                format!("{pin} is {level} on {net}")
            } else {
                let by = designators(cx, h.parts.iter().copied());
                format!("{by} holds {pin} {level}")
            }
        })
        .collect();
    let mut f = cx
        .finding(meta)
        .candidate()
        .severity(Severity::Suggestion)
        .part(part)
        .related_pins(held.iter().map(|h| h.pin))
        .related_parts(held.iter().flat_map(|h| h.parts.iter().copied()))
        .related_nets(rails)
        .related_nets(held.iter().filter_map(|h| b.pin(h.pin).net))
        .message(format!(
            "{} and nothing on the board can change that, so {on} stays off for good",
            pins.join(", ")
        ))
        .fix("tie the pin to its on level or to what switches the part; if it is off on purpose, say so in a waiver");
    for h in held {
        if let Some(on) = on_fact(cx, h.pin) {
            let text = format!("works when {}", level_name(on.value));
            f = f.fact(b.pin_name(h.pin), text, on.source);
        }
    }
    f.build()
}
