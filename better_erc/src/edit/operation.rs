//! What can be done to a schematic, as data: it can be kept, shown, sent and taken back.

use erc_model::LabelKind;
use erc_model::Pt;
use erc_model::geometry::{Dir, HAlign};
use std::fmt;

/// An item of a schematic file by the UUID the file gives it
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub String);

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a field is drawn: upright, vertically centred on `at`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldSpot {
    pub at: Pt,
    pub halign: HAlign,
}

/// Something new on a sheet. The one who adds it chooses its UUID, so that an undo and a redo give the same file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Addition {
    Wire {
        id: ItemId,
        a: Pt,
        b: Pt,
    },
    Label {
        id: ItemId,
        kind: LabelKind,
        text: String,
        /// The connection point
        at: Pt,
        /// The way the text goes from it
        runs: Dir,
    },
}

impl Addition {
    pub fn id(&self) -> &ItemId {
        match self {
            Addition::Wire { id, .. } | Addition::Label { id, .. } => id,
        }
    }
}

/// An item taken out of a file, with what is needed to put it back as it was
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cutting {
    pub id: ItemId,
    /// The item before it in the file; `None` for the first
    pub after: Option<ItemId>,
    /// The item as the file has it
    pub source: String,
}

/// One change of a sheet file
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// Moves whole items: a symbol with its fields, a sheet symbol with its pins, a wire with both ends
    Move {
        items: Vec<ItemId>,
        by: Pt,
    },
    /// Moves one field of a symbol and leaves the symbol
    MoveField {
        symbol: ItemId,
        /// `Reference`, `Value`, `Power`
        field: String,
        to: FieldSpot,
    },
    /// Writes the text of a field of a symbol
    SetField {
        symbol: ItemId,
        field: String,
        text: String,
    },
    Add(Vec<Addition>),
    Remove(Vec<ItemId>),
    /// Puts back what a [`Operation::Remove`] took out: its inverse
    PutBack(Vec<Cutting>),
    /// Several, in this order: all of them or none
    Batch(Vec<Operation>),
}

impl Operation {
    /// Whether it changes nothing, and is not worth a step in the undo list
    pub fn is_empty(&self) -> bool {
        match self {
            Operation::Move { items, by } => items.is_empty() || *by == Pt::new(0, 0),
            Operation::Add(items) => items.is_empty(),
            Operation::Remove(items) => items.is_empty(),
            Operation::PutBack(items) => items.is_empty(),
            Operation::Batch(all) => all.iter().all(Operation::is_empty),
            Operation::MoveField { .. } | Operation::SetField { .. } => false,
        }
    }
}
