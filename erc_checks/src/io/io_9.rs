//! `IO-9` Pull on a control input that the ROM bootloader overrides

use crate::boot::boot_6_rom::{RomPort, rom_ports};
use crate::boot::boot_pins::{Level, Tie, level};
use crate::conn::protect::joined;
use crate::meta::*;
use crate::text::{designators, pin_list, time};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::analog::sense_pin;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse, named_pins};
use erc_analysis::value::format_si;
use erc_model::part_data::{Glitch, PinData};
use erc_model::{NetId, PartClass, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Io9;

static META: CheckMeta = CheckMeta {
    id: "IO-9",
    category: "IO",
    severity: Severity::Error,
    tier: Tier::Hard,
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
    overlaps: &["IO-3"],
    params: &[
        Param {
            name: "high_min",
            default: 0.7,
            unit: "",
            doc: "the share of the bootloader's high level that must be left at an input, behind series resistors, for it to read high",
            choices: &[],
        },
        Param {
            name: "series_min",
            default: 330.0,
            unit: "Ω",
            doc: "the series resistance that keeps the current small enough when the bootloader and another output drive one line",
            choices: &[],
        },
        Param {
            name: "glitch_min",
            default: 1e-6,
            unit: "s",
            doc: "the shortest pulse at power-up that is taken to switch a transistor or a part on",
            choices: &[],
        },
    ],
};

impl Check for Io9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The control inputs that a resistor holds low until firmware runs, on the line of a pin that the ROM bootloader
    /// of an MCU drives high while it looks for a host, and the outputs of other parts that drive such a line all the time. Also
    /// those inputs on a pin that its part drives high for a moment at power-up.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for port in rom_ports(cx) {
            for (pin, name) in port.pins.iter().zip(&port.data.pins) {
                if port.data.drives_high.contains(name) && seen.insert(*pin) {
                    let pulled = against_the_pull(cx, &port, *pin);
                    out.extend(pulled.or_else(|| against_an_output(cx, &port, *pin)));
                }
            }
        }
        for (pin, data, glitch) in glitches(cx) {
            if seen.insert(pin) {
                out.extend(pulsed(cx, pin, data, glitch));
            }
        }
        out
    }
}

/// The pins that drive a high pulse long enough to matter while their part powers up
fn glitches<'c>(cx: &'c Ctx) -> Vec<(PinId, &'c PinData, &'c Glitch)> {
    let shortest = cx.param(&META, "glitch_min");
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        if !cx.fitted(*part) {
            continue;
        }
        for data in &entry.data.pins {
            let glitch = data.power_up_glitch.as_ref();
            let Some(glitch) = glitch.filter(|g| g.high && g.seconds >= shortest) else {
                continue;
            };
            let pins = named_pins(cx.view(), *part, &data.names);
            out.extend(pins.into_iter().map(|pin| (pin, data, glitch)));
        }
    }
    out.sort_by_key(|(pin, ..)| *pin);
    out
}

/// The control inputs that a resistor holds low, on a pin that pulses high at power-up
fn pulsed(cx: &Ctx, pin: PinId, data: &PinData, glitch: &Glitch) -> Option<Finding> {
    let b = cx.board();
    let (net, pull, inputs) = held_low(cx, pin)?;
    let who = pin_list(cx, &[pin]);
    Some(
        cx.finding(&META)
            .severity(Severity::Warning)
            .net(net)
            .pin(pin)
            .related_pins(inputs.iter().copied())
            .related_parts(pull.parts.iter().copied())
            .message(format!(
                "{who} drives {} high for about {} while it powers up, against {}: {} switches for that time",
                b.net(net).name,
                time(glitch.seconds),
                designators(cx, pull.parts.iter().copied()),
                pin_list(cx, &inputs),
            ))
            .fact(
                format!("{} at power-up", b.pin_name(pin)),
                format!("high for {}", time(glitch.seconds)),
                Provenance::Datasheet {
                    doc: data.doc.clone(),
                },
            )
            .fix("move the control to a pin without a pulse at power-up, or make its high level the harmless one")
            .build(),
    )
}

fn against_the_pull(cx: &Ctx, port: &RomPort, pin: PinId) -> Option<Finding> {
    let (net, pull, inputs) = held_low(cx, pin)?;
    Some(finding(cx, port, pin, net, &pull, &inputs))
}

/// The net of `pin` when a resistor holds it low, with that resistor and the control inputs of other parts that a high
/// level of the pin reaches all the same
fn held_low(cx: &Ctx, pin: PinId) -> Option<(NetId, Tie, Vec<PinId>)> {
    let net = connected(cx, pin)?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let held = level(cx, net);
    // A divider from a rail is a signal to measure, no default
    if !held.up.is_empty() {
        return None;
    }
    let pull = Level::strongest(&held.down)?;
    let inputs = control_inputs(cx, &held, pin, pull.ohms?);
    let pull = Tie {
        to: pull.to,
        parts: pull.parts.clone(),
        ohms: pull.ohms,
    };
    (!inputs.is_empty()).then_some((net, pull, inputs))
}

