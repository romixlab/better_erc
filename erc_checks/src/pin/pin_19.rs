//! `PIN-19` Joined pins of one part on different nets

use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_model::{EcadPinType, NetId, NetKind, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pin19;

static META: CheckMeta = CheckMeta {
    id: "PIN-19",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Pin19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins of one name that carry one current, on nets that nothing joins: the outputs of a regulator, load
    /// switch or other converter, its inputs where it has one output, and the drain and source of a single MOSFET.
    /// Candidates where some of the pins are on the net and others open.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let fitted = cx.view().fitted_components();
        fitted
            .flat_map(|part| twins(cx, part))
            .filter_map(|(part, pins)| judge(cx, part, &pins))
            .collect()
    }
}

/// The groups of pins of a part that share a name and a current
fn twins(cx: &Ctx, part: PartId) -> Vec<(PartId, Vec<PinId>)> {
    let b = cx.board();
    let class = cx.classes().get(part);
    let mut groups: BTreeMap<(u32, String), Vec<PinId>> = BTreeMap::new();
    for pin in &b.part(part).pins {
        let p = b.pin(*pin);
        let name = p.name.to_uppercase();
        if !name.is_empty() && name != "~" {
            groups.entry((p.unit, name)).or_default().push(*pin);
        }
    }
    let carries: BTreeSet<String> = if class.is_mosfet() {
        let is_single = groups.keys().filter(|(_, name)| is_gate(name)).count() == 1
            && groups
                .iter()
                .all(|((_, name), pins)| !is_gate(name) || pins.len() == 1);
        let main = ["D", "S", "DRAIN", "SOURCE"].map(str::to_owned);
        main.into_iter().filter(|_| is_single).collect()
    } else if class.is_connector() || class.is_programmable() || has_channels(cx, &groups) {
        // The core regulator of a controller has a capacitor of its own at each output pin (the VCAP pins of an STM32)
        BTreeSet::new()
    } else {
        power_names(cx, part)
    };
    groups
        .into_iter()
        .filter(|((_, name), pins)| pins.len() > 1 && carries.contains(name))
        .map(|(_, pins)| (part, pins))
        .collect()
}

fn is_gate(name: &str) -> bool {
    matches!(name, "G" | "GATE")
}

/// Whether a part has several channels whose pins share their names: an input or output for signals comes twice
fn has_channels(cx: &Ctx, groups: &BTreeMap<(u32, String), Vec<PinId>>) -> bool {
    let b = cx.board();
    let is_signal = |pin: &PinId| {
        matches!(
            b.pin(*pin).etype.get(),
            Some(
                EcadPinType::Input
                    | EcadPinType::Output
                    | EcadPinType::Bidirectional
                    | EcadPinType::OpenCollector
            )
        )
    };
    let own_source = |pin: &PinId| {
        let p = b.pin(*pin);
        p.net.is_some_and(|net| {
            cx.feeds()
                .sources_on(net)
                .iter()
                .any(|s| s.pin == *pin || b.pin(s.pin).name == p.name && s.part == p.part)
        })
    };
    groups
        .values()
        .any(|pins| pins.len() > 1 && pins.iter().all(|p| is_signal(p) && !own_source(p)))
}

/// The names of the pins through which a part gives power, and of those it takes it in by where it has one output. The
/// power outputs of a part that is no converter, such as the core supply of a hub, may want a capacitor each: left out.
fn power_names(cx: &Ctx, part: PartId) -> BTreeSet<String> {
    let b = cx.board();
    let pins = &b.part(part).pins;
    let is_converter = cx.power_tree().of_part(part).next().is_some();
    let is_source = |pin: &PinId| {
        b.pin(*pin).net.is_some_and(|net| {
            cx.feeds().sources_on(net).iter().any(|s| {
                let gives = match s.kind {
                    SourceKind::Regulator | SourceKind::LoadSwitch => true,
                    SourceKind::PowerOut => is_converter,
                    SourceKind::Connector | SourceKind::Battery => false,
                };
                s.pin == *pin && gives
            })
        })
    };
    let name = |pin: &PinId| b.pin(*pin).name.to_uppercase();
    let mut names: BTreeSet<String> = pins.iter().filter(|p| is_source(p)).map(name).collect();
    let mut converters = cx.power_tree().of_part(part);
    if let (Some(converter), None) = (converters.next(), converters.next()) {
        let on_input = pins.iter().filter(|pin| {
            let p = b.pin(**pin);
            let is_input = p.net.is_some_and(|net| converter.inputs.contains(&net));
            is_input && p.etype.get() == Some(&EcadPinType::PowerIn)
        });
        names.extend(on_input.map(name));
    }
    names
}

