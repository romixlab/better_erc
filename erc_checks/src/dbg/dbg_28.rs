//! `DBG-28` Capacitor on a programming or debug line

use super::debug_pins::{DebugLine, DebugPort};
use super::{pin_reach, programmable};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::ResetCapacitor;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Dbg28;

static META: CheckMeta = CheckMeta {
    id: "DBG-28",
    category: "DBG",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "capacitance_max",
        default: 100e-12,
        unit: "F",
        doc: "the largest capacitance to a supply or ground that a programming or debug line may have in parts",
        choices: &[],
    }],
};

impl Check for Dbg28 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The clock and data lines that a programmer uses on a connector or test points, with the capacitors straight on
    /// them, on either side of a series resistor; and the reset inputs whose capacitor the part data wants behind a
    /// resistor
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        // The parts of a JTAG chain share lines and their capacitors
        let mut slow: BTreeMap<BTreeSet<PartId>, SlowLine> = BTreeMap::new();
        for part in programmable(cx) {
            let mut lines = debug_lines(cx, part);
            lines.extend(icsp_lines(cx, part));
            lines.sort();
            lines.dedup();
            for pin in lines {
                let Some((capacitors, line)) = SlowLine::of(cx, pin) else {
                    continue;
                };
                let found = slow.entry(capacitors).or_default();
                found.pins.extend(line.pins);
                found.nets.extend(line.nets);
                found.farads = line.farads;
            }
        }
        out.extend(slow.iter().map(|(parts, line)| slow_line(cx, parts, line)));
        out.extend(slow_resets(cx));
        out
    }
}

/// The debug pins that a connector or test points take out, clock and data both: TDI and TDO only where one connector
/// carries the whole JTAG port, because they are GPIOs elsewhere
fn debug_lines(cx: &Ctx, part: PartId) -> Vec<PinId> {
    let Some(port) = DebugPort::of(cx, part) else {
        return Vec::new();
    };
    let of = |line: DebugLine| -> Vec<PinId> { port.of_line(line).collect() };
    let (clock, data) = (of(DebugLine::Clock), of(DebugLine::Data));
    if !taken_out(cx, &[&clock, &data]) {
        return Vec::new();
    }
    let mut out = [clock, data].concat();
    if !port.jtag_connectors(cx).is_empty() {
        out.extend(of(DebugLine::Tdi));
        out.extend(of(DebugLine::Tdo));
    }
    out
}

/// The pins of each programming port of a PIC (PGEC1 with PGED1, PGC with PGD) that a connector or test points take
/// out together with the reset input, without which no programmer starts. The other ports of the part are GPIOs.
fn icsp_lines(cx: &Ctx, part: PartId) -> Vec<PinId> {
    let b = cx.board();
    let mut ports: BTreeMap<String, [Vec<PinId>; 2]> = BTreeMap::new();
    let mut resets = Vec::new();
    for pin in &b.part(part).pins {
        if is_icsp_reset(b.pin(*pin).function_text()) {
            resets.push(*pin);
        }
        if let Some((port, side)) = icsp_pin(b.pin(*pin).function_text()) {
            ports.entry(port).or_default()[side].push(*pin);
        }
    }
    ports
        .into_values()
        .filter(|[clock, data]| taken_out(cx, &[clock, data, &resets]))
        .flat_map(|sides| sides.concat())
        .collect()
}

/// Whether a pin name states the reset input of a PIC, which takes the programmer's voltage too: `~{MCLR}/VPP/RE3`
fn is_icsp_reset(name: &str) -> bool {
    name.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| matches!(word, "MCLR" | "VPP"))
}

/// The programming port a pin name states, by its number, and whether the pin is its clock (0) or data (1)
fn icsp_pin(name: &str) -> Option<(String, usize)> {
    name.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|word| {
            let names = [
                ("PGEC", 0),
                ("PGED", 1),
                ("PGC", 0),
                ("PGD", 1),
                ("ICSPCLK", 0),
                ("ICSPDAT", 1),
            ];
            names.into_iter().find_map(|(stem, side)| {
                let number = word.strip_prefix(stem)?;
                let is_number = number.chars().all(|c| c.is_ascii_digit());
                is_number.then(|| (number.to_owned(), side))
            })
        })
}

/// Whether one connector, or test points, take out all of these lines, each given by its pins
fn taken_out(cx: &Ctx, lines: &[&[PinId]]) -> bool {
    let b = cx.board();
    let parts: Vec<BTreeSet<PartId>> = lines
        .iter()
        .map(|pins| {
            pins.iter()
                .flat_map(|pin| pin_reach(cx, *pin))
                .map(|reach| b.pin(reach.pin).part)
                .collect()
        })
        .collect();
    let Some((first, others)) = parts.split_first() else {
        return false;
    };
    let on_points = |parts: &BTreeSet<PartId>| {
        parts
            .iter()
            .any(|part| !cx.classes().get(*part).is_connector())
    };
    first
        .iter()
        .any(|part| others.iter().all(|line| line.contains(part)))
        || parts.iter().all(on_points)
}

/// The capacitors from any of `nets` to a supply or ground, with the sum of their values. One whose value does not read
/// is left out.
fn capacitors(cx: &Ctx, nets: &BTreeSet<NetId>) -> (BTreeSet<PartId>, f64) {
    let mut parts = BTreeSet::new();
    let mut farads = 0.0;
    for net in nets {
        for edge in cx.conduction().edges_at(*net) {
            if let Element::Capacitor(Some(value)) = edge.element
                && cx.power().is_power_net(edge.far(*net))
                && parts.insert(edge.part)
            {
                farads += value;
            }
        }
    }
    (parts, farads)
}

