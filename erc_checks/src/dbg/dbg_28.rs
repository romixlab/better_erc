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
    /// them, on either side of a series resistor; and the reset inputs that the part data wants without a capacitor
    /// straight on the pin
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in programmable(cx) {
            let mut lines = debug_lines(cx, part);
            lines.extend(icsp_lines(cx, part));
            lines.sort();
            lines.dedup();
            for pin in lines {
                out.extend(slow_line(cx, pin));
            }
        }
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
    if !taken_out(cx, &clock, &data) {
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
/// out. The other ports of the part are GPIOs.
fn icsp_lines(cx: &Ctx, part: PartId) -> Vec<PinId> {
    let b = cx.board();
    let mut ports: BTreeMap<String, [Vec<PinId>; 2]> = BTreeMap::new();
    for pin in &b.part(part).pins {
        if let Some((port, side)) = icsp_pin(b.pin(*pin).function_text()) {
            ports.entry(port).or_default()[side].push(*pin);
        }
    }
    ports
        .into_values()
        .filter(|[clock, data]| taken_out(cx, clock, data))
        .flat_map(|sides| sides.concat())
        .collect()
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

/// Whether one connector, or test points, take out both lines
fn taken_out(cx: &Ctx, clock: &[PinId], data: &[PinId]) -> bool {
    let b = cx.board();
    let parts = |pins: &[PinId]| -> BTreeSet<PartId> {
        pins.iter()
            .flat_map(|pin| pin_reach(cx, *pin))
            .map(|reach| b.pin(reach.pin).part)
            .collect()
    };
    let (clock, data) = (parts(clock), parts(data));
    let on_points = |parts: &BTreeSet<PartId>| {
        parts
            .iter()
            .any(|part| !cx.classes().get(*part).is_connector())
    };
    clock.intersection(&data).next().is_some() || (on_points(&clock) && on_points(&data))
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

fn slow_line(cx: &Ctx, pin: PinId) -> Option<Finding> {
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
    let limit = cx.param(&META, "capacitance_max");
    if farads <= limit {
        return None;
    }
    Some(
        cx.finding(&META)
            .pin(pin)
            .related_parts(parts.iter().copied())
            .related_nets(nets)
            .message(format!(
                "{} ({}) on the programming line {}: it rounds the edges of the programmer, which then connects only slowly or not at all",
                designators(cx, parts.iter().copied()),
                format_si(farads, Unit::Farad),
                pin_list(cx, &[pin]),
            ))
            .fact(
                "capacitance a debug line may have",
                format_si(limit, Unit::Farad),
                cx.param_source(&META, "capacitance_max"),
            )
            .input("capacitance", farads)
            .fix("no capacitor on the line: 22 to 100 Ω in series against ringing, an ESD array of a few pF against discharges")
            .build(),
    )
}

/// The reset inputs with a capacitor straight on the pin that the part data wants elsewhere or nowhere
fn slow_resets(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        if !cx.fitted(*part) {
            continue;
        }
        for data in &entry.data.pins {
            let Some(rule) = data.reset_capacitor else {
                continue;
            };
            for pin in named_pins(cx.view(), *part, &data.names) {
                let Some(net) = b.pin(pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
                    continue;
                };
                let (parts, farads) = capacitors(cx, &BTreeSet::from([net]));
                if farads <= cx.param(&META, "capacitance_max") {
                    continue;
                }
                let (severity, wanted, effect, fix) = match rule {
                    ResetCapacitor::BehindResistor => (
                        Severity::Error,
                        "behind a series resistor",
                        "the programmer cannot move the pin fast enough to connect",
                        "470 Ω to 1 kΩ between the pin, with the programming header on its side, and the capacitor with the button or supervisor",
                    ),
                    ResetCapacitor::None => (
                        Severity::Warning,
                        "none",
                        "the edge of the reset becomes slower than the input takes",
                        "no capacitor on the pin: a supervisor or a Schmitt trigger gives a clean edge",
                    ),
                };
                out.push(
                    cx.finding(&META)
                        .pin(pin)
                        .related_parts(parts.iter().copied())
                        .related_nets([net])
                        .severity(severity)
                        .message(format!(
                            "{} ({}) straight on {}: {effect}",
                            designators(cx, parts.iter().copied()),
                            format_si(farads, Unit::Farad),
                            pin_list(cx, &[pin]),
                        ))
                        .fact(
                            "capacitor on the reset pin",
                            format!("{wanted} ({})", data.doc),
                            Provenance::PartDb {
                                file: entry.file.clone(),
                                entry: entry.entry.clone(),
                            },
                        )
                        .input("capacitance", farads)
                        .fix(fix)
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
    use super::icsp_pin;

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
    }
}
