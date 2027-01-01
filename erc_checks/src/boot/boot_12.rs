//! `BOOT-12` Boot flash keeps its mode through a processor reset

use crate::dbg::dbg_20::{driven, never_switched};
use crate::mem::flash_pins::FlashPins;
use crate::mem::line_nets;
use crate::meta::*;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::part_data::{FlashPortLine, PartEntry};
use erc_model::{PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Boot12;

static META: CheckMeta = CheckMeta {
    id: "BOOT-12",
    category: "BOOT",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: FIRMWARE,
        default: 0.0,
        unit: "",
        doc: "keeps_start_mode: the firmware reads the boot flash with commands that leave its start mode as it is, 3-byte addresses and no continuous read; unstated: it may use any mode",
        choices: &["unstated", "keeps_start_mode"],
    }],
};

const FIRMWARE: &str = "firmware";

const MEGABYTE: f64 = 1024.0 * 1024.0;

/// The most that 3-byte addresses reach, B
const THREE_BYTE_MAX: f64 = 16.0 * MEGABYTE;

/// A processor's pin on a flash memory that it starts from
struct BootFlash {
    pins: FlashPins,
    processor: PartId,
    host: PinId,
    /// Whether it is on the boot chip select. A processor with a flash port may start from another memory instead.
    on_boot_select: bool,
}

impl Check for Boot12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The flash memories on the boot chip select or the flash port of a processor, by the part data, that have no
    /// reset pin that anything drives, on supplies that nothing switches. One of up to 16 MB is right at a processor
    /// whose ROM first ends the flash's continuous read.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        if cx.choice(&META, FIRMWARE) != "unstated" {
            return Vec::new();
        }
        let mut flashes = BTreeMap::new();
        for (part, entry) in &cx.part_data().entries {
            if !cx.fitted(*part) || entry.data.figures.contains_key("flash_in_package") {
                continue;
            }
            for found in boot_flashes(cx, *part, entry) {
                flashes.entry(found.pins.part).or_insert((found, entry));
            }
        }
        flashes
            .into_values()
            .filter_map(|(flash, entry)| judge(cx, &flash, entry))
            .collect()
    }
}

/// The fitted flash memories whose chip select is on the processor's boot chip select, or whose clock is on that of its
/// flash port
fn boot_flashes(cx: &Ctx, processor: PartId, entry: &PartEntry) -> Vec<BootFlash> {
    let b = cx.board();
    let mut out = Vec::new();
    for data in &entry.data.pins {
        let select = data.boot_select == Some(true);
        let clock = data
            .flash_port
            .as_ref()
            .is_some_and(|port| port.line == FlashPortLine::Clock);
        if !select && !clock {
            continue;
        }
        for host in named_pins(cx.view(), processor, &data.names) {
            let Some(net) = connected(cx, host).filter(|net| !cx.power().is_power_net(*net)) else {
                continue;
            };
            let on_line: BTreeSet<PinId> = line_nets(cx, net)
                .into_iter()
                .flat_map(|net| net_pins(b, net))
                .collect();
            let parts: BTreeSet<PartId> = on_line
                .iter()
                .map(|pin| b.pin(*pin).part)
                .collect();
            for pins in parts
                .into_iter()
                .filter_map(|part| FlashPins::of(cx, part))
            {
                let selected = select && pins.selects.iter().any(|pin| on_line.contains(pin));
                let clocked = clock && on_line.contains(&pins.clock);
                if selected || clocked {
                    out.push(BootFlash {
                        pins,
                        processor,
                        host,
                        on_boot_select: selected,
                    });
                }
            }
        }
    }
    out
}

/// The reset pins of a flash. `HOLD#`, `RESET#` and IO3 on one pin are none: in quad mode the pin is a data line.
fn reset_pins(cx: &Ctx, flash: PartId) -> Vec<PinId> {
    let is_data = |pin: &PinId| {
        cx.board()
            .pin(*pin)
            .name
            .to_uppercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| ["IO3", "SIO3", "DQ3", "D3", "IO7", "SIO7", "DQ7"].contains(&word))
    };
    cx.pins()
        .of_part(cx.view(), flash, |u| matches!(u, PinUse::Reset { .. }))
        .filter(|pin| !is_data(pin))
        .collect()
}

