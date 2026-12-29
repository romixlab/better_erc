//! What the views share beside the projects: the selected items, the items under the pointer and the scope.

use super::{Session, lock};
use better_erc::workspace::{ItemRef, ProjectName, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// The items selected and hovered in any view, as they are in this frame; cheap to clone
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Focus {
    /// The scope of the views that have none of their own: the project of the tab in front
    pub scope: Scope,
    /// What the inspector shows
    pub selection: Arc<BTreeSet<ItemRef>>,
    /// Counts the selections made, also one of the same items again. It is no part of a query's or a layer's key, else
    /// each click would ask and draw again.
    pub selected: u64,
    /// What is under the pointer: every view outlines it
    pub hover: Arc<BTreeSet<ItemRef>>,
    /// The history went to a place in the last frame: a view takes the selection as it is and opens or starts nothing
    /// for it, since the place says what it shows
    pub is_return: bool,
}

impl Focus {
    /// Whether one of `items` is selected; a net is given with all its members
    pub fn selects(&self, items: &[ItemRef]) -> bool {
        items.iter().any(|i| self.selection.contains(i))
    }

    /// Whether one of `items` is under the pointer in some view
    pub fn hovers(&self, items: &[ItemRef]) -> bool {
        items.iter().any(|i| self.hover.contains(i))
    }
}

/// The scope a view keeps with its layout: one of its own, or that of the project tab in front
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ViewScope(pub Option<Scope>);

impl ViewScope {
    /// The scope the view asks in now
    pub fn of(&self, focus: &Focus) -> Scope {
        self.0.clone().unwrap_or_else(|| focus.scope.clone())
    }
}

/// [`Focus`], and the hover of the frame that is being drawn
#[derive(Debug, Default)]
pub(super) struct State {
    now: Focus,
    next_hover: BTreeSet<ItemRef>,
    /// [`Focus::is_return`] of the next frame
    is_return_next: bool,
}

impl State {
    pub(super) fn select(&mut self, items: Vec<ItemRef>) {
        self.now.selection = Arc::new(items.into_iter().collect());
        self.now.selected += 1;
    }

    /// Takes `items` out of the selection when all are in it, else adds them
    pub(super) fn toggle(&mut self, items: Vec<ItemRef>) {
        let selection = Arc::make_mut(&mut self.now.selection);
        if items.iter().all(|i| selection.contains(i)) {
            for item in &items {
                selection.remove(item);
            }
        } else {
            selection.extend(items);
        }
        self.now.selected += 1;
    }

    pub(super) fn hover(&mut self, items: Vec<ItemRef>) {
        self.next_hover.extend(items);
    }

    pub(super) fn scope(&self) -> &Scope {
        &self.now.scope
    }

    pub(super) fn set_scope(&mut self, scope: Scope) {
        self.now.scope = scope;
    }

    /// The scope and the selection of a place in the history
    pub(super) fn go_back_to(&mut self, scope: Scope, selection: Arc<BTreeSet<ItemRef>>) {
        self.now.scope = scope;
        if self.now.selection != selection {
            self.now.selection = selection;
            self.now.selected += 1;
        }
        self.is_return_next = true;
    }

    /// Ends a frame: what was hovered in it is lit in the next. Whether that changes the picture.
    fn end_frame(&mut self) -> bool {
        let hover = std::mem::take(&mut self.next_hover);
        let changed = hover != *self.now.hover;
        if changed {
            self.now.hover = Arc::new(hover);
        }
        self.now.is_return = std::mem::take(&mut self.is_return_next);
        changed || self.now.is_return
    }

    /// Forgets the items of a closed project; the views go on to `next`
    pub(super) fn forget(&mut self, project: &ProjectName, next: Option<ProjectName>) {
        Arc::make_mut(&mut self.now.selection).retain(|i| i.project != *project);
        if self.now.scope.project() == Some(project) {
            self.now.scope = next.map_or_else(Scope::default, Scope::System);
        }
    }
}

impl Session {
    /// The selection, the hover and the scope as they are in this frame
    pub fn focus(&self) -> Focus {
        lock(&self.0.focus).now.clone()
    }

    /// Ends a frame; whether another one must follow to light what the pointer is on now
    pub(crate) fn end_frame(&self) -> bool {
        lock(&self.0.focus).end_frame()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[&str]) -> Vec<ItemRef> {
        names
            .iter()
            .map(|n| format!("p:b/{n}").parse().unwrap())
            .collect()
    }

    #[test]
    fn the_hover_of_a_frame_is_lit_in_the_next() {
        let mut state = State::default();
        state.hover(items(&["U1"]));
        assert!(!state.now.hovers(&items(&["U1"])));
        assert!(state.end_frame());
        assert!(state.now.hovers(&items(&["U2", "U1"])));
        state.hover(items(&["U1"]));
        assert!(!state.end_frame(), "a pointer at rest repaints nothing");
        assert!(state.end_frame());
        assert!(state.now.hover.is_empty());
    }

    #[test]
    fn a_toggle_adds_then_removes() {
        let mut state = State::default();
        state.select(items(&["U1"]));
        state.toggle(items(&["U1", "U2"]));
        assert_eq!(state.now.selection.len(), 2);
        state.toggle(items(&["U1", "U2"]));
        assert!(state.now.selection.is_empty());
    }

    #[test]
    fn a_closed_project_leaves_the_focus() {
        let mut state = State::default();
        let project = items(&["U1"])[0].project.clone();
        state.select(items(&["U1"]));
        state.set_scope(Scope::Project(project.clone()));
        let next = ProjectName::new("next").unwrap();
        state.forget(&project, Some(next.clone()));
        assert!(state.now.selection.is_empty());
        assert_eq!(state.now.scope, Scope::System(next.clone()));
        state.forget(&next, None);
        assert_eq!(state.now.scope, Scope::default());
    }

    #[test]
    fn a_return_holds_for_the_next_frame_only() {
        let mut state = State::default();
        state.select(items(&["U1"]));
        let before = state.now.clone();
        let there = Arc::new(items(&["U2"]).into_iter().collect());
        state.go_back_to(Scope::default(), there);
        assert!(!state.now.is_return);
        assert_ne!(state.now.selected, before.selected);
        assert!(state.end_frame(), "the views have to draw the place");
        assert!(state.now.is_return);
        assert!(!state.end_frame());
        assert!(!state.now.is_return);
    }

    #[test]
    fn a_selection_of_the_same_items_counts_again() {
        let mut state = State::default();
        state.select(items(&["U1"]));
        let first = state.now.clone();
        state.select(items(&["U1"]));
        assert_eq!(state.now.selection, first.selection);
        assert_ne!(state.now.selected, first.selected);
    }
}
