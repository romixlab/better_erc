//! `SER-21` USB-UART bridge RTS/DTR drives reset directly, or is unused

use super::ser_21_circuit::{Bridge, connected_ends as ends, is_boot, is_reset, miswired};
use crate::boot::boot_6_rom::{RomPort, rom_ports};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_model::{PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser21;

pub(super) static META: CheckMeta = CheckMeta {
    id: "SER-21",
    category: "SER",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Words of a note on a sheet that says how the board gets into its bootloader
const NOTED: [&str; 4] = ["RTS", "DTR", "BOOTLOADER", "AUTO-PROGRAM"];

impl Check for Ser21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Three cases on a USB-UART bridge. RTS or DTR sets an MCU's reset through nothing but resistors and diodes: a
    /// host that opens the port holds the MCU in reset. The transistors between them cannot do their work. And a bridge on
    /// the UART of an MCU's ROM bootloader with RTS and DTR open, on a design whose sheets say nothing of it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ports = rom_ports(cx);
        let mut out = Vec::new();
        for bridge in cx
            .view()
            .fitted_components()
            .flat_map(|part| Bridge::all(cx, part))
        {
            let holds = resets(cx, &bridge);
            if holds.is_empty() {
                out.extend(miswired(cx, &bridge));
                out.extend(left_open(cx, &bridge, &ports));
            } else {
                out.extend(
                    holds
                        .into_iter()
                        .map(|(mcu, pairs)| held_finding(cx, &bridge, mcu, &pairs)),
                );
            }
        }
        out
    }
}

/// The pins of an MCU that RTS and DTR set, each after the bridge's pin
type Pairs = Vec<(PinId, PinId)>;

/// The MCUs whose reset RTS or DTR sets, with those pins, and their boot pins set in the same way. A capacitor in
/// between only gives a pulse, and transistors are how a pair of them stays off with both lines asserted.
fn resets(cx: &Ctx, bridge: &Bridge) -> BTreeMap<PartId, Pairs> {
    let b = cx.board();
    let mut out: BTreeMap<PartId, Pairs> = BTreeMap::new();
    for modem in bridge.modem() {
        for pin in ends(cx, *modem, Mode::Dc) {
            let mcu = b.pin(pin).part;
            if cx.classes().get(mcu).is_programmable() && (is_reset(cx, pin) || is_boot(cx, pin)) {
                out.entry(mcu).or_default().push((*modem, pin));
            }
        }
    }
    out.retain(|_, pairs| pairs.iter().any(|(_, pin)| is_reset(cx, *pin)));
    out
}

fn held_finding(cx: &Ctx, bridge: &Bridge, mcu: PartId, pairs: &[(PinId, PinId)]) -> Finding {
    let who = designators(cx, [mcu]);
    let of = |wanted: &dyn Fn(PinId) -> bool| -> (Vec<PinId>, Vec<PinId>) {
        pairs
            .iter()
            .filter(|(_, pin)| wanted(*pin))
            .copied()
            .unzip()
    };
    let (lines, inputs) = of(&|pin| is_reset(cx, pin));
    let (boot_lines, boot_inputs) = of(&|pin| !is_reset(cx, pin));
    let boot = if boot_lines.is_empty() {
        String::new()
    } else {
        format!(
            ", and {} the boot pin {}",
            pin_list(cx, &boot_lines),
            pin_list(cx, &boot_inputs)
        )
    };
    let found = cx
        .finding(&META)
        .part(bridge.part)
        .part(mcu)
        .related_pins(pairs.iter().flat_map(|(line, pin)| [*line, *pin]))
        .message(format!(
            "{} sets the reset {} of {who} without a transistor{boot}: a terminal program or driver that asserts the line when it opens the port holds {who} in reset",
            pin_list(cx, &lines),
            pin_list(cx, &inputs),
        ))
        .fix("two transistors crossed between RTS and DTR, so that both asserted together do nothing, or a capacitor in series with a pull-up for a pulse");
    bridge.with_roles(cx, found).candidate().build()
}

