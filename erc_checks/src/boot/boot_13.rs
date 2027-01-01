//! `BOOT-13` Reset button or watchdog resets only the processor

use super::boot_pins::is_button;
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::mux::mux_pins::reached;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::RestartPin;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Boot13;

static META: CheckMeta = CheckMeta {
    id: "BOOT-13",
    category: "BOOT",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// Most parts between a button or a watchdog output and the input it acts on
const SERIES_MAX: usize = 2;

/// A pin with a part in a restart, by the part data
struct Role {
    pin: PinId,
    doc: String,
    source: Provenance,
}

impl Check for Boot13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The processors whose reset input is on a net with a power manager that can switch the supplies off and on
    /// again: a push button that pulls only the reset input low, and a watchdog output that leads to the reset input
    /// or nowhere.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let power_inputs = with_role(cx, RestartPin::PowerCycleInput);
        let watchdog_inputs = with_role(cx, RestartPin::WatchdogInput);
        let mut out = Vec::new();
        for reset in with_role(cx, RestartPin::ProcessorReset) {
            let nets = nets_of(cx, reset.pin);
            let on_reset = parts_on(cx, &nets);
            let of_manager = |role: &&Role| on_reset.contains(&cx.board().pin(role.pin).part);
            let inputs: Vec<&Role> = power_inputs.iter().filter(of_manager).collect();
            let mut for_watchdog: Vec<&Role> = watchdog_inputs.iter().filter(of_manager).collect();
            let cycle: BTreeSet<NetId> = inputs
                .iter()
                .chain(&for_watchdog)
                .flat_map(|input| nets_of(cx, input.pin))
                .collect();
            if for_watchdog.is_empty() {
                for_watchdog.clone_from(&inputs);
            }
            if for_watchdog.is_empty() {
                continue;
            }
            let processor = cx.board().pin(reset.pin).part;
            let buttons = buttons_on(cx, &nets);
            if !inputs.is_empty() && !buttons.is_empty() && buttons_on(cx, &cycle).is_empty() {
                out.push(by_button(cx, &reset, &inputs, &buttons));
            }
            for watchdog in with_role(cx, RestartPin::WatchdogOutput) {
                if cx.board().pin(watchdog.pin).part != processor {
                    continue;
                }
                let own = nets_of(cx, watchdog.pin);
                if !own.is_disjoint(&cycle) {
                    continue;
                }
                if !own.is_disjoint(&nets) {
                    out.push(by_watchdog(
                        cx,
                        &watchdog,
                        &for_watchdog,
                        "leads to the reset input of the processor itself",
                    ));
                } else if is_open(cx, watchdog.pin, &own) {
                    out.push(by_watchdog(cx, &watchdog, &for_watchdog, "is open"));
                }
            }
        }
        out
    }
}

/// The pins of fitted parts that the part data gives this role
fn with_role(cx: &Ctx, role: RestartPin) -> Vec<Role> {
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        if !cx.fitted(*part) {
            continue;
        }
        for data in entry.data.pins.iter().filter(|p| p.restart == Some(role)) {
            for pin in named_pins(cx.view(), *part, &data.names) {
                out.push(Role {
                    pin,
                    doc: data.doc.clone(),
                    source: Provenance::PartDb {
                        file: entry.file.clone(),
                        entry: entry.entry.clone(),
                    },
                });
            }
        }
    }
    out
}

/// The nets a pin's signal reaches over resistors, diodes and the like
fn nets_of(cx: &Ctx, pin: PinId) -> BTreeSet<NetId> {
    cx.board()
        .pin(pin)
        .net
        .map(|net| reached(cx, net, Mode::Dc, SERIES_MAX))
        .unwrap_or_default()
        .into_iter()
        .collect()
}

fn parts_on(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    let b = cx.board();
    nets.iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part))
        .collect()
}