/// The outputs of other parts that `pin` fights while the bootloader drives it high
fn against_an_output(cx: &Ctx, port: &RomPort, pin: PinId) -> Option<Finding> {
    let b = cx.board();
    let net = connected(cx, pin)?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let nets = joined(cx, net, cx.param(&META, "series_min"));
    let mut outputs: Vec<PinId> = nets
        .into_keys()
        .flat_map(|net| net_pins(b, net))
        .filter(|p| b.pin(*p).part != port.mcu && always_drives(cx, *p))
        .collect();
    outputs.sort();
    if outputs.is_empty() {
        return None;
    }
    let mcu = designators(cx, [port.mcu]);
    let found = cx
        .finding(&META)
        .net(net)
        .pin(pin)
        .related_pins(outputs.iter().copied())
        .related_parts([port.mcu])
        .message(format!(
            "{} drives {} all the time, and the ROM bootloader of {mcu} drives {} high on {} while it looks for a host: the two fight while the output is low",
            pin_list(cx, &outputs),
            b.net(net).name,
            pin_list(cx, &[pin]),
            port.data.name,
        ))
        .fact(
            format!("{} in the ROM bootloader", b.pin_name(pin)),
            "driven high",
            Provenance::Datasheet {
                doc: port.data.doc.clone(),
            },
        );
    let found = outputs.iter().fold(found, |f, output| {
        match cx.pins().get(*output).and_then(|p| p.drive.as_ref()) {
            Some(drive) => f.fact(
                b.pin_name(*output),
                "push-pull output",
                drive.source.clone(),
            ),
            None => f,
        }
    });
    let fix = format!(
        "a series resistor of at least {}, or the output on a pin that the ROM bootloader leaves alone",
        format_si(cx.param(&META, "series_min"), Unit::Ohm)
    );
    Some(found.fix(fix).build())
}

/// Whether a pin of a logic part or another IC drives its line whenever the board has power: a push-pull output of a
/// part that nothing on the board releases, resets or switches off
pub(super) fn always_drives(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    let is_released =
        |what: PinUse| what.runs_high().is_some() || matches!(what, PinUse::ChipSelect { .. });
    let supply = cx.pins().get(pin).and_then(|p| p.supply.as_ref());
    // Without a source of power on the board nothing is known to switch, so the output is not judged
    let is_switched = supply.is_none_or(|net| {
        !cx.power_states().has_origin(net.value)
            || !cx.power_states().switches(net.value).is_empty()
    });
    cx.fitted(part)
        && class.is_ic()
        && !class.is_programmable()
        && !matches!(class, PartClass::Opamp | PartClass::Comparator)
        && cx.pins().drive(pin) == Some(Drive::PushPull)
        && cx
            .pins()
            .of_part(cx.view(), part, is_released)
            .next()
            .is_none()
        && !is_switched
        && !is_analog(cx, pin)
}

/// Whether a pin is the output of an amplifier, which limits its current and stands a short for a while. An amplifier
/// of a sense resistor is known by its inputs.
fn is_analog(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let mut own = b.part(b.pin(pin).part).pins.iter().map(|p| b.pin(*p));
    cx.pins().what(pin) == Some(PinUse::AnalogOutput)
        || own.any(|p| sense_pin(&p.name, p.etype.get().copied()).is_some())
}

/// The share of the pin's high level at a net `series` ohms away from it. The pull to ground measures `pull` ohms
/// from the pin and `from_net` ohms from the net: only the resistance ahead of it takes a share, none when it sits
/// at the pin.
fn share(pull: f64, from_net: f64, series: f64) -> f64 {
    if pull > 0.0 {
        (pull + from_net - series) / (2.0 * pull)
    } else {
        0.0
    }
}

/// The control inputs of other parts that the high level of `pin` reaches, with `pull` ohms between it and ground
fn control_inputs(cx: &Ctx, held: &Level, pin: PinId, pull: f64) -> Vec<PinId> {
    let b = cx.board();
    let Some(net) = b.pin(pin).net else {
        return Vec::new();
    };
    let high_min = cx.param(&META, "high_min");
    let mut out: Vec<PinId> = joined(cx, net, f64::INFINITY)
        .into_iter()
        .filter(|(n, _)| held.nets.contains(n))
        .filter(|(n, series)| {
            Level::strongest(&level(cx, *n).down)
                .and_then(|tie| tie.ohms)
                .is_some_and(|ohms| share(pull, ohms, *series) >= high_min)
        })
        .flat_map(|(n, _)| net_pins(b, n))
        .filter(|p| b.pin(*p).part != b.pin(pin).part && cx.fitted(b.pin(*p).part))
        .filter(|p| cx.pins().what(*p).is_some_and(is_control))
        .collect();
    out.sort();
    out
}