fn judge(cx: &Ctx, part: PartId, pins: &[PinId]) -> Option<Finding> {
    let b = cx.board();
    let (wired, open): (Vec<PinId>, Vec<PinId>) = pins.iter().copied().partition(|pin| {
        let p = b.pin(*pin);
        !p.no_connect
            && p.net
                .is_some_and(|net| b.net(net).kind != NetKind::Unconnected)
    });
    let mut nets: Vec<NetId> = wired.iter().filter_map(|pin| b.pin(*pin).net).collect();
    nets.sort_unstable();
    nets.dedup();
    let first = *nets.first()?;
    let region = joined(cx, first);
    let is_ground = |net: NetId| cx.power().is_ground(net);
    let is_apart = nets
        .iter()
        .any(|net| !region.contains(net) && !(is_ground(first) && is_ground(*net)));
    let who = &b.part(part).designator;
    let name = &b.pin(pins[0]).name;
    let f = cx
        .finding(&META)
        .part(part)
        .related_pins(pins.iter().copied());
    if is_apart {
        let names: Vec<&str> = nets.iter().map(|net| b.net(*net).name.as_str()).collect();
        let found = f
            .nets(nets.iter().copied())
            .message(format!(
                "the {name} pins of {who} are one terminal, and they are on different nets: {} on {}",
                pin_list(cx, &wired),
                and_list(&names)
            ))
            .fix("all pins of the terminal on one net; a net label that was renamed at one pin only is the usual cause");
        return Some(found.build());
    }
    if open.is_empty() {
        return None;
    }
    Some(
        f.net(first)
            .candidate()
            .message(format!(
                "{} of {who} left open, while {} on {}: the pins share the current of one terminal",
                pin_list(cx, &open),
                pin_list(cx, &wired),
                b.net(first).name
            ))
            .fix("every pin of the terminal on the net, unless the datasheet allows some of them open")
            .build(),
    )
}

/// The nets that a net is one with for power: everything but a diode, a switch or a transistor joins them
fn joined(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let passes = |l: &Link| match l.kind {
        LinkKind::Resistor => l.ohms.is_some_and(|r| r <= MAX_FEED_OHMS),
        LinkKind::Ferrite
        | LinkKind::Inductor
        | LinkKind::Fuse
        | LinkKind::Jumper
        | LinkKind::NetTie
        | LinkKind::Internal => true,
        LinkKind::Diode | LinkKind::Switch | LinkKind::Transistor => false,
    };
    cx.feeds().region([net], &passes).into_keys().collect()
}

inventory::submit!(Registered(&Pin19));

#[cfg(test)]
mod tests {
    #[test]
    fn twins_on_different_nets() {
        // U1 has its outputs on two nets, Q1 one of its source pins; U2 has one of its outputs open, a candidate.
        // Right: U3 (both outputs on one rail), U4 (a resistor of 10 mΩ behind each output), U5 (two channels whose
        // pins share their names), Q2
        let found = crate::testing::fingerprints(&super::Pin19, "pin-19_joined_pins");
        assert_eq!(
            found,
            [
                "PIN-19:net +3V3_B|part U2",
                "PIN-19:net /SRC_1|net GND|part Q1",
                "PIN-19:net /VOUT_A|net /VOUT_A_1|part U1",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn core_supply_pins_with_a_capacitor_each() {
        // The two VCAP pins of an STM32H743 have the same name and a net each
        let found = crate::testing::fingerprints(&super::Pin19, "dec-3_stm32_vcap");
        assert!(found.is_empty(), "{found:?}");
    }
}
