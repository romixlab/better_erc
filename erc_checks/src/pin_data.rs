//! What the part database says of a pin itself, for the keys that only one check reads

use crate::Ctx;
use erc_analysis::pins::named_pins;
use erc_model::part_data::PinData;
use erc_model::{PinId, Provenance};

/// The table of the part database that names `pin` and holds what `wanted` asks for, with its source
pub(crate) fn pin_data<'c>(
    cx: &'c Ctx,
    pin: PinId,
    wanted: impl Fn(&PinData) -> bool,
) -> Option<(&'c PinData, Provenance)> {
    let part = cx.board().pin(pin).part;
    let data = cx
        .part_data()
        .get(part)?
        .data
        .pins
        .iter()
        .find(|data| wanted(data) && named_pins(cx.view(), part, &data.names).contains(&pin))?;
    let source = Provenance::Datasheet {
        doc: data.doc.clone(),
    };
    Some((data, source))
}
