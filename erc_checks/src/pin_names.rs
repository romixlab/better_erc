//! The pin names of the part database (CFG-5), written onto the pins that the symbol leaves unnamed. Whatever reads a
//! pin by its name, in the analyses and in part data, finds it then. A name the symbol gives always stays.

use crate::ctx::Config;
use erc_model::{Board, Design, PinId, PinInst, VariantId};
use erc_parts::db::BoardParts;
use std::borrow::Cow;

/// Whether the symbol says nothing of the pin but its number
fn unnamed(pin: &PinInst) -> bool {
    pin.name.is_empty() || pin.name == "~" || pin.name == pin.number
}

/// The unnamed pins of a board with their names in the part data of the part fitted in `variant`
fn named(board: &Board, config: &Config, variant: Option<VariantId>) -> Vec<(PinId, String)> {
    let view = board.view(variant);
    // The two ends of a resistor have no names either, and most boards have no other unnamed pin
    let candidate = view.fitted_components().any(|part| {
        let pins = &board.part(part).pins;
        pins.len() > 2 && pins.iter().any(|p| unnamed(board.pin(*p)))
    });
    if !candidate {
        return Vec::new();
    }
    let parts = BoardParts::of(view, &config.part_files);
    let mut out = Vec::new();
    for (part, entry) in &parts.entries {
        let Some(pads) = &entry.data.pads else {
            continue;
        };
        for id in &board.part(*part).pins {
            let pin = board.pin(*id);
            if let Some(name) = pads.names.get(&pin.number).filter(|_| unnamed(pin)) {
                out.push((*id, name.clone()));
            }
        }
    }
    out
}

/// The design with a name on every pin that only the part database has one for; it is copied only for such a pin
pub fn apply<'d>(design: &'d Design, config: &Config, variant: Option<&str>) -> Cow<'d, Design> {
    let mut out = Cow::Borrowed(design);
    for (i, board) in design.boards.iter().enumerate() {
        let variant = variant.and_then(|v| board.variant_by_name(v));
        for (pin, name) in named(board, config, variant) {
            out.to_mut().boards[i].pins[pin.index()].name = name;
        }
    }
    out
}

#[cfg(test)]
mod tests;
