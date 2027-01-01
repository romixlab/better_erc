//! `MEM-13` Strobe or loopback line of an octal flash not wired

use super::flash_pins::{FlashPins, OCTAL_LINES};
use super::line_nets;
use crate::meta::*;
use crate::mux::mux_pins::functions;
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::FlashPortLine;
use erc_model::{PartClass, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Mem13;

static META: CheckMeta = CheckMeta {
    id: "MEM-13",
    category: "MEM",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
    ],
    overlaps: &[],
    params: &[],
};

/// Data lines from which on a flash is read fast enough for a loopback clock to matter: quad and octal
const LOOPBACK_LINES_MIN: usize = 4;

/// The peripherals of a microcontroller that read a flash with a strobe
const PORTS: [&str; 3] = ["OCTOSPI", "XSPI", "HSPI"];

impl Check for Mem13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The flash memories whose clock comes from an MCU, SoC or FPGA: one with all eight data lines wired and a strobe
    /// output that leads nowhere, or to a pin that is not the strobe of the port; and, as a candidate, one without a
    /// strobe at a port whose loopback clock is not wired to its strobe input
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter_map(|part| FlashPins::of(cx, part))
            .filter_map(|flash| {
                let host = host_of(cx, flash.clock)?;
                match flash.strobe {
                    Some(strobe) if flash.wired_lines(cx) == OCTAL_LINES => {
                        judge_strobe(cx, &flash, strobe, host)
                    }
                    None if flash.wired_lines(cx) >= LOOPBACK_LINES_MIN => {
                        judge_loopback(cx, &flash, host)
                    }
                    _ => None,
                }
            })
            .collect()
    }
}

/// The pins on a signal line, a series part away included; empty for an open pin and one on a supply
fn on_line(cx: &Ctx, pin: PinId) -> BTreeSet<PinId> {
    let b = cx.board();
    connected(cx, pin)
        .filter(|net| !cx.power().is_power_net(*net))
        .map(|net| line_nets(cx, net))
        .unwrap_or_default()
        .into_iter()
        .flat_map(|net| net_pins(b, net))
        .filter(|other| *other != pin && cx.fitted(b.pin(*other).part))
        .collect()
}

/// The pin of an MCU, SoC or FPGA on the line of a flash's pin
fn host_of(cx: &Ctx, pin: PinId) -> Option<PinId> {
    on_line(cx, pin).into_iter().find(|other| {
        cx.classes()
            .get(cx.board().pin(*other).part)
            .is_programmable()
    })
}

/// A line of the flash port that the part data gives for the host's clock pin
struct PortLine {
    pin: PinId,
    doc: String,
    source: Provenance,
}

