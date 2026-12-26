//! What a trace step says of a way inside a chip (VIEW-65): the element, and when it is closed.

use better_erc::analysis::conduction::{Conduction, Edge};
use better_erc::model::{Board, PinId};

/// `switch, 278 mΩ, closed while VPWR has its supply`; `None` for a way that no circuit gave
pub(super) fn words(board: &Board, conduction: &Conduction, edge: &Edge) -> Option<String> {
    let (_, inner) = conduction.inner_of(edge)?;
    let label = |pin: PinId| match board.pin(pin).name.as_str() {
        "" | "~" => board.pin(pin).number.clone(),
        name => name.to_owned(),
    };
    Some(inner.words(&label))
}
