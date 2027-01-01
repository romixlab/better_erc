//! `CLK-10` Crystal frequency outside the oscillator's range

use super::clk_parts::{Crystal, Stated, crystals, frequency};
use crate::meta::*;
use crate::rate::rate_11_supply::database;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::value::format_si;
use erc_model::part_data::{FunctionClock, PartEntry};
use erc_model::{PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Clk10;

static META: CheckMeta = CheckMeta {
    id: "CLK-10",
    category: "CLK",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// A fraction of the limit that is rounding, not a frequency outside the range
const ROUNDING: f64 = 1e-6;

/// How far apart, as a fraction, two frequencies may be and still be the same nominal one
const SAME: f64 = 1e-3;

/// Marks of a second, 32 kHz oscillator's pins: the range in the part data is the main oscillator's
const LOW_SPEED: &[&str] = &[
    "OSC32", "XTAL32", "XIN32", "XOUT32", "X32", "32K", "LFX", "LSE", "RTC", "XL1", "XL2",
];

impl Check for Clk10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A crystal on the oscillator pins of a part whose data gives the crystal frequencies it takes, at a
    /// frequency outside them. The pins of a second, 32 kHz oscillator are left out.
    /// Inside them, a function in use that works with fewer frequencies, such as USB, is a warning.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        crystals(cx)
            .iter()
            .flat_map(|crystal| judge(cx, crystal))
            .collect()
    }
}

fn judge(cx: &Ctx, crystal: &Crystal) -> Vec<Finding> {
    let b = cx.board();
    let Some(frequency) = frequency(cx, crystal.part) else {
        return Vec::new();
    };
    let mut oscillators: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for pin in crystal.nets.iter().flat_map(|n| net_pins(b, *n)) {
        let what = cx.pins().what(pin);
        if matches!(what, Some(PinUse::CrystalIn | PinUse::CrystalOut)) {
            oscillators.entry(b.pin(pin).part).or_default().push(pin);
        }
    }
    let mut out = Vec::new();
    for (part, pins) in oscillators {
        if pins.iter().any(|p| low_speed(cx, *p)) {
            continue;
        }
        let Some(entry) = cx.part_data().get(part) else {
            continue;
        };
        out.extend(missed_functions(cx, crystal.part, &frequency, &pins, entry));
        let Some(range) = entry.data.figures.get("frequency_in") else {
            continue;
        };
        let limit = match (range.min, range.max) {
            (Some(min), Some(max)) if min == max && !is_same(frequency.value, min) => {
                format!("{} only", hertz(min))
            }
            (Some(min), _) if frequency.value < min * (1.0 - ROUNDING) => {
                format!("at least {}", hertz(min))
            }
            (_, Some(max)) if frequency.value > max * (1.0 + ROUNDING) => {
                format!("at most {}", hertz(max))
            }
            _ => continue,
        };
        let crystal_name = &b.part(crystal.part).designator;
        let name = &b.part(part).designator;
        out.push(
            cx.finding(&META)
                .parts([crystal.part, part])
                .related_pins(pins.iter().copied())
                .message(format!(
                    "crystal {crystal_name} is {}, but the oscillator of {name} at {} takes {limit}: it may never start",
                    hertz(frequency.value),
                    pin_list(cx, &pins)
                ))
                .fact(
                    format!("{crystal_name} frequency"),
                    hertz(frequency.value),
                    frequency.source.clone(),
                )
                .fact(
                    format!("{name} crystal frequency"),
                    format!("{limit} ({})", range.doc),
                    Provenance::PartDb {
                        file: entry.file.clone(),
                        entry: entry.entry.clone(),
                    },
                )
                .input("frequency", frequency.value)
                .input("limit", &limit)
                .fix("a crystal inside the range; make an odd frequency with the PLL")
                .build(),
        );
    }
    out
}

fn hertz(value: f64) -> String {
    format_si(value, Unit::Hertz)
}

fn is_same(one: f64, other: f64) -> bool {
    (one - other).abs() <= other * SAME
}