/// The finding on a bridge at a ROM bootloader's UART with RTS and DTR open and no word of it on the sheets
fn left_open(cx: &Ctx, bridge: &Bridge, ports: &[RomPort]) -> Option<Finding> {
    if bridge.modem().any(|p| connected(cx, *p).is_some()) || is_noted(cx, bridge.part) {
        return None;
    }
    let lines = |pins: &[PinId]| -> BTreeSet<PinId> {
        pins.iter()
            .flat_map(|p| ends(cx, *p, Mode::Logic))
            .collect()
    };
    let (tx, rx) = (lines(&bridge.tx), lines(&bridge.rx));
    let port = ports.iter().find(|port| {
        let [a, b] = port.pins[..] else {
            return false;
        };
        let crossed = tx.contains(&a) && rx.contains(&b) || tx.contains(&b) && rx.contains(&a);
        crossed && (port.data.name.contains("UART") || port.data.name.contains("USART"))
    })?;
    let who = designators(cx, [port.mcu]);
    let found = cx
        .finding(&META)
        .part(bridge.part)
        .part(port.mcu)
        .related_pins(bridge.modem().copied())
        .related_pins(port.pins.iter().copied())
        .message(format!(
            "{} is on {}, where the ROM bootloader of {who} listens, but {} go nowhere and no note says why: a flashing tool cannot start the bootloader by itself",
            designators(cx, [bridge.part]),
            port.data.name,
            pin_list(cx, &bridge.modem().copied().collect::<Vec<_>>()),
        ))
        .fact(
            format!("{who} ROM bootloader listens on"),
            &port.data.name,
            Provenance::Datasheet {
                doc: port.data.doc.clone(),
            },
        )
        .fix("RTS and DTR to the reset and boot pins through the maker's transistor circuit, or a note on the sheet that they are left open and how to enter the bootloader by hand");
    Some(bridge.with_roles(cx, found).candidate().build())
}

/// Whether a text on a sheet of the bridge's board speaks of the lines or of the bootloader
fn is_noted(cx: &Ctx, bridge: PartId) -> bool {
    let speaks = |text: &str| {
        let text = text.to_uppercase();
        NOTED.iter().any(|word| text.contains(word))
    };
    let b = cx.board();
    b.geometry.as_ref().is_some_and(|g| {
        g.sheets_with(b.part(bridge)).any(|sheet| {
            sheet.texts.iter().any(|t| speaks(&t.text.text))
                || sheet.text_boxes.iter().any(|t| speaks(&t.text.text))
        })
    })
}

inventory::submit!(Registered(&Ser21));

#[cfg(test)]
mod tests {
    use crate::{RunOptions, run_with};

    #[test]
    fn modem_lines_of_bridges() {
        // U1 with RTS on the enable and DTR on the boot pin of U2 directly, U3 on the bootloader's UART of U4 with
        // both open. Right: U5 with crossed transistors to U6, U7 with a capacitor to the reset of U8, U9 on a UART
        // of U10 that its bootloader does not use
        let found = crate::testing::fingerprints(&super::Ser21, "ser-21_modem_lines");
        assert_eq!(
            found,
            ["SER-21:part U1|part U2", "SER-21:part U3|part U4"],
            "{found:?}"
        );
    }

    #[test]
    fn transistors_wired_wrongly() {
        // U1 with the emitter of Q1 at ground, so that the idle RTS holds U2 in reset; U3 with both bases on DTR; U5
        // with RTS and DTR exchanged at an ESP32; channel A of the FT2232H U7 with RTS straight to the reset of U8. Right:
        // channel B of U7 with crossed transistors to U9, and U10 whose channel A is a JTAG port
        let found = crate::testing::fingerprints(&super::Ser21, "ser-21_transistor_circuits");
        assert_eq!(
            found,
            [
                "SER-21:part U1|part U2",
                "SER-21:part U3|part U4",
                "SER-21:part U5|part U6",
                "SER-21:part U7|part U8"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn channels_of_an_ft2232h() {
        // Its USB pins are DM and DP, and the channel is known by the datasheet: channel A only
        let report = crate::testing::report_with(
            &super::Ser21,
            "ser-21_transistor_circuits",
            &RunOptions::default(),
        );
        let found: Vec<_> = report
            .candidates
            .iter()
            .filter(|f| f.fingerprint.contains("part U7"))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.contains("ADBUS2"), "{}", found[0].message);
    }

    #[test]
    fn a_note_on_another_board_explains_nothing() {
        let bridges = "ser-21_modem_lines";
        let design = crate::testing::linked("drv-9_relay_flyback", bridges);
        let texts = crate::testing::design("ana-1_adc_source_resistance")
            .boards
            .remove(0);
        let mut note = texts.geometry.unwrap().sheets[0].texts[0].clone();
        note.text.text = "RTS and DTR are left open".to_owned();
        let noted_on = |board: usize| {
            let mut design = design.clone();
            let drawn = design.boards[board].geometry.as_mut().unwrap();
            drawn.sheets[0].texts.push(note.clone());
            let report = run_with(&[&super::Ser21], &design, &RunOptions::default()).unwrap();
            let all = report.findings.into_iter().chain(report.candidates);
            all.map(|f| f.fingerprint).collect::<Vec<_>>()
        };
        let left_open = format!("SER-21:part {bridges}/U3|part {bridges}/U4");
        assert!(noted_on(0).contains(&left_open));
        assert!(!noted_on(1).contains(&left_open));
    }
}
