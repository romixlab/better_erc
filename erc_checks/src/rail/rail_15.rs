//! `RAIL-15` Enable pin above its maximum or below its high threshold

use super::enable_net::{ControlNet, Level, converter_pins, driver_supply};
use super::{designators, pin_list};
use crate::finding::FindingBuilder;
use crate::losses::rail_of;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Pin, PinUse};
use erc_analysis::value::format_si;
use erc_model::part_data::PullSide;
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Rail15;

static META: CheckMeta = CheckMeta {
    id: "RAIL-15",
    category: "RAIL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinThresholds,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// Differences below this share of a limit come from the arithmetic
const ROUNDING: f64 = 1e-6;

/// What is wrong with a level
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wrong {
    AboveMaximum,
    BelowThreshold,
}

impl Check for Rail15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The enable pins of converters and load switches, by the highest voltage that reaches the pin itself: above the
    /// pin's maximum, or above 0 V and still below its high threshold. Then those that the board holds at the level that
    /// turns the part off, while parts hang on its output alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        converter_pins(cx, PinUse::is_enable)
            .into_iter()
            .filter_map(|pin| found_at(cx, pin))
            .collect()
    }
}

fn found_at(cx: &Ctx, pin: PinId) -> Option<Finding> {
    judged(cx, pin).or_else(|| held_off(cx, pin))
}

/// Whether this check has a finding on an enable, so that another check says nothing of the same pin.
pub(crate) fn reports(cx: &Ctx, pin: PinId) -> bool {
    converter_pins(cx, PinUse::is_enable).contains(&pin) && found_at(cx, pin).is_some()
}

fn judged(cx: &Ctx, pin: PinId) -> Option<Finding> {
    let data = cx.pins().get(pin)?;
    let net = ControlNet::of(cx, pin)?;
    let level = net.highest(cx)?;
    let supply = data
        .supply
        .as_ref()
        .and_then(|s| net.ground.above(cx, s.value));
    // The limit and the level both with every rail at its maximum: a pin on its own supply stays within it
    if let Some(limit) = data.abs_max.as_ref().or(data.operating_max.as_ref())
        && let Some(volts) = limit.value.volts(supply.map(|s| s.max))
        && level.volts > volts * (1.0 + ROUNDING)
    {
        let limit = limit.clone().map(|_| volts);
        return Some(finding(cx, pin, &net, level, &limit, Wrong::AboveMaximum));
    }
    let vih = data.vih.as_ref()?;
    let volts = vih.value.volts(supply.map(|s| s.min))?;
    let never_high = level.volts > 0.0 && level.volts < volts * (1.0 - ROUNDING);
    (never_high && on_when_high(data) && !pulled_up_inside(data)).then(|| {
        let limit = vih.clone().map(|_| volts);
        finding(cx, pin, &net, level, &limit, Wrong::BelowThreshold)
    })
}

/// An enable that resistors or a wire hold at the level that turns the part off, while fitted parts take their supply
/// from its output and nothing else brings it. `None` when anything else can set the level: a pin that drives it, a
/// connector, a pull inside the part, or a part on the net that is not fitted, which is an option of the design.
fn held_off(cx: &Ctx, pin: PinId) -> Option<Finding> {
    let data = cx.pins().get(pin)?;
    let on_high = data.what.as_ref()?.value.runs_high()?;
    let net = ControlNet::of(cx, pin)?;
    if !net.drivers.is_empty() || !net.feeds.is_empty() || net.ends.is_empty() {
        return None;
    }
    let level = net.highest(cx)?;
    let all_ground = net.ends.iter().all(|n| net.ground.is_low(cx, *n));
    let is_off = if on_high {
        all_ground && !pulled_up_inside(data)
    } else {
        // Only a level at the part's own supply or above reads high for certain
        let high = data.vih.as_ref()?.value.volts(
            data.supply
                .as_ref()
                .and_then(|s| net.ground.above(cx, s.value))
                .map(|v| v.max),
        )?;
        let no_ground = !net.ends.iter().any(|n| net.ground.is_low(cx, *n));
        no_ground && !net.pulled_low && data.pull.is_none() && level.volts >= high
    };
    if !is_off || has_option(cx, pin) {
        return None;
    }
    let b = cx.board();
    let part = b.pin(pin).part;
    let output = cx
        .power_tree()
        .of_part(part)
        .find(|c| c.enable == Some(pin))?
        .output?;
    let loads = starved(cx, part, output)?;
    let who = format!(
        "{} of {}",
        pin_list(cx, &[pin]),
        cx.view().value_text(part).unwrap_or("a regulator")
    );
    let ends: Vec<&str> = net.ends.iter().map(|n| b.net(*n).name.as_str()).collect();
    let through = if net.parts.is_empty() {
        String::new()
    } else {
        format!(" through {}", designators(cx, net.parts.iter().copied()))
    };
    let level = if on_high { "high" } else { "low" };
    Some(
        cx.finding(&META)
            .severity(Severity::Warning)
            .pin(pin)
            .related_parts(net.parts.iter().copied())
            .related_parts(loads.iter().copied())
            .related_nets(net.ends.iter().copied().chain([output]))
            .message(format!(
                "{who} is held at {}{through} for good and turns the part on only when {level}: {} never comes on, and {} has no other supply",
                and_list(&ends),
                b.net(output).name,
                designators(cx, loads.iter().copied()),
            ))
            .fact(
                format!("{} turns on", b.pin_name(pin)),
                format!("when {level}"),
                data.what.as_ref()?.source.clone(),
            )
            .input("on_when", level)
            .fix("an enable tied or pulled to the level that turns the part on, or a pin that drives it; leave the part unfitted when the supply is not wanted")
            .build(),
    )
}