/// The push buttons from one of the nets to ground
fn buttons_on(cx: &Ctx, nets: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    nets.iter()
        .flat_map(|net| cx.conduction().edges_at(*net).map(move |edge| (*net, edge)))
        .filter(|(net, edge)| {
            edge.element == Element::Switch
                && cx.power().is_ground(edge.far(*net))
                && is_button(cx, edge.part)
        })
        .map(|(_, edge)| edge.part)
        .collect()
}

/// Whether nothing but resistors, capacitors and test points is on the nets of a pin
fn is_open(cx: &Ctx, pin: PinId, nets: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    if b.pin(pin)
        .net
        .is_some_and(|net| cx.power().is_power_net(net))
    {
        return false;
    }
    nets.iter().flat_map(|net| net_pins(b, *net)).all(|other| {
        let part = b.pin(other).part;
        let class = cx.classes().get(part);
        other == pin
            || !cx.fitted(part)
            || class.is_resistor()
            || class.is_capacitor()
            || class == PartClass::TestPoint
    })
}

const CONSEQUENCE: &str =
    "memories, cards and peripherals keep their state, and the board may not start again";

fn by_button(cx: &Ctx, reset: &Role, inputs: &[&Role], buttons: &BTreeSet<PartId>) -> Finding {
    let pins: Vec<PinId> = inputs.iter().map(|input| input.pin).collect();
    finding(cx, reset)
        .parts(buttons.iter().copied())
        .related_pins(pins.iter().copied())
        .message(format!(
            "{} resets only the processor, at {}: no button acts on {}, which would switch the supplies off and on, so {CONSEQUENCE}",
            designators(cx, buttons.iter().copied()),
            pin_list(cx, &[reset.pin]),
            pin_list(cx, &pins),
        ))
        .fix(format!(
            "the button on {} in place of the processor's reset input",
            pin_list(cx, &pins[..1])
        ))
        .build()
}

fn by_watchdog(cx: &Ctx, watchdog: &Role, inputs: &[&Role], how: &str) -> Finding {
    let pins: Vec<PinId> = inputs.iter().map(|input| input.pin).collect();
    finding(cx, watchdog)
        .related_pins(pins.iter().copied())
        .message(format!(
            "{} {how}, and nothing takes it to {}: a reset by the watchdog leaves the supplies on, so {CONSEQUENCE}",
            pin_list(cx, &[watchdog.pin]),
            pin_list(cx, &pins),
        ))
        .fix(format!("the watchdog output on {}", pin_list(cx, &pins)))
        .build()
}

/// A finding on a pin, with what the part data says of it
fn finding<'c, 'a>(cx: &'c Ctx<'a>, role: &Role) -> FindingBuilder<'c, 'a> {
    cx.finding(&META).pin(role.pin).fact(
        cx.board().pin_name(role.pin),
        &role.doc,
        role.source.clone(),
    )
}

inventory::submit!(Registered(&Boot13));

#[cfg(test)]
mod tests {
    #[test]
    fn resets_of_the_processor_alone() {
        // SW1 is on POR_B of U1, whose WDOG_ANY leads to POR_B too; WDOG_ANY of U3 is open. Right: U5 with SW3 on
        // PMIC_RST_B and WDOG_ANY on WDOG_B. U7 has no power manager
        let schematic = "boot-13_processor_only_reset";
        let found = crate::testing::fingerprints(&super::Boot13, schematic);
        assert_eq!(
            found,
            [
                "BOOT-13:part SW1|pin U1.3",
                "BOOT-13:pin U1.4",
                "BOOT-13:pin U3.4"
            ],
            "{found:?}"
        );
        // The button belongs on PMIC_RST_B alone, the watchdog on WDOG_B alone
        let opts = crate::testing::with_project(schematic);
        for f in crate::testing::report_with(&super::Boot13, schematic, &opts).findings {
            let of_button = f.fingerprint_names().contains("SW1");
            assert_eq!(f.message.contains("PMIC_RST_B"), of_button, "{}", f.message);
            assert_eq!(f.message.contains("WDOG_B"), !of_button, "{}", f.message);
        }
    }
}
