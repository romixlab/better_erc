//! What is at a place of a sheet.

use super::operation::ItemId;
use crate::workspace::ItemRef;
use crate::workspace::query::SheetItem;
use erc_analysis::scene::ItemKind;
use erc_model::Pt;
use erc_model::geometry::Rect;
use std::sync::Arc;

/// The kind of thing that was hit
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// The body of a part
    Part,
    /// A field of a part; the hit's `name` is the part's
    Field,
    Pin,
    /// A piece of a net: a wire, a label, a power symbol, a pin of a sheet symbol
    Net,
    /// A sheet symbol: a double click opens its sheet
    Sheet,
    /// The mark of a finding
    Finding,
    /// Something that stands for no item of the design: a text, a table, a bus
    Drawing,
}

impl From<ItemKind> for Target {
    fn from(kind: ItemKind) -> Target {
        match kind {
            ItemKind::Body => Target::Part,
            ItemKind::Field => Target::Field,
            ItemKind::Pin | ItemKind::PinName | ItemKind::PinNumber => Target::Pin,
            ItemKind::Wire | ItemKind::Label | ItemKind::Power | ItemKind::SheetPin => Target::Net,
            ItemKind::Sheet | ItemKind::SheetField => Target::Sheet,
            ItemKind::Junction => Target::Net,
            ItemKind::Text
            | ItemKind::TextBox
            | ItemKind::Table
            | ItemKind::Bus
            | ItemKind::NoConnect
            | ItemKind::Graphic
            | ItemKind::Title => Target::Drawing,
        }
    }
}

/// Something at a place
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub target: Target,
    /// What a person calls it: `R501`, `R501.2`, a net's name; the text of a finding
    pub name: String,
    /// What a click selects: a net with all its members; empty for a [`Target::Drawing`]
    pub items: Arc<[ItemRef]>,
    /// The item in the file, for a field the symbol it belongs to; `None` for a finding
    pub id: Option<ItemId>,
    /// The field's name (`Reference`, `Value`) for a [`Target::Field`], else `None`
    pub field: Option<String>,
    pub rect: Rect,
}

impl From<&SheetItem> for Hit {
    fn from(item: &SheetItem) -> Hit {
        Hit {
            target: item.kind.into(),
            name: item.name.clone(),
            items: item.selects(),
            id: (!item.uuid.is_empty()).then(|| ItemId(item.uuid.clone())),
            field: item.field.clone(),
            rect: item.rect,
        }
    }
}

/// Which items a frame takes
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Taking {
    /// Those that lie whole in it: a frame drawn from left to right
    #[default]
    Whole,
    /// Also those it only touches: a frame drawn from right to left
    Touched,
}

/// Finds what is at a place of the sheet that is shown
pub trait HitTest {
    /// What is at a point: the mark of a finding when the point is on it, else the smallest item no farther than `reach`
    /// nanometres away
    fn hit(&self, at: Pt, reach: i64) -> Option<Hit>;

    /// All that lies on each other at a point, in the order further clicks there select it; [`HitTest::hit`] is the first
    fn pile(&self, at: Pt, reach: i64) -> Vec<Hit> {
        self.hit(at, reach).into_iter().collect()
    }

    /// Everything that lies whole inside a box
    fn inside(&self, frame: Rect) -> Vec<Hit>;

    /// What a frame drawn by the person selects. A part comes without its pins, a sheet symbol without its own.
    fn framed(&self, frame: Rect, _taking: Taking) -> Vec<Hit> {
        self.inside(frame)
    }
}
