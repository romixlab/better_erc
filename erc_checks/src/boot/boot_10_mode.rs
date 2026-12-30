//! The configuration mode that the mode pins of an FPGA select, against the flash memory on its configuration port, for
//! `BOOT-10`

use super::boot_10::{META, config_pins};
use super::boot_pins::{Level, level};
use crate::mem::line_nets;
use crate::ser::spi_lines::spi_slave;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_model::class::MemoryKind;
use erc_model::part_data::{ConfigMode, ConfigModes, PartEntry, StrapLevel};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// Shares of the rail that a pin between a pull-up and a pull-down reads high from and low up to
const HIGH_MIN: f64 = 0.7;
const LOW_MAX: f64 = 0.3;

/// A mode pin read at a certain level
struct Read {
    pin: PinId,
    level: StrapLevel,
    /// The resistors that hold it; none for one that is open, or on a rail or ground
    by: BTreeSet<PartId>,
}

/// A finding on an FPGA with a flash memory on its configuration port that its mode pins do not let it read: they
/// select a mode in which a controller sends the configuration, no mode at all, or a width with data lines that do not
/// reach the flash. Nothing is said when a pin whose level is not certain could still make it right.
pub(super) fn unread_flash(cx: &Ctx, fpga: PartId, entry: &PartEntry) -> Option<Finding> {
    let modes = entry.data.config_modes.as_ref()?;
    let flashes = flashes(cx, fpga, modes);
    if flashes.is_empty() {
        return None;
    }
    let read = levels(cx, fpga, entry, modes, &flashes);
    let possible: Vec<&ConfigMode> = modes
        .modes
        .iter()
        .filter(|mode| agrees(mode, &read))
        .collect();
    let mut open = Vec::new();
    let why = match possible.as_slice() {
        [] => "select none of the modes in its configuration guide".to_owned(),
        all if all.iter().all(|mode| mode.flash_data.is_empty()) => format!(
            "select {}, in which it waits for a controller to send the configuration",
            either(all)
        ),
        [mode] => {
            open = unreached(cx, fpga, &mode.flash_data, &flashes)?;
            format!(
                "select {}, but {} {} the flash",
                mode.name,
                pin_list(cx, &open),
                if open.len() == 1 {
                    "does not reach"
                } else {
                    "do not reach"
                }
            )
        }
        _ => return None,
    };
    Some(finding(
        cx,
        fpga,
        entry,
        modes,
        &flashes,
        &read,
        (&why, &open),
    ))
}

/// `SPI passive x1`, `one of SPI passive x1 and SPI passive x2`
fn either(modes: &[&ConfigMode]) -> String {
    let names: Vec<&str> = modes.iter().map(|m| m.name.as_str()).collect();
    match names.as_slice() {
        [one] => (*one).to_owned(),
        several => format!("one of {}", crate::text::and_list(several)),
    }
}

/// The flash memories whose chip select is on the FPGA's
fn flashes(cx: &Ctx, fpga: PartId, modes: &ConfigModes) -> BTreeSet<PartId> {
    let b = cx.board();
    let flash = PartClass::Memory {
        kind: Some(MemoryKind::Flash),
    };
    lines(cx, fpga, std::slice::from_ref(&modes.flash_select))
        .into_iter()
        .flat_map(|net| net_pins(b, net))
        .filter(|pin| {
            let part = b.pin(*pin).part;
            cx.fitted(part)
                && cx.classes().get(part) == flash
                && spi_slave(cx, part).is_some_and(|slave| slave.selects.contains(pin))
        })
        .map(|pin| b.pin(pin).part)
        .collect()
}

/// The signal nets of an FPGA's pin, the one behind a series resistor included
fn lines(cx: &Ctx, fpga: PartId, names: &[String]) -> BTreeSet<NetId> {
    config_pins(cx, fpga, names)
        .into_iter()
        .filter_map(|pin| connected(cx, pin))
        .filter(|net| !cx.power().is_power_net(*net))
        .flat_map(|net| line_nets(cx, net))
        .collect()
}

/// The mode pins whose level is certain, by name
fn levels<'c>(
    cx: &Ctx,
    fpga: PartId,
    entry: &PartEntry,
    modes: &'c ConfigModes,
    flashes: &BTreeSet<PartId>,
) -> BTreeMap<&'c str, Read> {
    let mut out = BTreeMap::new();
    for name in modes.modes.iter().flat_map(|m| m.high.iter().chain(&m.low)) {
        if out.contains_key(name.as_str()) {
            continue;
        }
        let [pin] = config_pins(cx, fpga, std::slice::from_ref(name))[..] else {
            continue;
        };
        if let Some(read) = read(cx, pin, entry, modes, flashes) {
            out.insert(name.as_str(), read);
        }
    }
    out
}

