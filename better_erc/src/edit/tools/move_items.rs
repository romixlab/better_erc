//! The tool that moves items and fields.

use crate::edit::{Effect, Event, Surroundings, Tool};

/// Drags the selected items, or a single field, to another place. It has no states so far and does nothing.
#[derive(Clone, Debug, Default)]
pub struct MoveTool;

impl Tool for MoveTool {
    fn name(&self) -> &'static str {
        "Move"
    }

    fn uses_drag(&self) -> bool {
        true
    }

    fn event(&mut self, _event: Event, _on: &Surroundings<'_>) -> Vec<Effect> {
        Vec::new()
    }
}
