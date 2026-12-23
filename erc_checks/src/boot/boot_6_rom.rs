//! The interfaces that the ROM bootloaders of a board's MCUs listen on, by board pin, for `BOOT-6`, `IO-9` and
//! `SER-21`

use crate::Ctx;
pub(crate) use erc_analysis::controller::RomPort;
use erc_analysis::controller::RomPorts;

/// The ROM bootloader interfaces of the fitted MCUs with such data, by MCU. An interface is left out when one of its
/// pins is not found, or when the package joins it with another pin of the bootloader (PA9 and PA11 on one pad).
pub(crate) fn rom_ports<'c>(cx: &'c Ctx) -> Vec<RomPort<'c>> {
    cx.part_data()
        .entries
        .iter()
        .filter(|(part, _)| cx.fitted(**part))
        .flat_map(|(part, e)| RomPorts::of(cx.board(), *part, &e.data.rom_interfaces).matched)
        .collect()
}