/// Whether an unfitted part on the enable's own net may set another level in another build
fn has_option(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    b.pin(pin)
        .net
        .filter(|n| !cx.power().is_power_net(*n))
        .is_some_and(|n| net_pins(b, n).any(|p| !cx.fitted(b.pin(p).part)))
}

/// The ICs that take their supply from the output of a part and from nothing else. `None` without one, and when another
/// source may supply the rail: a regulator, a connector, a diode from another rail.
fn starved(cx: &Ctx, part: PartId, output: NetId) -> Option<BTreeSet<PartId>> {
    let b = cx.board();
    let rail = rail_of(cx, output, None);
    let fed_otherwise = rail.iter().any(|net| {
        let feeds = cx.feeds();
        feeds.sources_on(*net).iter().any(|s| s.part != part)
            || cx
                .power_tree()
                .converters
                .iter()
                .any(|c| c.part != part && c.output == Some(*net))
            || feeds
                .links_at(*net)
                .any(|l| l.forward == Some(*net) && !rail.contains(&l.a))
    });
    if fed_otherwise {
        return None;
    }
    let loads: BTreeSet<PartId> = rail
        .iter()
        .filter_map(|net| cx.power_tree().loads.get(net))
        .flatten()
        .map(|pin| b.pin(*pin).part)
        .filter(|p| *p != part && cx.fitted(*p) && cx.classes().get(*p).is_ic())
        .collect();
    (!loads.is_empty()).then_some(loads)
}

fn on_when_high(pin: &Pin) -> bool {
    pin.what.as_ref().and_then(|w| w.value.runs_high()) == Some(true)
}

fn pulled_up_inside(pin: &Pin) -> bool {
    pin.pull
        .as_ref()
        .is_some_and(|p| p.value.side == PullSide::Up)
}

fn finding(
    cx: &Ctx,
    pin: PinId,
    net: &ControlNet,
    level: Level,
    limit: &Fact<f64>,
    wrong: Wrong,
) -> Finding {
    let over = net.ground.rail.map_or_else(String::new, |rail| {
        format!(" above its own ground {}", cx.board().net(rail).name)
    });
    let shown = format!("{}{over}", format_si(level.volts, Unit::Volt));
    let limit_shown = format_si(limit.value, Unit::Volt);
    let part = cx.board().pin(pin).part;
    let who = format!(
        "{} of {}",
        pin_list(cx, &[pin]),
        cx.view().value_text(part).unwrap_or("a regulator")
    );
    let from = origin(cx, net);
    let (message, name, fix) = match wrong {
        Wrong::AboveMaximum => (
            format!("{who} gets {shown} from {from}, above its maximum of {limit_shown}"),
            "maximum",
            "a divider that keeps the pin within its maximum, or an enable from logic of the right level",
        ),
        Wrong::BelowThreshold => (
            format!(
                "{who} gets at most {shown} from {from}, below its high threshold of {limit_shown}: the part may never start"
            ),
            "high threshold",
            "an enable from a higher rail, or a divider that gives more than the threshold",
        ),
    };
    let limit_text = match &limit.note {
        Some(doc) => format!("{limit_shown} ({doc})"),
        None => limit_shown,
    };
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .related_parts(net.parts.iter().copied())
        .related_pins(net.drivers.iter().copied())
        .related_nets(net.ground.rail)
        .message(message)
        .fact(name, limit_text, limit.source.clone())
        .input("level", level.volts)
        .input(name, limit.value);
    for rail in sources(cx, net) {
        f = rail_fact(cx, f.related_nets([rail]), rail);
    }
    // Behind a resistor the pin's own current matters: a clamp inside the part would hold it lower
    if wrong == Wrong::AboveMaximum && level.ohms > 0.0 {
        f = f.fact(
            "pin current",
            "none",
            Provenance::Assumed {
                rule: "the pin has no internal clamp and draws no current through its resistor"
                    .into(),
            },
        );
    }
    f.fix(fix).build()
}

