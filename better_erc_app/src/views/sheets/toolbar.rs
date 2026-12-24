//! The tool in use, and the controls to choose another, to undo and to redo.

use super::editing::{Editing, Turn};
use crate::session::Request;
use better_erc::edit::Tool;
use better_erc::edit::tools::{LabelTool, MoveTool, SelectTool, WireTool};
use egui::{Button, Ui};
use ve_theme::ActionButton;

/// Makes a tool as it is before its first event
type Make = fn() -> Box<dyn Tool>;

/// The tools that change the sheet, with what each does
const CHANGING: [(Make, &str); 3] = [
    (
        boxed::<MoveTool>,
        "Drag a field to another place. The middle button moves the sheet.",
    ),
    (boxed::<WireTool>, "Draw a wire from click to click"),
    (boxed::<LabelTool>, "Place a net label with a click"),
];

fn boxed<T: Tool + Default + 'static>() -> Box<dyn Tool> {
    Box::new(T::default())
}

/// The tool in use
#[derive(Debug)]
pub(super) struct Toolbar {
    tool: Box<dyn Tool>,
}

impl Default for Toolbar {
    fn default() -> Toolbar {
        Toolbar {
            tool: boxed::<SelectTool>(),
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

    /// The controls, in the row with Fit. A tool that changes the sheet is off while the sheet cannot be changed, and
    /// one in use then makes room for the select tool.
    pub(super) fn show(&mut self, ui: &mut Ui, editing: &mut Editing, out: &mut Vec<Request>) {
        let off = editing.off();
        let select = boxed::<SelectTool>();
        let is_select = self.tool.name() == select.name();
        if off.is_some() && !is_select {
            self.finish();
        }
        let help = "Click an item to select it, drag to move the sheet";
        self.choice(ui, (select, help), None);
        for (make, help) in CHANGING {
            self.choice(ui, (make(), help), off.as_deref());
        }
        ui.separator();
        for turn in Turn::BOTH {
            let help = match editing.name(turn) {
                Some(name) => format!("{}: {name}", turn.help()),
                None => turn.help().to_owned(),
            };
            let button = ActionButton::new(turn.label(), help)
                .key(ui.ctx().format_shortcut(&turn.shortcut()))
                .disabled_because(editing.turn_off(turn));
            if ui.add(button).clicked() {
                editing.turn(turn, out);
                // The step starts with the next frame
                ui.ctx().request_repaint();
            }
        }
        ui.separator();
    }

    /// The button of a tool; `off` is why it cannot be used
    fn choice(&mut self, ui: &mut Ui, (tool, help): (Box<dyn Tool>, &str), off: Option<&str>) {
        let is_used = self.tool.name() == tool.name();
        let button = ui.add_enabled(off.is_none(), Button::selectable(is_used, tool.name()));
        let button = button.on_hover_text(help);
        let button = match off {
            Some(why) => button.on_disabled_hover_text(why),
            None => button,
        };
        if button.clicked() && !is_used {
            self.tool.cancel();
            self.tool = tool;
        }
    }
}