/// The level of a mode pin, `None` when a part that may drive it is on its net or its resistors do not decide
fn read(
    cx: &Ctx,
    pin: PinId,
    entry: &PartEntry,
    modes: &ConfigModes,
    flashes: &BTreeSet<PartId>,
) -> Option<Read> {
    let at = |level, by| Some(Read { pin, level, by });
    let Some(net) = connected(cx, pin) else {
        return at(modes.open, BTreeSet::new());
    };
    let held = level(cx, net);
    if held.others(cx, pin).any(|p| {
        let part = cx.board().pin(p).part;
        !flashes.contains(&part) && !idle(cx.classes().get(part))
    }) || held.set_by_part(cx, pin)
    {
        return None;
    }
    if held.up.is_empty() && held.down.is_empty() {
        return at(modes.open, BTreeSet::new());
    }
    let share = held.share()?;
    let (level, ties) = if share >= HIGH_MIN {
        (StrapLevel::High, &held.up)
    } else if share <= LOW_MAX {
        (StrapLevel::Low, &held.down)
    } else {
        return None;
    };
    let tie = Level::strongest(ties)?;
    // Against the pull inside, a resistor decides only below a limit that the part data states
    if level != modes.open {
        let ohms = tie.ohms?;
        if ohms > 0.0 && ohms > against_open_max(cx, pin, entry, modes)? {
            return None;
        }
    }
    at(level, tie.parts.iter().copied().collect())
}

/// The highest resistance that is sure to take a mode pin to the other level than the open one: the pin's own limit, else
/// that of all mode pins; `None` when the part data has neither
fn against_open_max(cx: &Ctx, pin: PinId, entry: &PartEntry, modes: &ConfigModes) -> Option<f64> {
    let fpga = cx.board().pin(pin).part;
    entry
        .data
        .config_pins
        .iter()
        .filter(|group| config_pins(cx, fpga, &group.pins).contains(&pin))
        .find_map(|group| group.pull_down_max)
        .filter(|_| modes.open == StrapLevel::High)
        .or(modes.against_open_max)
}

/// Whether a part on a mode pin's net leaves its level to the resistors at power-up: nothing is plugged into a
/// connector and no button is pressed
fn idle(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_connector()
        || class.is_switch()
        || class.is_dc_tie()
        || class == PartClass::TestPoint
}

/// Whether no level that was read rules a mode out
fn agrees(mode: &ConfigMode, read: &BTreeMap<&str, Read>) -> bool {
    let at = |names: &[String], level| {
        names
            .iter()
            .filter_map(|name| read.get(name.as_str()))
            .all(|r| r.level == level)
    };
    at(&mode.high, StrapLevel::High) && at(&mode.low, StrapLevel::Low)
}

/// The data pins of a mode that reach none of the flash memories; `None` when all do, one is not in the symbol, or a
/// part that may pass the line on is on it
fn unreached(
    cx: &Ctx,
    fpga: PartId,
    data: &[String],
    flashes: &BTreeSet<PartId>,
) -> Option<Vec<PinId>> {
    let b = cx.board();
    let mut out = Vec::new();
    for name in data {
        let [pin] = config_pins(cx, fpga, std::slice::from_ref(name))[..] else {
            return None;
        };
        let on_line: BTreeSet<PartId> = lines(cx, fpga, std::slice::from_ref(name))
            .into_iter()
            .flat_map(|net| net_pins(b, net))
            .map(|p| b.pin(p).part)
            .collect();
        if !on_line.is_disjoint(flashes) {
            continue;
        }
        if on_line.iter().any(|p| passes_on(cx.classes().get(*p))) {
            return None;
        }
        out.push(pin);
    }
    (!out.is_empty()).then_some(out)
}

fn passes_on(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Translator { .. }
            | PartClass::AnalogSwitch
            | PartClass::Logic { .. }
            | PartClass::Isolator
            | PartClass::Ic
            | PartClass::Unknown
    )
}

fn finding(
    cx: &Ctx,
    fpga: PartId,
    entry: &PartEntry,
    modes: &ConfigModes,
    flashes: &BTreeSet<PartId>,
    read: &BTreeMap<&str, Read>,
    (why, open): (&str, &[PinId]),
) -> Finding {
    let name = &cx.board().part(fpga).designator;
    let flash = designators(cx, flashes.iter().copied());
    let mut f = cx
        .finding(&META)
        .part(fpga)
        .key("mode")
        .related_parts(flashes.iter().copied())
        .related_pins(read.values().map(|r| r.pin))
        .related_pins(open.iter().copied())
        .related_parts(read.values().flat_map(|r| r.by.iter().copied()))
        .message(format!(
            "{name} does not load its configuration from the flash {flash} at its {}: its mode pins {why}",
            modes.flash_select
        ))
        .fact(
            format!("{name} modes"),
            &modes.doc,
            Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        );
    for r in read.values() {
        f = f.input(cx.board().pin_name(r.pin), r.level.name());
    }
    let reads = modes.modes.iter().find(|mode| !mode.flash_data.is_empty());
    let fix = match reads {
        Some(mode) => format!(
            "the levels of a mode that reads the flash, such as {}: {}",
            mode.name,
            wanted(mode)
        ),
        None => "the levels of a mode that reads the flash".to_owned(),
    };
    f.fix(fix).build()
}

/// `SS_N and CBUS0 high, CBUS1 low`
fn wanted(mode: &ConfigMode) -> String {
    [(&mode.high, "high"), (&mode.low, "low")]
        .into_iter()
        .filter(|(names, _)| !names.is_empty())
        .map(|(names, level)| format!("{} {level}", crate::text::and_list(names)))
        .collect::<Vec<_>>()
        .join(", ")
}
