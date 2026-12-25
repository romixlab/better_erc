//! The calculation that another view asked the Calculations page to open.

use super::{Session, lock};
use better_erc::workspace::ItemRef;

/// An entry of the Calculations page
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalcEntry {
    /// The name of the calculation
    pub calculation: String,
    pub title: String,
    /// Every item it is about; tells entries of one title apart
    pub about: Vec<ItemRef>,
}

impl Session {
    pub(super) fn ask_calc(&self, entry: CalcEntry) {
        *lock(&self.0.calc) = Some(entry);
    }

    /// The entry asked for since the last call. The page that opens for it is new, so it waits for the first that asks.
    pub(crate) fn take_calc(&self) -> Option<CalcEntry> {
        lock(&self.0.calc).take()
    }
}
