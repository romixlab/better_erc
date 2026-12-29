//! The tool in use, and the controls to choose another, to undo and to redo.

use super::editing::{Change, Editing, Off, Turn};
use crate::puck;
use crate::session::{Request, Session};
use better_erc::edit::tools::{LabelTool, MoveTool, SelectTool, WireTool};
use better_erc::edit::{Again, Effect, Event, Pointer, Preview, Surroundings, Target, Tool};
use egui::{Button, Ui};
use ve_theme::ActionButton;
use ve_theme::icons::ph;

/// Makes a tool as it is before its first event
type Make = fn() -> Box<dyn Tool>;

/// The tools that change the sheet, with the icon of each, what it does and the change its file has to take
const CHANGING: [(Make, &str, &str, Change); 3] = [
    (
        boxed::<MoveInFile>,
        ph::ARROWS_OUT_CARDINAL,
        "Drag a field to another place. The middle button moves the sheet.",
        Change::MovedFields,
    ),
    (
        boxed::<WireTool>,
        ph::LINE_SEGMENT,
        "Draw a wire from click to click",
        Change::NewItems,
    ),
    (
        boxed::<LabelTool>,
        ph::TAG,
        "Place a net label with a click",
        Change::NewItems,
    ),
];

/// The move tool, which refuses at its start the drag of an item that the file does not take
#[derive(Debug, Default)]
struct MoveInFile(MoveTool);

impl Tool for MoveInFile {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn uses_drag(&self) -> bool {
        self.0.uses_drag()
    }

    fn again(&self, at: Pointer, on: &Surroundings<'_>) -> Option<Again> {
        self.0.again(at, on)
    }

    fn event(&mut self, event: Event, on: &Surroundings<'_>) -> Vec<Effect> {
        if let Event::DragStart(p) = event
            && let Some(why) = Change::MovedItems.off()
            && let Some(hit) = on.hits.hit(p.at, p.reach)
            // The tool itself refuses the mark of a finding
            && !matches!(hit.target, Target::Field | Target::Finding)
        {
            // Without a start the rest of the drag does nothing
            self.0.cancel();
            return vec![Effect::Refuse(format!("Move {}: {why}", hit.name))];
        }
        self.0.event(event, on)
    }

    fn preview(&self) -> Preview {
        self.0.preview()
    }

    fn cancel(&mut self) {
        self.0.cancel();
    }
}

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

    /// Gives an event to the tool. One that begins a change is refused while the sheet on screen cannot be changed, so
    /// that none begins at a place that is not in the file any more.
    pub(super) fn event(
        &mut self,
        event: Event,
        on: &Surroundings<'_>,
        editing: &Editing,
    ) -> Vec<Effect> {
        let begins = match event {
            Event::DragStart(_) => self.tool.uses_drag(),
            Event::Click(_) | Event::DoubleClick(_) => !self.tool.uses_drag() && !self.is_select(),
            _ => false,
        };
        match editing.off() {
            Some(off) if begins => {
                let why = format!("{}: {}", self.tool.name(), off.why());
                vec![Effect::Refuse(why)]
            }
            _ => self.tool.event(event, on),
        }
    }

    fn is_select(&self) -> bool {
        self.tool.name() == SelectTool::NAME
    }

    /// Goes back to the select tool
    pub(super) fn finish(&mut self) {
        *self = Toolbar::default();
    }

    /// The controls, in the row with Fit. A tool that changes the sheet is off while the sheet cannot be changed. One
    /// in use then makes room for the select tool, but stays while a change is only being written and read again.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (session, editing): (&Session, &mut Editing),
        out: &mut Vec<Request>,
    ) {
        let off = editing.off();
        if matches!(off, Some(Off::Cannot(_))) && !self.is_select() {
            self.finish();
        }
        let select = boxed::<SelectTool>();
        let help = "Click an item to select it, and again for what lies under it. Drag to move the sheet, with Shift to select in a \
                    frame: to the right what is whole in it, to the left also what it touches.";
        self.choice(ui, (select, ph::CURSOR, help), None);
        for (make, icon, help, change) in CHANGING {
            let off = change
                .off()
                .or_else(|| Some(off.as_ref()?.why().to_owned()));
            self.choice(ui, (make(), icon, help), off.as_deref());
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
            let icon = match turn {
                Turn::Undo => ph::ARROW_COUNTER_CLOCKWISE,
                Turn::Redo => ph::ARROW_CLOCKWISE,
            };
            let off = editing.turn_off(turn);
            let is_picked = puck::offer(ui, (turn.label(), icon), off.as_deref());
            if ui.add(button).clicked() || is_picked {
                editing.turn(turn, session, out);
                // The controls are off from the next frame on
                ui.ctx().request_repaint();
            }
        }
        ui.separator();
    }

    /// The button of a tool, which a pie menu of the 3D mouse has too; `off` is why it cannot be used
    fn choice(
        &mut self,
        ui: &mut Ui,
        (tool, icon, help): (Box<dyn Tool>, &'static str, &str),
        off: Option<&str>,
    ) {
        let is_used = self.tool.name() == tool.name();
        let button = ui.add_enabled(off.is_none(), Button::selectable(is_used, tool.name()));
        let button = button.on_hover_text(help);
        let button = match off {
            Some(why) => button.on_disabled_hover_text(why),
            None => button,
        };
        let is_picked = puck::offer(ui, (tool.name(), icon), off);
        if (button.clicked() || is_picked) && !is_used {
            self.tool.cancel();
            self.tool = tool;
        }
    }
}
