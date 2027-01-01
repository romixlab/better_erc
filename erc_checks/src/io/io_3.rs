//! `IO-3` Enable driven by a GPIO without a pull

use super::io_levels::{
    control, control_pins, level_name, on_fact, on_level, phase, reset_level, when_open,
};
use super::io_off::held_off;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::part_data::WhenOpen;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Io3;

static META: CheckMeta = CheckMeta {
    id: "IO-3",
    category: "IO",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Values,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Whether an enable or shutdown pin is this check's: not a transceiver's (SER-15), nor an oscillator's, which has
/// an internal pull unless its datasheet says otherwise
fn is_wanted(cx: &Ctx, pin: PinId, what: PinUse) -> bool {
    let class = cx.classes().get(cx.board().pin(pin).part);
    what.is_enable()
        && match class {
            PartClass::Transceiver { .. } => false,
            PartClass::Oscillator => when_open(cx, pin) == Some(WhenOpen::Forbidden),
            c => !c.is_programmable(),
        }
}

/// What the parts switch on: the rails they make, else the parts themselves
pub(super) fn turned_on(cx: &Ctx, parts: &BTreeSet<PartId>) -> (String, BTreeSet<NetId>) {
    let b = cx.board();
    let pins = parts.iter().flat_map(|part| {
        cx.pins()
            .of_part(cx.view(), *part, |u| u == PinUse::PowerOutput)
            .filter_map(move |p| b.pin(p).net)
    });
    let made = cx
        .power_tree()
        .converters
        .iter()
        .filter(|c| parts.contains(&c.part))
        .filter_map(|c| c.output);
    let rails: BTreeSet<NetId> = pins.chain(made).collect();
    let names: BTreeSet<&str> = rails.iter().map(|n| b.net(*n).name.as_str()).collect();
    let text = if names.is_empty() {
        designators(cx, parts.iter().copied())
    } else {
        and_list(&names.into_iter().collect::<Vec<_>>())
    };
    (text, rails)
}

impl Check for Io3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets of enable and shutdown pins that only ports or switched outputs drive, with no pull: a finding
    /// unless the ports hold the off level from reset, by the part data or the `default_gpio_state` property.
    /// Also, as candidates, the parts that the board holds off for good
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (net, enables) in control_pins(cx, |pin, what| is_wanted(cx, pin, what)) {
            let c = control(cx, net, &enables);
            if c.held || c.up || c.down || c.loose.is_empty() {
                continue;
            }
            let level = reset_level(cx, &c.loose);
            let pins: Vec<PinId> = enables
                .into_iter()
                .filter(|p| {
                    level
                        .as_ref()
                        .is_none_or(|l| on_level(cx, *p) == Some(l.value))
                })
                .collect();
            if pins.is_empty() {
                continue;
            }
            let parts: BTreeSet<PartId> = pins.iter().map(|p| b.pin(*p).part).collect();
            let (names, drivers) = (pin_list(cx, &pins), pin_list(cx, &c.loose));
            let (when, (on, rails)) = (phase(cx, &c.loose), turned_on(cx, &parts));
            let what = match &level {
                Some(l) => format!(
                    "{drivers} holds it {}, the on level, {when}: {on} may be on before firmware decides",
                    level_name(l.value)
                ),
                None => format!(
                    "only {drivers} drives it and nothing pulls it, so its level is undefined {when}: {on} may turn on"
                ),
            };
            let mut f = cx
                .finding(&META)
                .net(net)
                .pins(pins.iter().copied())
                .related_pins(c.loose.iter().copied())
                .related_nets(rails)
                .message(format!("{names} on {}: {what}", b.net(net).name))
                .fix("a pull resistor to the off level; if the driver holds that level in reset, state it in its `default_gpio_state` property");
            for pin in &pins {
                if let Some(on) = on_fact(cx, *pin) {
                    let text = format!("enable, on when {}", level_name(on.value));
                    f = f.fact(b.pin_name(*pin), text, on.source);
                }
            }
            if let Some(l) = level {
                f = f.fact("driver in reset", level_name(l.value), l.source);
            }
            out.push(f.build());
        }
        out.extend(held_off(cx, &META));
        out
    }
}

inventory::submit!(Registered(&Io3));

#[cfg(test)]
mod tests {
    #[test]
    fn enables_without_pulls() {
        let found = crate::testing::fingerprints(&super::Io3, "io-3_enable_pulls");
        assert_eq!(
            found,
            [
                "IO-3:net /EN_NO_PULL|pin U2.3",
                "IO-3:net /EN_ON_IN_RESET|pin U7.3",
                "IO-3:net /EN_SERIES|pin U3.3"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn parts_held_off_for_good() {
        // EN of U1 is on ground, R1 alone holds EN of U2 low, and RESET of U10 is on ground. Left out: U3, whose reset
        // has only the pull-down R2, which CLK-5 reports. Right: U4 with a test point and U5
        // with a header on EN, U6 with a second resistor that is not fitted, the spare U7, U8 that is on with EN low by
        // the part data, and U9 on its supply
        let report = crate::testing::report_with(
            &super::Io3,
            "io-3_held_off",
            &crate::RunOptions::default(),
        );
        let found: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(
            found,
            ["IO-3:part U1", "IO-3:part U10", "IO-3:part U2"],
            "{found:?}"
        );
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }

    /// Quiet: an enable that `RAIL-15` reports, the reset of an eMMC, parts that run with their `EN` low or their
    /// unmarked `SHDN` high by the part data, and an inverting regulator whose `EN` and ground pin are on its negative
    /// output
    #[test]
    fn held_off_says_nothing_twice_and_nothing_wrong() {
        for sheet in [
            "mem-6_emmc_supply_and_reset",
            "rail-23_sibling_frequencies",
            "rate-25_ripple_current",
            "rate-27_resistor_pulses",
            "rf-3_dc_blocks",
        ] {
            let report =
                crate::testing::report_with(&super::Io3, sheet, &crate::RunOptions::default());
            assert!(
                report.candidates.is_empty(),
                "{sheet}: {:?}",
                report.candidates
            );
        }
        let report = crate::testing::report_with(
            &super::Io3,
            "rail-15_enables_held_off",
            &crate::RunOptions::default(),
        );
        let found: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(found, ["IO-3:part U5"], "{found:?}");
    }

    /// Converters to a negative rail, on with their `EN` low: U1 has it on its own ground, so it runs. U2 has it on GND,
    /// 12 V above that, and is off. `RAIL-15` reports U3, whose pin is above its maximum.
    #[test]
    fn a_level_counts_from_the_parts_own_ground() {
        let report = crate::testing::report_with(
            &super::Io3,
            "rail-15_negative_ground",
            &crate::RunOptions::default(),
        );
        let found: Vec<&str> = report
            .candidates
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(found, ["IO-3:part U2"], "{found:?}");
    }
}
