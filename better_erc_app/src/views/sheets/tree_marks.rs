//! Which sheets of the tree show something of the selection.

use crate::session::{Query, Reply, Session};
use better_erc::workspace::{ItemRef, Scope, Selection};
use std::collections::BTreeSet;
use std::sync::Arc;
use ve_theme::icons::{Icon, ph};

/// The icon of a marked sheet
pub(super) const ICON: Icon = Icon::Glyph(ph::CROSSHAIR);

/// The sheets that show one of these items
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ShowingQuery(Arc<BTreeSet<ItemRef>>);

impl Query for ShowingQuery {
    type Answer = BTreeSet<ItemRef>;

    fn run(&self, on: &Selection) -> BTreeSet<ItemRef> {
        let items: Vec<ItemRef> = self.0.iter().cloned().collect();
        on.sheets_showing(&items).into_iter().collect()
    }
}

/// The sheets that show a selected item: they are marked in the tree, and the page opens one of them
pub(super) fn showing(session: &Session, scope: &Scope) -> Reply<BTreeSet<ItemRef>> {
    let selected = session.focus().selection;
    if selected.is_empty() {
        return Reply {
            value: Some(Arc::default()),
            pending: false,
            error: None,
        };
    }
    session.ask(scope, &ShowingQuery(selected))
}
