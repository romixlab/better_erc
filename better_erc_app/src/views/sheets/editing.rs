//! What happens to the operations of the tools.

use super::scene::SheetScene;
use crate::session::{Request, Session};
use better_erc::edit::Operation;

/// Applies the operations of the tools to the sheet file. The app does not change sheets so far, and says so.
#[derive(Debug, Default)]
pub(super) struct Editing;

impl Editing {
    /// Does what a tool asked for; `name` is what the undo list calls it
    pub(super) fn apply(
        &mut self,
        (_session, _scene): (&Session, &SheetScene),
        (name, _operation): (&str, &Operation),
        out: &mut Vec<Request>,
    ) {
        out.push(Request::Refuse(format!(
            "{name}: the app shows sheets and does not change them. Edit the sheet in KiCad."
        )));
    }
}
