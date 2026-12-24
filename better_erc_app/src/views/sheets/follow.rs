//! From a connector to the board it is linked to.

use super::scene::SheetScene;
use crate::session::Session;
use better_erc::edit::Hit;
use better_erc::workspace::{ItemRef, Scope};

/// The sheet of the linked board a double click on a connector's pin goes to, and what to select there. No link is
/// followed so far.
pub(super) fn linked(
    _session: &Session,
    _scope: &Scope,
    (_scene, _hit): (&SheetScene, &Hit),
) -> Option<(ItemRef, Vec<ItemRef>)> {
    None
}
