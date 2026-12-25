//! Records shown with the names their writer gave, through the type description in the file.

use shrink_wrap::prelude::*;
use ww_self::{ApiBundleOwned, TypeLocationOwned, TypeOwned, ValueOwned};

/// The type description of a file.
pub(crate) struct Description {
    bundle: ApiBundleOwned,
    entry: TypeOwned,
}

impl Description {
    /// Reads the description in a file; `None` when it does not hold the type of the track's values.
    pub(crate) fn read(bundle: &[u8], type_name: &str) -> Option<Description> {
        let mut bundle = ApiBundleOwned::from_ww_bytes_owned(bundle).ok()?;
        // Checks a description from outside, and writes out the generic types it uses
        ww_self::generics::prepare(&mut bundle).ok()?;
        let at = bundle.types.iter().position(|t| match t {
            TypeLocationOwned::InLine { ty, .. } => name_of(ty) == Some(type_name),
            _ => false,
        })?;
        let entry = TypeOwned::OutOfLine {
            type_idx: UNib32(u32::try_from(at).ok()?),
        };
        Some(Description { bundle, entry })
    }

    /// A record as JSON; `None` when it does not read as the type described.
    pub(crate) fn show(&self, record: &[u8]) -> Option<serde_json::Value> {
        let value = ValueOwned::des_shrink_wrap_dyn(record, &self.entry, &self.bundle).ok()?;
        ww_json::to_json(&value, &self.entry, &self.bundle).ok()
    }
}

fn name_of(ty: &TypeOwned) -> Option<&str> {
    match ty {
        TypeOwned::Struct(s) => Some(&s.ident),
        TypeOwned::Enum(e) => Some(&e.ident),
        _ => None,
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
