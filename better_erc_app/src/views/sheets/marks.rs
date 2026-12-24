//! The marks of the findings on the items of a sheet.

use super::scene::SheetScene;
use crate::session::Session;
use better_erc::checks::Severity;
use better_erc::model::geometry::Rect;
use better_erc::workspace::{ItemRef, Scope};
use std::sync::Arc;

/// A finding on the sheet, at the item it is about
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mark {
    pub(super) severity: Severity,
    /// What the finding says, for the hover
    pub(super) text: String,
    /// What a click selects
    pub(super) items: Arc<[ItemRef]>,
    /// Where the mark is on the sheet, nanometres
    pub(super) rect: Rect,
}

/// The marks of a sheet, the worst first. No finding is placed on a sheet so far.
pub(super) fn of(_session: &Session, _scope: &Scope, _scene: &SheetScene) -> Arc<[Mark]> {
    Arc::from([])
}