fn judge(cx: &Ctx, flash: &BootFlash, entry: &PartEntry) -> Option<Finding> {
    let b = cx.board();
    let part = flash.pins.part;
    let resets = reset_pins(cx, part);
    if resets.iter().any(|pin| driven(cx, *pin)) {
        return None;
    }
    let supplies: BTreeSet<_> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Supply)
        .filter_map(|pin| b.pin(pin).net)
        .collect();
    if supplies.is_empty() || !supplies.iter().all(|net| never_switched(cx, *net)) {
        return None;
    }
    let found = cx.part_data().get(part);
    let size = found.and_then(|e| Some((e, e.data.figures.get("memory_size")?)));
    let bytes = size.and_then(|(_, figure)| figure.typ);
    let large = bytes.is_some_and(|bytes| bytes > THREE_BYTE_MAX);
    let rom = entry.data.boot_ends_continuous_read.as_ref();
    if !large && rom.is_some_and(|rom| rom.is) {
        return None;
    }
    let (flash_name, processor) = (
        &b.part(part).designator,
        &b.part(flash.processor).designator,
    );
    let reset = if resets.is_empty() {
        "has no reset pin of its own"
    } else {
        "has a reset pin that nothing drives"
    };
    let mode = if large {
        "4-byte addresses, which a memory above 16 MB needs"
    } else {
        "continuous read or quad commands"
    };
    let starts = if flash.on_boot_select {
        "starts"
    } else {
        "can start"
    };
    let source = |entry: &PartEntry| Provenance::PartDb {
        file: entry.file.clone(),
        entry: entry.entry.clone(),
    };
    let mut finding = cx
        .finding(&META)
        .part(part)
        .related_pins(resets.iter().copied().chain([flash.host]))
        .related_nets(supplies.iter().copied())
        .severity(if large && flash.on_boot_select {
            Severity::Warning
        } else {
            Severity::Suggestion
        })
        .message(format!(
            "{flash_name}, from which {processor} {starts}, {reset}, and nothing switches its supply: a reset of {processor} alone leaves it in the mode that the firmware set, and with {mode} the ROM may not read it"
        ));
    if let Some((e, figure)) = size {
        let bytes = figure.typ.unwrap_or_default();
        finding = finding
            .fact(
                "memory size",
                format!("{} MB ({})", bytes / MEGABYTE, figure.doc),
                source(e),
            )
            .input("memory size", bytes);
    }
    if let Some(rom) = rom {
        finding = finding.fact(
            "ROM ends continuous read",
            format!("{} ({})", if rom.is { "yes" } else { "no" }, rom.doc),
            source(entry),
        );
    }
    Some(
        finding
            .fix("a flash in a package with a reset pin, driven by the processor's reset output or reset line; or a load switch in its supply that each reset turns off; else `firmware = \"keeps_start_mode\"` under `[checks.\"BOOT-12\"]` in the project file")
            .build(),
    )
}

inventory::submit!(Registered(&Boot12));

#[cfg(test)]
mod tests {
    use crate::Severity;
    use crate::testing::{report_with, with_project};

    #[test]
    fn boot_flash_without_a_reset() {
        // U2 of 32 MB has no reset pin, U4 of 32 MB one with a pull-up and the reset input of U11 only, and U8 is on the OSPI port of U7, whose
        // ROM is not known to end continuous read. Right: U6 of 16 MB at a ROM that ends it, and U10 of 32 MB with its
        // reset pin on the reset line of U9
        let schematic = "boot-12_flash_reset";
        let report = report_with(&super::Boot12, schematic, &with_project(schematic));
        let found: Vec<(&str, Severity)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint_names(), f.severity))
            .collect();
        assert_eq!(
            found,
            [
                ("BOOT-12:part U2", Severity::Warning),
                ("BOOT-12:part U4", Severity::Warning),
                ("BOOT-12:part U8", Severity::Suggestion),
            ],
            "{found:?}"
        );
        // Only the boot chip select tells that the processor starts from the flash
        let starts = report
            .findings
            .iter()
            .map(|f| f.message.contains("from which U7 can start,"));
        assert_eq!(starts.collect::<Vec<_>>(), [false, false, true]);
    }

    #[test]
    fn firmware_that_keeps_the_start_mode() {
        let schematic = "boot-12_flash_reset";
        let mut opts = with_project(schematic);
        opts.config.set("BOOT-12.firmware", 1.0).unwrap();
        let report = report_with(&super::Boot12, schematic, &opts);
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }
}
