//! The tool in use, and the controls to choose another.

use super::editing::Editing;
use crate::session::Request;
use better_erc::edit::Tool;
use better_erc::edit::tools::SelectTool;
use egui::Ui;

/// The tool in use
#[derive(Debug)]
pub(super) struct Toolbar {
    tool: Box<dyn Tool>,
}

impl Default for Toolbar {
    fn default() -> Toolbar {
        Toolbar {
            tool: Box::new(SelectTool),
        }
    }
}

impl Toolbar {
    pub(super) fn tool(&mut self) -> &mut dyn Tool {
        &mut *self.tool
    }

    /// Goes back to the select tool
    pub(super) fn finish(&mut self) {
        *self = Toolbar::default();
    }

    /// The controls, in the row with Fit. There is one tool so far, and nothing to choose.
    pub(super) fn show(&mut self, _ui: &mut Ui, _editing: &mut Editing, _out: &mut Vec<Request>) {}
}