/// The pin for `line` of the port whose clock is the pin `clock`
fn port_line(cx: &Ctx, clock: PinId, line: FlashPortLine) -> Option<PortLine> {
    let part = cx.board().pin(clock).part;
    let entry = cx.part_data().get(part)?;
    let of_line = |line: FlashPortLine| {
        entry.data.pins.iter().filter_map(move |data| {
            let port = data.flash_port.as_ref().filter(|port| port.line == line)?;
            Some((data, port))
        })
    };
    let (_, port) = of_line(FlashPortLine::Clock)
        .find(|(data, _)| named_pins(cx.view(), part, &data.names).contains(&clock))?;
    let (data, _) = of_line(line).find(|(_, other)| other.port == port.port)?;
    let [pin] = named_pins(cx.view(), part, &data.names)[..] else {
        return None;
    };
    Some(PortLine {
        pin,
        doc: data.doc.clone(),
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

/// Whether the vendor data gives the pin a strobe of a flash port; `None` for a pin without vendor data
fn is_strobe(cx: &Ctx, pin: PinId) -> Option<bool> {
    Some(functions(cx, pin)?.iter().any(|f| {
        PORTS.iter().any(|port| f.peripheral.starts_with(port)) && f.signal.contains("DQS")
    }))
}

fn judge_strobe(cx: &Ctx, flash: &FlashPins, strobe: PinId, host: PinId) -> Option<Finding> {
    let b = cx.board();
    if b.pin(strobe)
        .net
        .is_some_and(|net| cx.power().is_power_net(net))
    {
        return None;
    }
    let wanted = port_line(cx, host, FlashPortLine::Strobe);
    let line = on_line(cx, strobe);
    let active: Vec<PinId> = line
        .iter()
        .copied()
        .filter(|pin| {
            let class = cx.classes().get(b.pin(*pin).part);
            !(class.is_resistor() || class.is_capacitor() || class == PartClass::TestPoint)
        })
        .collect();
    let mut involved = vec![flash.clock, host];
    involved.extend(wanted.as_ref().map(|wanted| wanted.pin));
    let how = if active.is_empty() {
        "leads nowhere".to_owned()
    } else {
        let at_host = *active
            .iter()
            .find(|pin| b.pin(**pin).part == b.pin(host).part)?;
        let right = match &wanted {
            Some(wanted) => active.contains(&wanted.pin),
            None => is_strobe(cx, at_host)?,
        };
        if right {
            return None;
        }
        involved.push(at_host);
        format!(
            "leads to {}, which is no strobe input of a flash port",
            pin_list(cx, &[at_host])
        )
    };
    let input = wanted
        .as_ref()
        .map(|wanted| format!(" ({})", pin_list(cx, &[wanted.pin])))
        .unwrap_or_default();
    let mut finding = cx
        .finding(&META)
        .pin(strobe)
        .related_parts([flash.part])
        .related_pins(involved)
        .message(format!(
            "the data strobe {} {how}: without it at the controller the octal flash is read only at a low clock, and not at the double data rate",
            pin_list(cx, &[strobe]),
        ))
        .fix(format!(
            "the strobe of the flash to the strobe input{input} of the flash port that drives {}",
            pin_list(cx, &[flash.clock])
        ));
    if let Some(wanted) = wanted {
        finding = finding.fact(
            format!("{} is the strobe input", b.pin_name(wanted.pin)),
            wanted.doc,
            wanted.source,
        );
    }
    Some(finding.build())
}

fn judge_loopback(cx: &Ctx, flash: &FlashPins, host: PinId) -> Option<Finding> {
    let b = cx.board();
    let clock = port_line(cx, host, FlashPortLine::LoopbackClock)?;
    let strobe = port_line(cx, host, FlashPortLine::Strobe)?;
    if on_line(cx, clock.pin).contains(&strobe.pin) {
        return None;
    }
    Some(
        cx.finding(&META)
            .part(flash.part)
            .pins([clock.pin, strobe.pin])
            .related_pins([host])
            .candidate()
            .message(format!(
                "{} has no data strobe, and the loopback clock {} is not wired to {}: at a high clock the controller needs one of the two to sample the data at the right time",
                b.part(flash.part).designator,
                pin_list(cx, &[clock.pin]),
                pin_list(cx, &[strobe.pin]),
            ))
            .fact(
                format!("{} is the loopback clock", b.pin_name(clock.pin)),
                clock.doc,
                clock.source,
            )
            .fix(format!(
                "{} to {} over a 0 Ω resistor, as long as the way to the flash and back, if the clock needs it",
                pin_list(cx, &[clock.pin]),
                pin_list(cx, &[strobe.pin]),
            ))
            .build(),
    )
}

inventory::submit!(Registered(&Mem13));

#[cfg(test)]
mod tests {
    #[test]
    fn strobe_and_loopback_lines() {
        // DQS of U2 is open, that of U4 on a GPIO. U8 has no strobe, and OSPI0_LBCLKO of U7 is open: a candidate.
        // Right: U6 with DQS on OSPI0_DQS, and U10 without a strobe, where the loopback clock is wired over R2
        let schematic = "mem-13_octal_flash_strobe";
        let found = crate::testing::fingerprints(&super::Mem13, schematic);
        assert_eq!(
            found,
            [
                "MEM-13:part U8|pin U7.13|pin U7.14",
                "MEM-13:pin U2.C3",
                "MEM-13:pin U4.C3",
            ],
            "{found:?}"
        );
        let opts = crate::testing::with_project(schematic);
        let report = crate::testing::report_with(&super::Mem13, schematic, &opts);
        assert_eq!((report.findings.len(), report.candidates.len()), (2, 1));
    }
}
