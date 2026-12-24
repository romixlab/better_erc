//! The tool that draws wires.

use crate::edit::{Effect, Event, Surroundings, Tool};

/// Draws wires from click to click. It has no states so far and does nothing.
#[derive(Clone, Debug, Default)]
pub struct WireTool;

impl Tool for WireTool {
    fn name(&self) -> &'static str {
        "Wire"
    }

    fn uses_drag(&self) -> bool {
        false
    }

    fn event(&mut self, _event: Event, _on: &Surroundings<'_>) -> Vec<Effect> {
        Vec::new()
    }
}
