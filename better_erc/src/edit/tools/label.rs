//! The tool that places labels.

use crate::edit::{Effect, Event, Surroundings, Tool};

/// Places a label where the pointer is. It has no states so far and does nothing.
#[derive(Clone, Debug, Default)]
pub struct LabelTool;

impl Tool for LabelTool {
    fn name(&self) -> &'static str {
        "Label"
    }

    fn uses_drag(&self) -> bool {
        false
    }

    fn event(&mut self, _event: Event, _on: &Surroundings<'_>) -> Vec<Effect> {
        Vec::new()
    }
}