/// An input that switches or changes something by its level alone
fn is_control(what: PinUse) -> bool {
    what.runs_high().is_some()
        || matches!(
            what,
            PinUse::WriteProtect { .. }
                | PinUse::Hold { .. }
                | PinUse::Mode
                | PinUse::Direction
                | PinUse::Gate
                | PinUse::Base
        )
}

fn finding(
    cx: &Ctx,
    port: &RomPort,
    pin: PinId,
    net: NetId,
    pull: &Tie,
    inputs: &[PinId],
) -> Finding {
    let b = cx.board();
    let who = pin_list(cx, &[pin]);
    let holds = if pull.parts.len() > 1 {
        "hold"
    } else {
        "holds"
    };
    cx.finding(&META)
        .net(net)
        .pin(pin)
        .related_pins(inputs.iter().copied())
        .related_parts(pull.parts.iter().copied())
        .related_parts([port.mcu])
        .message(format!(
            "{} {holds} {} low until firmware runs, but the ROM bootloader of {} drives {who} high on {} while it looks for a host",
            designators(cx, pull.parts.iter().copied()),
            pin_list(cx, inputs),
            designators(cx, [port.mcu]),
            port.data.name,
        ))
        .fact(
            format!("{} in the ROM bootloader", b.pin_name(pin)),
            "driven high",
            Provenance::Datasheet {
                doc: port.data.doc.clone(),
            },
        )
        .fix("move the control to a pin that the ROM bootloader leaves alone, or make its high level the harmless one")
        .build()
}

inventory::submit!(Registered(&Io9));

#[cfg(test)]
mod tests {
    #[test]
    fn controls_on_bootloader_outputs() {
        // PA9 on the select of a switch, PD1 on the gate of a transistor behind 1 kΩ, PA9 of U20 on a gate behind
        // 4.7 kΩ with the pull-down at the pin. Right: PD1 of U20 with 10 kΩ ahead of a 10 kΩ pull-down, PA2 on an enable pulled
        // up, PC10 on a divider from a rail, PA6 on the enable of a part without a pull, PA10 (an input of the
        // bootloader) on a pulled-down enable, PB14 on a pulled-down logic input
        let found = crate::testing::fingerprints(&super::Io9, "io-9_bootloader_outputs");
        assert_eq!(
            found,
            [
                "IO-9:net /GATE_DRV|pin U1.39",
                "IO-9:net /LOAD_ON|pin U20.29",
                "IO-9:net /USB_SEL|pin U1.29"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn controls_on_pins_that_pulse_at_power_up() {
        // GPIO18 of U1 on the gate of Q1, which R1 holds low. Right: GPIO10 on the gate of Q2, whose pulse is low and
        // lasts 5 ns, and GPIO18 of U2 on the gate of the P-channel Q3, which R3 holds high
        let found = crate::testing::fingerprints(&super::Io9, "io-9_power_up_pulse");
        assert_eq!(found, ["IO-9:net /HEATER|pin U1.18"], "{found:?}");
    }

    #[test]
    fn outputs_that_fight_the_bootloader() {
        // U2 drives PA9 all the time, and U3 PA2 behind 47 Ω. Right: U4 behind 1 kΩ on PD1, U5 (with an output enable)
        // on PB14, U6 on PA4, which the bootloader leaves alone
        let found = crate::testing::fingerprints(&super::Io9, "io-9_fought_outputs");
        assert_eq!(
            found,
            ["IO-9:net /FLOW_A|pin U1.29", "IO-9:net /FLOW_B|pin U1.13"],
            "{found:?}"
        );
    }

    #[test]
    fn a_board_without_a_power_source() {
        // No connector or battery brings power onto this sheet; the pull-downs on the two enables still lose
        let found = crate::testing::fingerprints(&super::Io9, "test-6_bring_up_nets");
        assert_eq!(
            found,
            ["IO-9:net /EN_A|pin U1.13", "IO-9:net /EN_B|pin U1.17"],
            "{found:?}"
        );
    }

    #[test]
    fn the_output_of_an_amplifier() {
        // The current-sense amplifier U3 on PA6, an analog signal
        let found = crate::testing::fingerprints(&super::Io9, "bom-16_precision_tolerance");
        assert!(found.is_empty(), "{found:?}");
    }
}
