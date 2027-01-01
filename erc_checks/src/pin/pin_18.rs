//! `PIN-18` Supply too low for a function that is used

use crate::component::SAME_REL;
use crate::hs::pair_links::usb_half;
use crate::meta::*;
use crate::text::{first_of, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::FunctionSupply;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pin18;

static META: CheckMeta = CheckMeta {
    id: "PIN-18",
    category: "PIN",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The function whose use the circuit shows: its lines lead to those of another USB part
const USB: &str = "USB";

/// Most names a message gives for the supply pins
const NAMED_MAX: usize = 3;

impl Check for Pin18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each rail that stays below the lowest supply the part data gives for USB, on a part whose USB lines lead to a
    /// connector or another USB part
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let Some(entry) = cx.part_data().get(part) else {
                continue;
            };
            for need in &entry.data.function_supply {
                if need.function == USB
                    && let Some(line) = used(cx, part, need)
                {
                    out.extend(low_rails(cx, part, need, line));
                }
            }
        }
        out
    }
}

/// A line of a function in use: the part's pin, and the pin at the far end
type Line = (PinId, PinId);

/// The first USB pin of the part whose line leads to a USB pin of another part
fn used(cx: &Ctx, part: PartId, need: &FunctionSupply) -> Option<Line> {
    let b = cx.board();
    let pins = need
        .pins
        .iter()
        .flat_map(|name| named_pins(cx.view(), part, std::slice::from_ref(name)));
    pins.into_iter().find_map(|pin| {
        let start = connected(cx, pin).filter(|net| !cx.power().is_power_net(*net))?;
        let paths = cx
            .conduction()
            .reach(cx.power(), start, Mode::Logic, Limits::default());
        let ends = paths.iter().map(|path| path.end);
        let nets: BTreeSet<NetId> = [start].into_iter().chain(ends).collect();
        let far = nets.iter().flat_map(|net| net_pins(b, *net)).find(|far| {
            let other = b.pin(*far).part;
            other != part && cx.fitted(other) && usb_half(cx, *far).is_some()
        })?;
        Some((pin, far))
    })
}

fn low_rails(cx: &Ctx, part: PartId, need: &FunctionSupply, (pin, far): Line) -> Vec<Finding> {
    let b = cx.board();
    let Some(min) = need.volts.min else {
        return Vec::new();
    };
    let mut rails: BTreeMap<NetId, BTreeSet<PinId>> = BTreeMap::new();
    for name in &need.supplies {
        for pin in named_pins(cx.view(), part, std::slice::from_ref(name)) {
            if let Some(net) = b.pin(pin).net {
                rails.entry(net).or_default().insert(pin);
            }
        }
    }
    let who = &b.part(part).designator;
    let volts = |v: f64| format_si(v, Unit::Volt);
    let low = rails.into_iter().filter_map(|(net, pins)| {
        let voltage = cx.power_tree().voltage(net)?;
        let most = voltage.value.0.max;
        if most >= min * (1.0 - SAME_REL) {
            return None;
        }
        let mut names: Vec<&str> = pins.iter().map(|p| b.pin(*p).name.as_str()).collect();
        names.dedup();
        let rail = &b.net(net).name;
        Some(
            cx.finding(&META)
                .part(part)
                .net(net)
                .related_pins(pins.iter().copied())
                .related_pins([pin, far])
                .message(format!(
                    "{who} uses {} ({} leads to {}), which needs {} at {}, and {rail} has {}",
                    need.function,
                    pin_list(cx, &[pin]),
                    pin_list(cx, &[far]),
                    volts(min),
                    first_of(&names, NAMED_MAX),
                    volts(most)
                ))
                .fact(
                    format!("{} lowest supply", need.function),
                    volts(min),
                    Provenance::Datasheet {
                        doc: need.volts.doc.clone(),
                    },
                )
                .fact(format!("{rail} voltage"), volts(most), voltage.source.clone())
                .input("voltage", volts(most))
                .fix("a rail of 3.3 V for the supply pin that the function uses, with level shifting of the other lines where they need it")
                .build(),
        )
    });
    low.collect()
}

inventory::submit!(Registered(&Pin18));

#[cfg(test)]
mod tests {
    #[test]
    fn usb_on_a_low_supply() {
        // U1 runs from 2.5 V with its USB lines on a connector through series resistors, U4 from 1.8 V with them on
        // a hub. Right: U2 (3.3 V), U3 (2.5 V with the two pins on LEDs), U6 (on the 2.5 V rail, its USB pins open)
        let found = crate::testing::fingerprints(&super::Pin18, "pin-18_usb_on_low_supply");
        assert_eq!(
            found,
            ["PIN-18:net +1V8|part U4", "PIN-18:net +2V5|part U1"],
            "{found:?}"
        );
    }
}
