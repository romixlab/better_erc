//! `BAT-8` No way to restart a device with a fixed battery

use super::lithium::{chargers, names_any, packs, texts, words};
use crate::clk::{is_reset_input, reset_nets};
use crate::meta::*;
use crate::seq::supervision::Guard;
use crate::text::designators;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::PinUse;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Bat8;

/// The setting that says whether the user can take the battery out
const BATTERY: &str = "battery";

static META: CheckMeta = CheckMeta {
    id: "BAT-8",
    category: "BAT",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: BATTERY,
        default: 0.0,
        unit: "",
        doc: "removable: the user can take the battery out; fixed: nobody can, also where it plugs in or sits in a holder; unstated: a cell on the board counts as fixed unless it is called a holder",
        choices: &["unstated", "removable", "fixed"],
    }],
};

/// The words of a part that a cell is put into
const HOLDERS: &[&str] = &["HOLDER", "CLIP", "SOCKET", "RETAINER"];

impl Check for Bat8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The fixed batteries that supply controllers which no button, switch or other part can restart, as candidates
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let batteries = batteries(cx);
        if batteries.is_empty() {
            return Vec::new();
        }
        let fitted = cx.view().fitted_components();
        let stuck: Vec<(PartId, BTreeSet<NetId>)> = fitted
            .filter(|part| cx.classes().get(*part).is_programmable())
            .map(|part| (part, Chain::behind(cx, part)))
            .filter(|(part, chain)| !chain.can_restart(cx, *part))
            .map(|(part, chain)| (part, chain.nets))
            .collect();
        batteries
            .into_iter()
            .filter_map(|battery| {
                let terminals = terminals(cx, battery);
                let parts: BTreeSet<PartId> = stuck
                    .iter()
                    .filter(|(_, nets)| !nets.is_disjoint(&terminals))
                    .map(|(part, _)| *part)
                    .collect();
                (!parts.is_empty()).then(|| finding(cx, battery, &parts))
            })
            .collect()
    }
}

/// The batteries that stay in the device
fn batteries(cx: &Ctx) -> BTreeSet<PartId> {
    let is_battery = |part: &PartId| cx.classes().get(*part) == PartClass::Battery;
    let all = || cx.view().fitted_components().filter(is_battery);
    match cx.choice(&META, BATTERY) {
        "removable" => BTreeSet::new(),
        "fixed" => all()
            .chain(packs(cx).into_iter().flat_map(|pack| pack.plugs))
            .collect(),
        _ => all().filter(|part| !is_holder(cx, *part)).collect(),
    }
}

fn is_holder(cx: &Ctx, part: PartId) -> bool {
    let footprint = cx.view().field(part, "Footprint").unwrap_or_default();
    let says = |text: &str| {
        let upper = text.to_uppercase();
        let words: Vec<&str> = words(&upper).collect();
        names_any(&words, HOLDERS)
    };
    footprint.to_uppercase().contains("HOLDER")
        || texts(cx, part).iter().any(|(text, _)| says(text))
}

/// The nets of a battery's terminals, grounds left out
fn terminals(cx: &Ctx, battery: PartId) -> BTreeSet<NetId> {
    let b = cx.board();
    let mut nets = part_nets(b, battery);
    nets.retain(|n| !cx.power().is_ground(*n) && b.net(*n).kind != NetKind::Unconnected);
    nets
}

/// What the supply of a part comes through, from the part back to every source
struct Chain {
    nets: BTreeSet<NetId>,
    /// The converters, chargers, transistors, switches and passive parts on the way
    parts: BTreeSet<PartId>,
    /// The pins that switch them
    controls: BTreeSet<PinId>,
}

impl Chain {
    fn behind(cx: &Ctx, part: PartId) -> Chain {
        let b = cx.board();
        let tree = cx.power_tree();
        let chargers = chargers(cx);
        let pass = |l: &Link| {
            l.kind != LinkKind::Resistor || l.ohms.is_some_and(|ohms| ohms <= MAX_FEED_OHMS)
        };
        let mut chain = Chain {
            nets: BTreeSet::new(),
            parts: BTreeSet::new(),
            controls: BTreeSet::new(),
        };
        let mut open: Vec<NetId> = cx
            .pins()
            .of_part(cx.view(), part, |u| u == PinUse::Supply)
            .filter_map(|pin| b.pin(pin).net)
            .collect();
        while let Some(net) = open.pop() {
            if cx.power().is_ground(net) || chain.nets.contains(&net) {
                continue;
            }
            for (net, path) in cx.feeds().region([net], &pass) {
                chain.nets.insert(net);
                chain.parts.extend(path);
                for converter in tree.converters.iter().filter(|c| c.output == Some(net)) {
                    chain.parts.insert(converter.part);
                    chain.controls.extend(converter.enable);
                    open.extend(converter.inputs.iter().copied());
                    // A charger with a power path gives the battery on to its system output
                    let own = chargers.iter().filter(|(part, _)| *part == converter.part);
                    open.extend(own.map(|(_, battery)| *battery));
                }
            }
        }
        let transistors = chain.parts.iter().filter(|part| cx.classes().get(**part).is_transistor());
        let gates: Vec<PinId> = transistors
            .flat_map(|part| b.part(*part).pins.iter().copied())
            .filter(|pin| matches!(b.pin(*pin).name.to_uppercase().as_str(), "G" | "GATE" | "B" | "BASE"))
            .collect();
        chain.controls.extend(gates);
        chain
    }

