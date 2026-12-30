//! `DBG-24` No storage for reset cause and crash logs

use super::power_paths::supply;
use crate::leak::battery::battery_rails;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::class::{ConnectorKind, MemoryKind};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The backup supply pin of a microcontroller
const BACKUP: &str = "VBAT";

pub struct Dbg24;

static META: CheckMeta = CheckMeta {
    id: "DBG-24",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PinRoles],
    overlaps: &[],
    params: &[],
};

impl Check for Dbg24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The MCUs whose backup supply pin is on their main supply, on a board without an EEPROM, FRAM, flash or memory
    /// card. Whether the firmware keeps pages of its own flash for a log is not in a schematic, so this is a
    /// candidate. An MCU without a backup supply pin is not judged, and one that a
    /// battery feeds with no switch between keeps its backup registers.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        if cx
            .view()
            .fitted_components()
            .any(|part| stores(cx.classes().get(part)))
        {
            return Vec::new();
        }
        let battery: BTreeSet<NetId> = battery_rails(cx).into_keys().collect();
        let backup: Vec<PinId> = cx
            .view()
            .fitted_components()
            .filter(|part| cx.classes().get(*part) == PartClass::Mcu)
            .filter_map(|part| backup_on_main(cx, part, &battery))
            .collect();
        if backup.is_empty() {
            return Vec::new();
        }
        let mcus: Vec<PartId> = backup.iter().map(|pin| cx.board().pin(*pin).part).collect();
        let is = if backup.len() == 1 { "is" } else { "are" };
        vec![
            cx.finding(&META)
                .parts(mcus.iter().copied())
                .related_pins(backup.iter().copied())
                .message(format!(
                    "the board has no EEPROM, FRAM, flash or card, and {} {is} on the main supply, so the backup registers do not outlast a power cycle: only memory inside {} can keep a reset cause or a crash log",
                    pin_list(cx, &backup),
                    designators(cx, mcus.iter().copied())
                ))
                .fix("flash pages reserved for the log in the firmware plan, a small FRAM or EEPROM, or a cell or capacitor on VBAT")
                .candidate()
                .build(),
        ]
    }
}

/// Whether a part keeps data without power, or may: a memory of unknown kind does
fn stores(class: PartClass) -> bool {
    match class {
        PartClass::Memory { kind } => !matches!(kind, Some(MemoryKind::Sram | MemoryKind::Dram)),
        PartClass::Connector { kind } => kind == Some(ConnectorKind::Card),
        _ => false,
    }
}

/// The backup supply pin of an MCU when it has the MCU's own supply, and that is not on a `battery` rail
fn backup_on_main(cx: &Ctx, part: PartId, battery: &BTreeSet<NetId>) -> Option<PinId> {
    let b = cx.board();
    let pin = named_pins(cx.view(), part, &[BACKUP.to_owned()])
        .into_iter()
        .next()?;
    let own = supply(cx, [b.pin(pin).net?]);
    if !own.is_disjoint(battery) {
        return None;
    }
    let main: BTreeSet<NetId> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Supply)
        .filter(|p| *p != pin)
        .filter_map(|p| b.pin(p).net)
        .collect();
    (!own.is_disjoint(&main)).then_some(pin)
}

inventory::submit!(Registered(&Dbg24));

#[cfg(test)]
mod tests {
    use crate::testing::fingerprints;

    #[test]
    fn no_place_for_a_log() {
        // U1 has VBAT on its supply. Right: U2 has it on a cell; U3 runs from the cell BT3 with both
        // pins
        let found = fingerprints(&super::Dbg24, "dbg-24_no_log_storage");
        assert_eq!(found, ["DBG-24:part U1"], "{found:?}");
    }

    #[test]
    fn an_eeprom_keeps_the_log() {
        let found = fingerprints(&super::Dbg24, "dbg-24_log_in_eeprom");
        assert!(found.is_empty(), "{found:?}");
    }
}
