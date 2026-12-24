//! Tools: state machines from what the person does to what happens.

use super::hit::HitTest;
use super::operation::{ItemId, Operation};
use super::snap::{Grid, SnapPoint, SnapSource};
use crate::workspace::ItemRef;
use erc_model::Pt;
use erc_model::geometry::{Rect, Segment};
use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

/// The keys held down
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    /// Command on a Mac
    pub ctrl: bool,
    pub alt: bool,
}

/// The pointer on the sheet
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointer {
    /// Nanometres on the sheet
    pub at: Pt,
    /// How far from it something still counts as touched: a few screen points at the zoom of the view, in nanometres
    pub reach: i64,
    pub modifiers: Modifiers,
}

/// A key a tool may use
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Escape,
    Enter,
    Delete,
    Backspace,
    /// A letter, in lower case
    Letter(char),
}

/// What the person did on the sheet. A click and a drag are told apart by the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The pointer is here. It comes in every frame the pointer is on the sheet, also when it did not move: what is
    /// hovered is told again in each.
    Move(Pointer),
    /// The pointer left the sheet
    Leave,
    Click(Pointer),
    /// It comes after the second [`Event::Click`]
    DoubleClick(Pointer),
    /// The first button went down here and the pointer moved. Only for a tool that [uses drags](Tool::uses_drag).
    DragStart(Pointer),
    Drag(Pointer),
    DragEnd(Pointer),
    Key(Key, Modifiers),
    /// A character was typed, with its case. Only for a tool that [takes text](Tool::takes_text).
    Typed(char),
}

/// What a tool wants to happen
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Select these items and nothing else; none clears the selection
    Select(Arc<[ItemRef]>),
    /// Add these items to the selection, or take them out
    Toggle(Arc<[ItemRef]>),
    /// Light these items in this frame
    Hover(Arc<[ItemRef]>),
    /// Show this sheet
    Open(ItemRef),
    /// Change the document; `name` is what the undo list calls it (`Move R501`)
    Apply { name: String, operation: Operation },
    /// Tell the person why nothing happened
    Refuse(String),
    /// The tool is done: the select tool is next
    Finish,
}

/// What a tool shows before anything is changed, drawn over the sheet
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    /// Items shown moved by this much
    pub moved: Vec<(ItemId, Pt)>,
    /// Fields shown moved by this much, by their symbol and name; the symbol stays
    pub moved_fields: Vec<(ItemId, String, Pt)>,
    /// New wires
    pub wires: Vec<Segment>,
    /// New texts, each with its connection point
    pub texts: Vec<(Pt, String)>,
    /// The frame of a selection
    pub frame: Option<Rect>,
    /// The place the pointer snapped to
    pub snapped: Option<SnapPoint>,
}

/// What a tool can look at
#[derive(Clone, Copy)]
pub struct Surroundings<'a> {
    pub hits: &'a dyn HitTest,
    pub snaps: &'a dyn SnapSource,
    pub grid: Grid,
    pub selection: &'a BTreeSet<ItemRef>,
}

/// One way to use the pointer on a sheet
pub trait Tool: fmt::Debug + Send + Sync {
    /// What the person calls it: `Select`, `Wire`
    fn name(&self) -> &'static str;

    /// Whether it uses drags with the first button; else they move the sheet
    fn uses_drag(&self) -> bool {
        false
    }

    /// Whether typed characters are text for the tool now. While they are, each comes as [`Event::Typed`], and no
    /// letter comes as a [`Key::Letter`].
    fn takes_text(&self) -> bool {
        false
    }

    /// Takes what the person did and says what happens, in this order. Nothing is changed before the view does it.
    fn event(&mut self, event: Event, on: &Surroundings<'_>) -> Vec<Effect>;

    /// What to show of the work in hand
    fn preview(&self) -> Preview {
        Preview::default()
    }

    /// Drops the work in hand: another tool was chosen, another sheet is shown, or the design was read again
    fn cancel(&mut self) {}
}