/// The functions in use on the oscillator's part that do not work at the crystal's frequency, one finding each. A
/// frequency outside the oscillator's whole range is the other finding.
fn missed_functions(
    cx: &Ctx,
    crystal: PartId,
    frequency: &Stated,
    pins: &[PinId],
    entry: &PartEntry,
) -> Vec<Finding> {
    let b = cx.board();
    let Some(part) = pins.first().map(|pin| b.pin(*pin).part) else {
        return Vec::new();
    };
    let takes = entry.data.figures.get("frequency_in").is_none_or(|range| {
        range
            .min
            .is_none_or(|min| frequency.value >= min * (1.0 - ROUNDING))
            && range
                .max
                .is_none_or(|max| frequency.value <= max * (1.0 + ROUNDING))
    });
    if !takes {
        return Vec::new();
    }
    let is_used = |clock: &FunctionClock| {
        clock.pins.is_empty()
            || named_pins(cx.view(), part, &clock.pins)
                .into_iter()
                .filter_map(|pin| b.pin(pin).net)
                .any(|net| net_degree(b, net) > 1 && !cx.power().is_power_net(net))
    };
    let crystal_name = &b.part(crystal).designator;
    let name = &b.part(part).designator;
    entry
        .data
        .function_clocks
        .iter()
        .filter(|clock| {
            !clock
                .frequencies
                .iter()
                .any(|f| is_same(frequency.value, *f))
        })
        .filter(|clock| is_used(clock))
        .map(|clock| {
            let wanted: Vec<String> = clock.frequencies.iter().map(|f| hertz(*f)).collect();
            let wanted = wanted.join(" or ");
            cx.finding(&META)
                .parts([crystal, part])
                .related_pins(pins.iter().copied())
                .key(&clock.function)
                .severity(Severity::Warning)
                .message(format!(
                    "crystal {crystal_name} is {}, but {name} needs {wanted} for {}",
                    hertz(frequency.value),
                    clock.function
                ))
                .fact(
                    format!("{crystal_name} frequency"),
                    hertz(frequency.value),
                    frequency.source.clone(),
                )
                .fact(
                    format!("{name} crystal for {}", clock.function),
                    format!("{wanted} ({})", clock.doc),
                    database(entry),
                )
                .input("frequency", frequency.value)
                .input("wanted", &wanted)
                .fix(format!("a crystal of {wanted}"))
                .build()
        })
        .collect()
}

/// Whether a name has the mark of a 32 kHz oscillator. `XTAL32M` and `XOSC32M` are 32 MHz ones.
fn is_low_speed_name(name: &str) -> bool {
    let name = name.to_uppercase();
    LOW_SPEED.iter().any(|mark| {
        name.match_indices(mark)
            .any(|(at, _)| !name[at + mark.len()..].starts_with('M'))
    })
}

/// Whether a pin is a second, 32 kHz oscillator's, by its name or the vendor's names of its signals
pub(super) fn low_speed(cx: &Ctx, pin: PinId) -> bool {
    is_low_speed_name(cx.board().pin(pin).function_text())
        || cx
            .mcu_pins()
            .pins
            .get(&pin)
            .is_some_and(|m| m.signals.iter().any(|s| is_low_speed_name(&s.signal)))
}

inventory::submit!(Registered(&Clk10));

#[cfg(test)]
mod tests {
    use super::is_low_speed_name;

    #[test]
    fn low_speed_names() {
        for name in [
            "PC14-OSC32_IN",
            "XTAL_32K_P",
            "XTAL32K_N",
            "XIN32",
            "LFXTAL_P",
        ] {
            assert!(is_low_speed_name(name), "{name}");
        }
        for name in ["XTAL32M_P", "XOSC32M_Q1", "XIN", "OSC_IN"] {
            assert!(!is_low_speed_name(name), "{name}");
        }
    }

    #[test]
    fn frequencies_out_of_range() {
        // Y1 54 MHz and Y3 32.768 kHz on an oscillator for 1 to 15 MHz. Right or not judged: Y2 (12 MHz), Y4 (on the
        // 32 kHz oscillator), Y5 (no data for its MCU)
        let found = crate::testing::fingerprints(&super::Clk10, "clk-10_crystal_frequency");
        assert_eq!(
            found,
            ["CLK-10:part U1|part Y1", "CLK-10:part U3|part Y3"],
            "{found:?}"
        );
    }

    #[test]
    fn frequencies_that_a_function_needs() {
        // Y1 20 MHz with USB in use, Y2 26 MHz for a radio that takes 40 MHz, Y3 24 MHz on an oscillator for 25 MHz
        // alone, Y4 10 MHz with the USB bootloader's lines in use. Right: Y5 20 MHz with USB unused, Y6 16 MHz with USB
        let found = crate::testing::fingerprints(&super::Clk10, "clk-10_function_clocks");
        assert_eq!(
            found,
            [
                "CLK-10:part U1|part Y1",
                "CLK-10:part U2|part Y2",
                "CLK-10:part U3|part Y3",
                "CLK-10:part U4|part Y4",
            ],
            "{found:?}"
        );
    }
}
