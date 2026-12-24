//! `MEM-1` SD or eMMC CMD or DAT line without a pull-up

use super::{card_parts, line_pulls, sd_pins_of};
use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::interface::{SdPin, sd_pins};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Mem1;

static META: CheckMeta = CheckMeta {
    id: "MEM-1",
    category: "MEM",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[
        Param {
            name: "min_pull_up",
            default: 10_000.0,
            unit: "ohm",
            doc: "lower end of the CMD and DAT pull-up window, inside it",
            choices: &[],
        },
        Param {
            name: "max_pull_up",
            default: 100_000.0,
            unit: "ohm",
            doc: "upper end of the CMD and DAT pull-up window, inside it",
            choices: &[],
        },
    ],
};

/// What is wrong with one CMD or DAT line
struct LineFault {
    what: String,
    /// Its pull-ups outside the window
    pulls: Vec<PartId>,
}

/// The fault of a card's line: a socket's CMD or DAT0-DAT3 pin connected to nothing, no pull-up, or only pull-ups
/// outside the `window` in ohms
fn line_fault(cx: &Ctx, pin: PinId, socket: bool, window: (f64, f64)) -> Option<LineFault> {
    let b = cx.board();
    let (min, max) = window;
    let Some(net) = connected(cx, pin) else {
        let needed = sd_pins(&b.pin(pin).name)
            .iter()
            .any(|f| matches!(f, SdPin::Cmd) || matches!(f, SdPin::Dat(n) if *n < 4));
        return (socket && needed).then(|| LineFault {
            what: "is connected to nothing".to_owned(),
            pulls: Vec::new(),
        });
    };
    let ups = line_pulls(cx, net, true);
    if ups.is_empty() {
        return Some(LineFault {
            what: format!("({}) has no pull-up", b.net(net).name),
            pulls: Vec::new(),
        });
    }
    let outside: Vec<String> = ups
        .iter()
        .filter_map(|u| {
            let v = cx.values().get(u.part).value?;
            (v < min || v > max)
                .then(|| format!("{} {}", b.part(u.part).designator, format_si(v, Unit::Ohm)))
        })
        .collect();
    (outside.len() == ups.len()).then(|| LineFault {
        what: format!(
            "({}) is pulled up by {}, outside {}..{}",
            b.net(net).name,
            and_list(&outside),
            format_si(min, Unit::Ohm),
            format_si(max, Unit::Ohm)
        ),
        pulls: ups.iter().map(|u| u.part).collect(),
    })
}

impl Check for Mem1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// CMD and DAT pins of an SD socket or eMMC (by name) whose line (the net and one series resistor away) has no
    /// pull-up to a rail, or one outside the window. A socket's CMD and DAT0-DAT3 connected to nothing float too;
    /// an eMMC's unused DAT4-DAT7 are left alone. One finding per socket or eMMC, naming its lines.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let (min, max) = (
            cx.param(&META, "min_pull_up"),
            cx.param(&META, "max_pull_up"),
        );
        let mut out = Vec::new();
        for part in card_parts(cx) {
            let socket = cx.classes().get(part).is_connector();
            let lines = sd_pins_of(cx, part, &|f| {
                f.iter().any(|f| matches!(f, SdPin::Cmd | SdPin::Dat(_)))
            });
            let mut faults: Vec<(PinId, Option<NetId>, String)> = Vec::new();
            let mut outside: BTreeSet<PartId> = BTreeSet::new();
            for pin in lines {
                let Some(fault) = line_fault(cx, pin, socket, (min, max)) else {
                    continue;
                };
                outside.extend(fault.pulls);
                let what = format!("{} {}", pin_list(cx, &[pin]), fault.what);
                faults.push((pin, connected(cx, pin), what));
            }
            if faults.is_empty() {
                continue;
            }
            let what: Vec<&str> = faults.iter().map(|(_, _, what)| what.as_str()).collect();
            out.push(
                cx.finding(&META)
                    .part(part)
                    .pins(faults.iter().map(|(pin, _, _)| *pin))
                    .nets(faults.iter().filter_map(|(_, net, _)| *net))
                    .related_parts(outside)
                    .message(format!(
                        "{} {}: open-drain during identification and tri-stated between commands, {}",
                        if socket { "SD socket" } else { "eMMC" },
                        what.join("; "),
                        if faults.len() == 1 { "it floats" } else { "they float" }
                    ))
                    .fact(
                        "window",
                        format!("{}..{}", format_si(min, Unit::Ohm), format_si(max, Unit::Ohm)),
                        cx.param_source(&META, "min_pull_up"),
                    )
                    .fix("10 kΩ (up to 47 kΩ) from CMD and every DAT line to the card's VDD (SD) or VCCQ (eMMC), near the socket")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Mem1));

#[cfg(test)]
mod tests {
    #[test]
    fn lines_without_pull_ups() {
        let found = crate::testing::fingerprints(&super::Mem1, "mem-1_sd_pull_ups");
        // J1: DAT1 without a pull-up, DAT3 with one outside the window, DAT2 connected to nothing
        assert_eq!(
            found,
            [
                "MEM-1:net /EMMC_D0|part U3|pin U3.6",
                "MEM-1:net /SD_D1|net /SD_D3|part J1|pin J1.1|pin J1.2|pin J1.8",
            ],
            "{found:?}"
        );
    }
}