/// The rails the level comes from, those of the driving pins included
fn sources(cx: &Ctx, net: &ControlNet) -> BTreeSet<NetId> {
    net.ends
        .iter()
        .copied()
        .filter(|n| !net.ground.is_low(cx, *n))
        .chain(net.drivers.iter().filter_map(|p| driver_supply(cx, *p)))
        .collect()
}

/// `+24V through R1 and R2`, `U3.4 (PA6), supplied by +3V3`
fn origin(cx: &Ctx, net: &ControlNet) -> String {
    let rails: Vec<&str> = sources(cx, net)
        .into_iter()
        .map(|n| cx.board().net(n).name.as_str())
        .collect();
    let rails = and_list(&rails);
    let mut text = if net.drivers.is_empty() {
        rails
    } else {
        format!("{}, supplied by {rails}", pin_list(cx, &net.drivers))
    };
    if !net.parts.is_empty() {
        text = format!(
            "{text} through {}",
            designators(cx, net.parts.iter().copied())
        );
    }
    text
}

fn rail_fact<'c, 'a>(cx: &Ctx, f: FindingBuilder<'c, 'a>, rail: NetId) -> FindingBuilder<'c, 'a> {
    let Some(voltage) = cx.power_tree().voltage(rail) else {
        return f;
    };
    f.fact(
        format!("{} voltage", cx.board().net(rail).name),
        format_si(voltage.value.0.max, Unit::Volt),
        voltage.source.clone(),
    )
}

inventory::submit!(Registered(&Rail15));

#[cfg(test)]
mod tests {
    #[test]
    fn enable_levels() {
        // U1: 5 V on a pin rated for its 3.3 V supply; U11: the same from an MCU at 5 V; U2: 24 V on a 6 V pin; U3:
        // 24 V through R1 on a 6.5 V pin; U4: the divider R2, R3 gives 0.45 V; U5: 0.8 V against 0.9 V. Right: U6
        // (its own supply), U7 (a divider to 4.8 V), U8 (a 65 V pin behind R6), U9 (off, tied to ground), U10 (from
        // a connector)
        let found = crate::testing::fingerprints(&super::Rail15, "rail-15_enable_levels");
        assert_eq!(
            found,
            [
                "RAIL-15:pin U1.3",
                "RAIL-15:pin U11.3",
                "RAIL-15:pin U2.3",
                "RAIL-15:pin U3.3",
                "RAIL-15:pin U4.3",
                "RAIL-15:pin U5.3"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn enables_held_off() {
        // U1 has its enable on ground and U2 through R1, each with an MCU on its output. Right: U3 (nothing on its
        // output), U4 (R3 to the input is an option that is not fitted), U5 (a connector may supply the rail too), U6
        // (pulled up)
        let found = crate::testing::fingerprints(&super::Rail15, "rail-15_enables_held_off");
        assert_eq!(
            found,
            ["RAIL-15:pin U1.3", "RAIL-15:pin U2.3"],
            "{found:?}"
        );
    }

    #[test]
    fn levels_count_from_the_own_ground() {
        // Three converters to a negative rail, their ground pins on it, whose enable takes 25 V at most. U3 has it on
        // +15V, 27 V above its ground. Right for the maximum: U1 on its own ground, U2 on GND, 12 V above it
        let found = crate::testing::fingerprints(&super::Rail15, "rail-15_negative_ground");
        assert_eq!(found, ["RAIL-15:pin U3.3"], "{found:?}");
    }
}
