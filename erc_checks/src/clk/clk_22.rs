//! `CLK-22` Spread-spectrum clock into a part that forbids it

use crate::boot::boot_pins::level;
use crate::meta::*;
use crate::rate::rate_11_supply::database;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::{PartEntry, PinData, SpreadSetting, SpreadSpectrum, StrapLevel};
use erc_model::{PartId, PinId};
use std::collections::BTreeSet;

pub struct Clk22;

static META: CheckMeta = CheckMeta {
    id: "CLK-22",
    category: "CLK",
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

/// Most series parts between the source and the input: a resistor and a coupling capacitor
const PARTS_MAX: usize = 2;

/// Whether a source spreads its clock
enum Spread {
    /// With what makes it so
    On(String),
    Off,
    /// Firmware or a level that the schematic does not give decides
    Open(String),
}

impl Check for Clk22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The clock inputs whose maker forbids spread spectrum, on an output of a source that spreads its clock. A source
    /// that registers or an open level decide is a candidate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            if !cx.fitted(*part) {
                continue;
            }
            for data in entry
                .data
                .pins
                .iter()
                .filter(|data| data.spread_clock == Some(false))
            {
                for pin in named_pins(cx.view(), *part, &data.names) {
                    out.extend(judge(cx, pin, entry, data));
                }
            }
        }
        out
    }
}

fn judge(cx: &Ctx, input: PinId, entry: &PartEntry, data: &PinData) -> Vec<Finding> {
    let b = cx.board();
    let Some(net) = b.pin(input).net.filter(|n| !cx.power().is_power_net(*n)) else {
        return Vec::new();
    };
    let limits = Limits {
        parts_max: PARTS_MAX,
        stop_at_power: true,
    };
    let pins: BTreeSet<PinId> = cx
        .conduction()
        .reach(cx.power(), net, Mode::Ac, limits)
        .into_iter()
        .map(|path| path.end)
        .filter(|n| !cx.power().is_power_net(*n))
        .chain([net])
        .flat_map(|n| net_pins(b, n))
        .collect();
    pins.into_iter()
        .filter_map(|output| {
            let (source, spread) = source(cx, output)?;
            let (why, is_sure) = match spread_of(cx, b.pin(output).part, spread) {
                Spread::On(why) => (why, true),
                Spread::Open(why) => (why, false),
                Spread::Off => return None,
            };
            let f = cx
                .finding(&META)
                .pin(input)
                .related_pins([output])
                .related_pins(setting_pins(cx, b.pin(output).part, spread))
                .message(format!(
                    "{} takes its clock from {}, {}, but its maker allows no spread spectrum on this input",
                    pin_list(cx, &[input]),
                    pin_list(cx, &[output]),
                    if is_sure {
                        format!("which spreads it: {why}")
                    } else {
                        format!("which can spread it: {why}")
                    }
                ))
                .fact(
                    format!("spread spectrum at {}", b.pin_name(input)),
                    format!("not allowed ({})", data.doc),
                    database(entry),
                )
                .fact(
                    format!("spread spectrum of {}", b.part(b.pin(output).part).designator),
                    format!("{why} ({})", spread.doc),
                    database(source),
                );
            Some(if is_sure {
                f.fix("a source without spread spectrum, or turn it off").build()
            } else {
                f.fix("make sure that the spread spectrum is off in the delivered setting")
                    .candidate()
                    .build()
            })
        })
        .collect()
}

/// The entry and the spread spectrum of the part that `output` is a clock output of
fn source<'c>(cx: &'c Ctx<'_>, output: PinId) -> Option<(&'c PartEntry, &'c SpreadSpectrum)> {
    let part = cx.board().pin(output).part;
    if !cx.fitted(part) {
        return None;
    }
    let entry = cx.part_data().get(part)?;
    let spread = entry.data.spread_spectrum.as_ref()?;
    spread
        .outputs
        .iter()
        .any(|name| named_pins(cx.view(), part, std::slice::from_ref(name)).contains(&output))
        .then_some((entry, spread))
}

/// The pins that turn the spread spectrum on and off
fn setting_pins(cx: &Ctx, part: PartId, spread: &SpreadSpectrum) -> Vec<PinId> {
    let SpreadSetting::Pins { names, .. } = &spread.setting else {
        return Vec::new();
    };
    names
        .iter()
        .flat_map(|name| named_pins(cx.view(), part, std::slice::from_ref(name)))
        .collect()
}

fn spread_of(cx: &Ctx, part: PartId, spread: &SpreadSpectrum) -> Spread {
    match &spread.setting {
        SpreadSetting::Always => Spread::On("this order code always does".to_owned()),
        SpreadSetting::Programmed => {
            Spread::Open("its registers or its memory decide".to_owned())
        }
        SpreadSetting::Pins { names, on, open } => {
            let found: Vec<Option<(PinId, Option<StrapLevel>)>> = names
                .iter()
                .map(|name| {
                    let pins = named_pins(cx.view(), part, std::slice::from_ref(name));
                    let pin = *pins.first()?;
                    Some((pin, reads(cx, pin, *open)))
                })
                .collect();
            // Not every pin of the setting is on the symbol
            let Some(found) = found.into_iter().collect::<Option<Vec<_>>>() else {
                return Spread::Open(format!("the levels of {} decide", names.join(" and ")));
            };
            let pins: Vec<PinId> = found.iter().map(|(pin, _)| *pin).collect();
            let fits = |levels: &Vec<StrapLevel>| {
                levels
                    .iter()
                    .zip(&found)
                    .all(|(level, (_, read))| read.is_none_or(|read| read == *level))
            };
            if !on.iter().any(fits) {
                Spread::Off
            } else if found.iter().all(|(_, read)| read.is_some()) {
                let levels: Vec<String> = found
                    .iter()
                    .filter_map(|(pin, read)| {
                        Some(format!("{} is {}", pin_list(cx, &[*pin]), (*read)?.name()))
                    })
                    .collect();
                Spread::On(crate::text::and_list(&levels))
            } else {
                Spread::Open(format!("the level of {} decides", pin_list(cx, &pins)))
            }
        }
    }
}

/// The level a setting pin reads without firmware: its tie or pull, or what an open pin reads as. `None` when another
/// part may drive it, or when resistors pull both ways.
fn reads(cx: &Ctx, pin: PinId, open: Option<StrapLevel>) -> Option<StrapLevel> {
    let Some(net) = cx.board().pin(pin).net else {
        return open;
    };
    let level = level(cx, net);
    let tied = level
        .up
        .iter()
        .chain(&level.down)
        .any(|tie| tie.parts.is_empty());
    if !tied && level.may_be_held(cx, pin) {
        return None;
    }
    match (level.up.is_empty(), level.down.is_empty()) {
        (true, true) => open,
        (false, true) => Some(StrapLevel::High),
        (true, false) => Some(StrapLevel::Low),
        (false, false) => None,
    }
}

inventory::submit!(Registered(&Clk22));

#[cfg(test)]
mod tests {
    #[test]
    fn spread_clocks_into_a_processor() {
        // X1 always spreads its clock, X2 does with its pin 1 pulled high, U4 is programmable and so a candidate. X6
        // has its pin 1 driven by U7, a candidate too. Right: X3 with pin 1 on ground, X5 without spread spectrum
        let found = crate::testing::fingerprints(&super::Clk22, "clk-22_spread_spectrum");
        assert_eq!(
            found,
            [
                "CLK-22:pin U1.1",
                "CLK-22:pin U2.1",
                "CLK-22:pin U5.1",
                "CLK-22:pin U8.1",
            ],
            "{found:?}"
        );
    }
}
