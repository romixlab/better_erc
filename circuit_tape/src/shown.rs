//! Records shown with the names their writer gave, through the type description in the file.

use crate::types;
use ww_self::{ApiBundleOwned, TypeOwned, ValueOwned};

/// The type description of a file.
pub(crate) struct Description {
    pub(crate) bundle: ApiBundleOwned,
    pub(crate) entry: TypeOwned,
}

impl Description {
    /// Reads the description in a file; `None` when it does not hold the type of the track's values.
    pub(crate) fn read(bundle: &[u8], type_name: &str) -> Option<Description> {
        let bundle = types::read(bundle)?;
        let entry = types::find(&bundle, type_name)?;
        Some(Description { bundle, entry })
    }

    /// A record as JSON; `None` when it does not read as the type described.
    pub(crate) fn show(&self, record: &[u8]) -> Option<serde_json::Value> {
        let value = ValueOwned::des_shrink_wrap_dyn(record, &self.entry, &self.bundle).ok()?;
        ww_json::to_json(&value, &self.entry, &self.bundle).ok()
    }
}

/// The name of an object's kind in a record as [`Description::show`] gives it.
pub(crate) fn kind(shown: &serde_json::Value) -> Option<String> {
    let body = shown.get("Object")?.get("body")?;
    match body {
        serde_json::Value::String(kind) => Some(kind.clone()),
        body => body.as_object()?.keys().next().cloned(),
    }
}
