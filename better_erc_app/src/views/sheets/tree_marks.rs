//! Which sheets of the tree show something of the selection.

use crate::session::Session;
use better_erc::workspace::{ItemRef, Scope};
use std::collections::BTreeSet;
use std::sync::Arc;
use ve_theme::icons::{Icon, ph};

/// The icon of a marked sheet
pub(super) const ICON: Icon = Icon::Glyph(ph::CROSSHAIR);

/// The sheets that show a selected item, for the marks in the tree. None is marked so far.
pub(super) fn showing(_session: &Session, _scope: &Scope) -> Arc<BTreeSet<ItemRef>> {
    Arc::default()
}
