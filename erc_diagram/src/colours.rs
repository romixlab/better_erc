//! The colours of the kinds of blocks and harnesses: all of the picture that needs egui's types.

use better_erc::workspace::query::{BlockKind, HarnessKind};
use egui::Color32;
use ve_theme::Tokens;

/// The colour of a kind of block, the same in the panel and in the picture
pub fn kind_color(kind: BlockKind, tokens: &Tokens) -> Color32 {
    let kinds = &tokens.colors.kinds;
    match kind {
        BlockKind::Mcu => tokens.colors.cat[1],
        BlockKind::Supply => kinds.power,
        BlockKind::Connector => kinds.header,
        BlockKind::Interface => kinds.data,
        BlockKind::Sensor => kinds.contract,
        BlockKind::Memory => kinds.sideband,
        BlockKind::Protection => kinds.current,
        BlockKind::Other => tokens.colors.text_muted,
    }
}

/// The colour of a kind of harness, the same in the panel and in the picture
pub fn harness_color(kind: HarnessKind, tokens: &Tokens) -> Color32 {
    let kinds = &tokens.colors.kinds;
    match kind {
        HarnessKind::I2c => kinds.sideband,
        HarnessKind::Interface(_) | HarnessKind::Pair => kinds.data,
        HarnessKind::Bus => kinds.contract,
        HarnessKind::Signals => tokens.colors.text_muted,
        HarnessKind::Supply => kinds.power,
        HarnessKind::Link | HarnessKind::Contacts => kinds.header,
    }
}