    /// Whether a person or another part can take the supply of `part` away or reset it: a switch in the supply, a
    /// button at a pin of a converter on the way or at the reset, or a part other than `part` that drives one of the
    /// enables or the reset
    fn can_restart(&self, cx: &Ctx, part: PartId) -> bool {
        let b = cx.board();
        if self.parts.iter().any(|p| is_button(cx, *p)) {
            return true;
        }
        let resets: BTreeSet<NetId> = reset_nets(cx)
            .into_iter()
            .filter(|(_, pins)| pins.iter().any(|pin| b.pin(*pin).part == part))
            .map(|(net, _)| net)
            .collect();
        let enables = self.controls.iter().filter_map(|pin| b.pin(*pin).net);
        let enables: BTreeSet<NetId> = around(
            cx,
            enables.filter(|net| !cx.power().is_power_net(*net)).collect(),
        );
        let resets = around(cx, resets);
        let is_converter = |p: &&PartId| cx.power_tree().of_part(**p).next().is_some();
        let guards: BTreeSet<PartId> = others(cx, &resets)
            .filter(|pin| !is_reset_input(cx, *pin))
            .map(|pin| b.pin(pin).part)
            .filter(|p| *p != part && cx.classes().get(*p).is_ic())
            .collect();
        let drives = |pin: PinId| {
            let other = b.pin(pin).part;
            let class = cx.classes().get(other);
            other != part && !self.parts.contains(&other) && (class.is_ic() || class.is_connector())
        };
        // A supervisor acts only when the supply falls; a watchdog and any other part may act by themselves
        let acts = |p: PartId| {
            Guard::of(cx, p).is_none_or(|g| g.watchdog.is_some_and(|w| connected(cx, w.pin).is_some()))
        };
        if guards.iter().any(|p| acts(*p)) || others(cx, &enables).any(drives) {
            return true;
        }
        let near = self.parts.iter().filter(is_converter).chain(&guards);
        let near: BTreeSet<NetId> = near.flat_map(|p| signals(cx, *p)).collect();
        let all: BTreeSet<NetId> = around(cx, near).into_iter().chain(enables).chain(resets).collect();
        others(cx, &all).any(|pin| is_button(cx, b.pin(pin).part))
    }
}

/// The pins of fitted parts on some nets
fn others<'c>(cx: &'c Ctx, nets: &'c BTreeSet<NetId>) -> impl Iterator<Item = PinId> + 'c {
    let b = cx.board();
    nets.iter()
        .flat_map(move |net| net_pins(b, *net))
        .filter(move |pin| cx.fitted(b.pin(*pin).part))
}

/// The nets of a part that are no supply and no ground
fn signals(cx: &Ctx, part: PartId) -> BTreeSet<NetId> {
    let mut nets = part_nets(cx.board(), part);
    nets.retain(|net| !cx.power().is_power_net(*net));
    nets
}

fn is_button(cx: &Ctx, part: PartId) -> bool {
    matches!(cx.classes().get(part), PartClass::Switch { .. })
}

/// The nets that a signal is joined to through anything but a capacitor, rails and grounds left out
fn around(cx: &Ctx, from: BTreeSet<NetId>) -> BTreeSet<NetId> {
    let mut open: Vec<NetId> = from.iter().copied().collect();
    let mut seen = from;
    while let Some(net) = open.pop() {
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            if !matches!(edge.element, Element::Capacitor(_))
                && !cx.classes().get(edge.part).is_ic()
                && !cx.power().is_power_net(far)
                && seen.insert(far)
            {
                open.push(far);
            }
        }
    }
    seen
}

fn finding(cx: &Ctx, battery: PartId, parts: &BTreeSet<PartId>) -> Finding {
    let who = designators(cx, parts.iter().copied());
    let cell = &cx.board().part(battery).designator;
    cx.finding(&META)
        .part(battery)
        .related_parts(parts.iter().copied())
        .candidate()
        .message(format!(
            "nothing can restart {who} while {cell} supplies it: no button or other part acts on its reset or on the supply, so a device that hangs stays so until the battery is empty"
        ))
        .input("controllers", &who)
        .fix("a button held for some seconds that resets the controller or opens the load switch, a charger with such a function, or the setting `battery` where the battery can be taken out")
        .build()
}

inventory::submit!(Registered(&Bat8));

#[cfg(test)]
mod tests {
    #[test]
    fn controllers_that_nothing_restarts() {
        // BT1 supplies U1 through a regulator that is always on, and BT2 supplies U3 through a load switch that U3
        // holds on itself. Right: BT3 (a button on the reset of U5), BT4 (a button on the enable of the regulator),
        // BT5 (a slide switch in the supply), BT6 (a holder), BT7 (a button at the manual reset of the supervisor)
        let found = crate::testing::fingerprints(&super::Bat8, "bat-8_fixed_battery");
        assert_eq!(found, ["BAT-8:part BT1", "BAT-8:part BT2"], "{found:?}");
    }
}
