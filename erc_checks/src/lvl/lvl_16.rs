//! `LVL-16` Isolator whose default output is unsafe

use crate::ana::analog_path::{joined, series_ohms};
use crate::drv::drv_gate::{base, fet};
use crate::meta::*;
use crate::pin_data::pin_data;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::class::{BjtPolarity, Channel};
use erc_model::part_data::StrapLevel;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Lvl16;

static META: CheckMeta = CheckMeta {
    id: "LVL-16",
    category: "LVL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// A part that the level of the output turns on
struct Load {
    part: PartId,
    /// What a transistor switches on
    switched: Option<PartId>,
    /// What happens, as the end of a sentence
    effect: String,
}

impl Check for Lvl16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The outputs with a default level in the part data, against what that level does on their net and behind series
    /// resistors: an input of a gate driver, a transistor that switches a load, or the driver enable of a transceiver
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            for pin in &b.part(part).pins {
                let Some((data, source)) = pin_data(cx, *pin, |d| d.input_lost.is_some()) else {
                    continue;
                };
                let (Some(level), Some(net)) = (data.input_lost, b.pin(*pin).net) else {
                    continue;
                };
                if cx.power().is_power_net(net) {
                    continue;
                }
                let loads: Vec<Load> = joined(cx, net, f64::INFINITY, false, &series_ohms)
                    .into_keys()
                    .filter(|n| !cx.power().is_power_net(*n))
                    .flat_map(|n| turned_on(cx, n, level))
                    .collect();
                if !loads.is_empty() {
                    out.push(finding(cx, *pin, net, level, source, &loads));
                }
            }
        }
        out
    }
}

/// What the level on `net` turns on
fn turned_on(cx: &Ctx, net: NetId, level: StrapLevel) -> Vec<Load> {
    let b = cx.board();
    let high = level == StrapLevel::High;
    let mut out: Vec<Load> = net_pins(b, net)
        .filter(|pin| cx.fitted(b.pin(*pin).part))
        .filter_map(|pin| enabled(cx, pin, level))
        .collect();
    let mut seen = BTreeSet::new();
    for edge in &cx.conduction().edges {
        let controlled = edge.element == Element::Transistor { control: Some(net) };
        if controlled && closes_at(cx, edge) == Some(high) && seen.insert(edge.part) {
            out.extend(switched(cx, edge));
        }
    }
    out
}

/// An input that turns its part on at `level`: of a gate driver in the part data, or the driver enable of a transceiver
fn enabled(cx: &Ctx, pin: PinId, level: StrapLevel) -> Option<Load> {
    let b = cx.board();
    let part = b.pin(pin).part;
    let name = &b.part(part).designator;
    let entry = cx.part_data().get(part);
    if let Some(driver) = entry.and_then(|e| e.data.gate_driver.as_ref()) {
        let (own, others) = match level {
            StrapLevel::High => (&driver.on_high, &driver.on_low),
            StrapLevel::Low => (&driver.on_low, &driver.on_high),
        };
        // The inputs of the other sense have to let the output turn on
        let lets = |other: &PinId| {
            b.pin(*other).net.is_some_and(|n| match level {
                StrapLevel::High => cx.power().is_ground(n),
                StrapLevel::Low => cx.power().is_rail(n),
            })
        };
        let turns_on = named_pins(cx.view(), part, own).contains(&pin)
            && named_pins(cx.view(), part, others).iter().all(lets);
        return turns_on.then(|| Load {
            part,
            switched: None,
            effect: format!("the gate driver {name} turns its transistor on"),
        });
    }
    let transmits = level == StrapLevel::High
        && matches!(cx.classes().get(part), PartClass::Transceiver { .. })
        && cx.pins().what(pin) == Some(PinUse::OutputEnable { active_low: false });
    transmits.then(|| Load {
        part,
        switched: None,
        effect: format!("{name} drives its bus"),
    })
}

/// The level at the control of a transistor that closes it: high for one to ground, low for one from a rail
fn closes_at(cx: &Ctx, edge: &Edge) -> Option<bool> {
    let power = cx.power();
    if let Some(fet) = fet(cx, edge) {
        return match fet.channel {
            Channel::N if power.is_ground(fet.base) => Some(true),
            Channel::P if power.is_rail(fet.base) => Some(false),
            _ => None,
        };
    }
    let PartClass::Bjt {
        polarity: Some(polarity),
    } = cx.classes().get(edge.part)
    else {
        return None;
    };
    let ends = [edge.a, edge.b].map(|n| base(cx, n));
    match polarity {
        BjtPolarity::Npn if ends.iter().any(|n| power.is_ground(*n)) => Some(true),
        BjtPolarity::Pnp if ends.iter().any(|n| power.is_rail(*n)) => Some(false),
        _ => None,
    }
}

/// What the closed transistor switches on: a relay, motor or solenoid at its output. A transistor that only pulls a
/// signal says nothing of what the signal does.
fn switched(cx: &Ctx, edge: &Edge) -> Option<Load> {
    let b = cx.board();
    let load = [edge.a, edge.b]
        .into_iter()
        .filter(|n| !cx.power().is_power_net(*n))
        .flat_map(|n| net_pins(b, n))
        .map(|pin| b.pin(pin).part)
        .find(|part| {
            let class = cx.classes().get(*part);
            let is_load = matches!(
                class,
                PartClass::Relay | PartClass::Motor | PartClass::Solenoid
            );
            cx.fitted(*part) && is_load
        })?;
    Some(Load {
        part: edge.part,
        switched: Some(load),
        effect: format!(
            "{} switches {} on",
            b.part(edge.part).designator,
            b.part(load).designator
        ),
    })
}

fn finding(
    cx: &Ctx,
    pin: PinId,
    net: NetId,
    level: StrapLevel,
    source: Provenance,
    loads: &[Load],
) -> Finding {
    let b = cx.board();
    let part = b.pin(pin).part;
    let who = &b.part(part).designator;
    let effects: Vec<&str> = loads.iter().map(|l| l.effect.as_str()).collect();
    let (other, suffix) = match level {
        StrapLevel::High => (StrapLevel::Low, "with"),
        StrapLevel::Low => (StrapLevel::High, "without"),
    };
    cx.finding(&META)
        .part(part)
        .net(net)
        .related_pins([pin])
        .related_parts(loads.iter().map(|l| l.part))
        .related_parts(loads.iter().filter_map(|l| l.switched))
        .message(format!(
            "{} goes {} while the input side of {who} has no supply: {}",
            pin_list(cx, &[pin]),
            level.name(),
            and_list(&effects),
        ))
        .fact(format!("{} default", b.pin_name(pin)), level.name(), source)
        .fix(format!(
            "the variant of {who} whose default output is {}, such as an ISO77xx {suffix} the suffix F",
            other.name()
        ))
        .build()
}

inventory::submit!(Registered(&Lvl16));

#[cfg(test)]
mod tests {
    #[test]
    fn default_level_switches_on() {
        // U1 (default high) drives the gate driver U3 and, over R1, Q1 with the relay K1; U6 (default high) the driver
        // enable of the transceiver U7. Right: U2, the variant with a default of low, on the circuit of U1 (U4, Q2, K2),
        // and U5 (default high) into a port and the gate of Q3, which only pulls a signal
        let found = crate::testing::fingerprints(&super::Lvl16, "lvl-16_default_output");
        assert_eq!(
            found,
            [
                "LVL-16:net /DE_ISO|part U6",
                "LVL-16:net /PWM_ISO1|part U1",
                "LVL-16:net /RELAY_ISO1|part U1",
            ],
            "{found:?}"
        );
    }
}