/// A line with too much capacitance
#[derive(Default)]
struct SlowLine {
    pins: BTreeSet<PinId>,
    nets: BTreeSet<NetId>,
    farads: f64,
}

impl SlowLine {
    /// The line at a debug pin, with its capacitors; `None` where they are small enough
    fn of(cx: &Ctx, pin: PinId) -> Option<(BTreeSet<PartId>, SlowLine)> {
        let b = cx.board();
        let own = b.pin(pin).net?;
        if cx.power().is_power_net(own) {
            return None;
        }
        let nets: BTreeSet<NetId> = pin_reach(cx, pin)
            .into_iter()
            .filter_map(|reach| b.pin(reach.pin).net)
            .chain([own])
            .collect();
        let (parts, farads) = capacitors(cx, &nets);
        let line = SlowLine {
            pins: BTreeSet::from([pin]),
            nets,
            farads,
        };
        (farads > cx.param(&META, "capacitance_max")).then_some((parts, line))
    }
}

fn slow_line(cx: &Ctx, parts: &BTreeSet<PartId>, line: &SlowLine) -> Finding {
    let pins: Vec<PinId> = line.pins.iter().copied().collect();
    let limit = cx.param(&META, "capacitance_max");
    cx.finding(&META)
        .pins(pins.iter().copied())
        .related_parts(parts.iter().copied())
        .related_nets(line.nets.iter().copied())
        .message(format!(
            "{} ({}) on the programming line {}: it rounds the edges of the programmer, which then connects only slowly or not at all",
            designators(cx, parts.iter().copied()),
            format_si(line.farads, Unit::Farad),
            pin_list(cx, &pins),
        ))
        .fact(
            "capacitance a debug line may have",
            format_si(limit, Unit::Farad),
            cx.param_source(&META, "capacitance_max"),
        )
        .input("capacitance", line.farads)
        .fix("no capacitor on the line: 22 to 100 Ω in series against ringing, an ESD array of a few pF against discharges")
        .build()
}

/// The reset inputs with a capacitor straight on the pin that the part data wants behind a resistor
fn slow_resets(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        if !cx.fitted(*part) {
            continue;
        }
        for data in &entry.data.pins {
            if data.reset_capacitor != Some(ResetCapacitor::BehindResistor) {
                continue;
            }
            for pin in named_pins(cx.view(), *part, &data.names) {
                let Some(net) = b.pin(pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
                    continue;
                };
                let (parts, farads) = capacitors(cx, &BTreeSet::from([net]));
                if farads <= cx.param(&META, "capacitance_max") {
                    continue;
                }
                out.push(
                    cx.finding(&META)
                        .pin(pin)
                        .related_parts(parts.iter().copied())
                        .related_nets([net])
                        .severity(Severity::Error)
                        .message(format!(
                            "{} ({}) straight on {}: the programmer cannot move the pin fast enough to connect",
                            designators(cx, parts.iter().copied()),
                            format_si(farads, Unit::Farad),
                            pin_list(cx, &[pin]),
                        ))
                        .fact(
                            "capacitor on the reset pin",
                            format!("behind a series resistor ({})", data.doc),
                            Provenance::PartDb {
                                file: entry.file.clone(),
                                entry: entry.entry.clone(),
                            },
                        )
                        .input("capacitance", farads)
                        .fix("470 Ω to 1 kΩ between the pin, with the programming header on its side, and the capacitor with the button or supervisor")
                        .build(),
                );
            }
        }
    }
    out
}

inventory::submit!(Registered(&Dbg28));

#[cfg(test)]
mod tests {
    use super::{icsp_pin, is_icsp_reset};

    #[test]
    fn slow_debug_lines() {
        // C1 is on SWCLK of U1, C3 on PGED1 of U3 behind its series resistor, and C5 straight on MCLR of U3. Right: 22 pF
        // on SWDIO of U1, C6 on PGEC2 of U3, which no programmer uses, and U4 with the capacitor of MCLR behind 470 Ω
        let found = crate::testing::fingerprints(&super::Dbg28, "dbg-28_debug_line_capacitors");
        assert_eq!(
            found,
            ["DBG-28:pin U1.4", "DBG-28:pin U3.3", "DBG-28:pin U3.5"],
            "{found:?}"
        );
    }

    #[test]
    fn one_capacitor_on_a_chain() {
        // C1 is on TCK of U1 and U2. Right: C2 and C3 on PGED1 and PGEC1 of U8, which a sensor connector takes out
        // without MCLR; the programmer is on PGED2 and PGEC2
        let found = crate::testing::fingerprints(&super::Dbg28, "dbg-28_shared_debug_lines");
        assert_eq!(found, ["DBG-28:pin U1.3|pin U2.3"], "{found:?}");
    }

    #[test]
    fn reset_inputs_that_no_programmer_moves() {
        // The capacitor on MCU_PORz of U1 makes the edge of a reset too slow, which IO-19 reports
        let found = crate::testing::fingerprints(&super::Dbg28, "io-19_reset_limit");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn programming_pins_of_a_pic() {
        for (name, port) in [
            ("PGEC1/AN2/RB0", Some(("1".to_owned(), 0))),
            ("RB7/PGD", Some((String::new(), 1))),
            ("RA1/ICSPCLK", Some((String::new(), 0))),
            ("PGOOD", None),
            ("PGDN", None),
        ] {
            assert_eq!(icsp_pin(name), port, "{name}");
        }
        assert!(is_icsp_reset("~{MCLR}/VPP/RE3"));
        assert!(!is_icsp_reset("RE3"));
    }
}
