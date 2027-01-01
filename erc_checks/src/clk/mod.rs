//! `CLK` - clocks and reset: crystal case pads, reset inputs without a pull-up or capacitor, reset buttons, push-pull
//! drivers on reset lines, shared resets, clock fan-out; reset and clock pins by name ([`erc_analysis::pin_name`])

mod clk_1;
mod clk_10;
mod clk_11;
mod clk_12;
mod clk_13;
mod clk_14;
mod clk_15;
mod clk_16;
mod clk_17;
mod clk_18;
mod clk_19;
mod clk_2;
mod clk_20;
mod clk_21;
mod clk_22;
mod clk_3;
mod clk_4;
mod clk_5;
mod clk_6;
mod clk_7;
mod clk_8;
mod clk_9;
pub(crate) mod clk_accuracy;
pub(crate) mod clk_parts;

use crate::Ctx;
use erc_analysis::pin_name::{PinFunction, active_low, states};
use erc_analysis::pins::named_pins;
use erc_model::part_data::ResetCapacitor;
use erc_model::{EcadPinType, NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// A reset input: a pin of a fitted IC, MCU, SoC or FPGA whose name states reset, of a type that is no output or
/// supply (a supervisor's `RESET` output and a header's `nRESET` are sources, not inputs), and used as a reset
/// ([`used_otherwise`])
pub(crate) fn is_reset_input(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let p = b.pin(pin);
    let class = cx.classes().get(p.part);
    cx.fitted(p.part)
        && (class.is_ic() || class.is_programmable())
        && !p.no_connect
        && !matches!(
            p.etype.get(),
            Some(
                EcadPinType::Output
                    | EcadPinType::OpenCollector
                    | EcadPinType::OpenEmitter
                    | EcadPinType::PowerOut
                    | EcadPinType::PowerIn
                    | EcadPinType::NoConnect
            )
        )
        && states(p.function_text(), PinFunction::Reset)
        && !used_otherwise(cx, pin)
}

/// Whether a pin whose name states reset does another job: a converter's `RUN`, which enables it (`ITH/RUN`), or a
/// flash's `HOLD/RESET/IO3` wired to a controller as the data line. That takes the flash's IO2 on the same controller:
/// with it elsewhere the bus has one or two data lines, and a spare pin of the controller drives the reset
fn used_otherwise(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let p = b.pin(pin);
    let class = cx.classes().get(p.part);
    let names = || p.function_text().split('/');
    if class.is_regulator() {
        return names()
            .filter(|name| states(name, PinFunction::Reset))
            .all(|name| name.to_uppercase().contains("RUN"));
    }
    let controllers = |pin: PinId| -> BTreeSet<PartId> {
        b.pin(pin)
            .net
            .filter(|net| !cx.power().is_rail(*net) && !cx.power().is_ground(*net))
            .into_iter()
            .flat_map(|net| erc_analysis::graph::net_pins(b, net))
            .map(|q| b.pin(q).part)
            .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_programmable())
            .collect()
    };
    let is_io2 = |pin: PinId| {
        let mut names = b.pin(pin).function_text().split('/');
        names.any(|name| data_line(name) == Some('2'))
    };
    if class.is_programmable() || !names().any(|name| data_line(name).is_some()) {
        return false;
    }
    let own = controllers(pin);
    let mut io2 = b.part(p.part).pins.iter().filter(|q| is_io2(**q));
    io2.any(|q| !own.is_disjoint(&controllers(*q)))
}

/// The number of a quad or octal flash's data line that one of a pin's names gives: `IO3`, `IO_{3}`, `SIO3`, `DQ3`
fn data_line(name: &str) -> Option<char> {
    let plain: String = name.chars().filter(char::is_ascii_alphanumeric).collect();
    let number = ["SIO", "IO", "DQ"]
        .iter()
        .find_map(|stem| plain.strip_prefix(stem))?;
    let mut digits = number.chars();
    let digit = digits.next().filter(char::is_ascii_digit)?;
    digits.next().is_none().then_some(digit)
}

/// Whether a reset input is active low: its name says so (`NRST`, `~{RESET}`, `RUN`, `CHIP_PU`), or it is an
/// MCU's, SoC's or FPGA's (their resets are active low)
pub(crate) fn is_active_low(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let p = b.pin(pin);
    active_low(p.function_text()) || cx.classes().get(p.part).is_programmable()
}

/// The reset inputs by the net they are on; nets that are a rail or a ground (a reset tied off) are left out
pub(crate) fn reset_nets(cx: &Ctx) -> BTreeMap<NetId, Vec<PinId>> {
    let b = cx.board();
    let power = cx.power();
    let mut out: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        for pin in &b.part(part).pins {
            if let Some(net) = b.pin(*pin).net
                && !power.is_power_net(net)
                && is_reset_input(cx, *pin)
            {
                out.entry(net).or_default().push(*pin);
            }
        }
    }
    out
}

/// The active-low reset nets: those with at least one active-low reset input, with all their reset inputs
pub(crate) fn active_low_reset_nets(cx: &Ctx) -> BTreeMap<NetId, Vec<PinId>> {
    reset_nets(cx)
        .into_iter()
        .filter(|(_, pins)| {
            pins.iter()
                .any(|p| is_active_low(cx, *p) && !gives_power_good(cx, *p))
        })
        .collect()
}

/// Whether a pin is also the part's own power-good output (`RUN_PG` of a compute module), which the part holds itself
fn gives_power_good(cx: &Ctx, pin: PinId) -> bool {
    states(cx.board().pin(pin).function_text(), PinFunction::PowerGood)
}

/// The reset inputs on a net that take no capacitor straight on the pin, by the part database, and what the maker
/// wants instead: the strictest of them where several share the net
pub(crate) fn capacitor_rule(cx: &Ctx, pins: &[PinId]) -> Option<(ResetCapacitor, Provenance)> {
    let rules: Vec<(ResetCapacitor, Provenance)> = pins
        .iter()
        .filter_map(|pin| {
            let part = cx.board().pin(*pin).part;
            let entry = cx.part_data().get(part)?;
            let data = entry.data.pins.iter().find(|data| {
                data.reset_capacitor.is_some()
                    && named_pins(cx.view(), part, &data.names).contains(pin)
            })?;
            let source = Provenance::Datasheet {
                doc: data.doc.clone(),
            };
            Some((data.reset_capacitor?, source))
        })
        .collect();
    let none = rules.iter().find(|(rule, _)| *rule == ResetCapacitor::None);
    none.or(rules.first()).cloned()
}

/// The push-pull outputs (pin type `output`) of fitted parts on a net
pub(crate) fn push_pull_outputs(cx: &Ctx, net: NetId) -> Vec<PinId> {
    let b = cx.board();
    erc_analysis::graph::net_pins(b, net)
        .filter(|p| {
            let pin = b.pin(*p);
            cx.fitted(pin.part) && pin.etype.get() == Some(&EcadPinType::Output)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::data_line;

    #[test]
    fn data_lines_by_name() {
        for name in ["IO3", "IO_{3}", "SIO3", "DQ3"] {
            assert_eq!(data_line(name), Some('3'), "{name}");
        }
        for name in ["~{RESET}", "~{HOLD}", "GPIO3", "IO", "IO13"] {
            assert_eq!(data_line(name), None, "{name}");
        }
    }
}
