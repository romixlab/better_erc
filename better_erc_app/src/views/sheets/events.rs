//! What the person does on the canvas, as events of a tool with places on the sheet.

use super::shapes::place;
use better_erc::edit::{Event, Key, Modifiers, Pointer, Tool};
use egui::{PointerButton, Pos2, Response, Ui};
use paint_canvas::Sight;

/// How far from the pointer something still counts as touched, screen points
const REACH: f64 = 4.0;

/// The keys that tools may use
const KEYS: [(egui::Key, Key); 5] = [
    (egui::Key::Escape, Key::Escape),
    (egui::Key::Enter, Key::Enter),
    (egui::Key::Delete, Key::Delete),
    (egui::Key::Backspace, Key::Backspace),
    (egui::Key::R, Key::Letter('r')),
];

/// [`REACH`] in nanometres on the sheet
pub(super) fn reach(sight: &Sight) -> i64 {
    (REACH * sight.world_per_point()) as i64
}

/// What the canvas remembers of the first button between frames
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Press {
    /// Where the button went down: a click is meant there, also when the pointer moved a little before it went up
    from: Option<Pos2>,
    /// A drag with Shift is on, which is the tool's
    is_shift_drag: bool,
    /// The last press was on this canvas and not beside it: Escape is for it, wherever the pointer is
    is_last: bool,
}

impl Press {
    /// Follows the button. Call it in every frame, before the canvas looks.
    pub(super) fn follow(&mut self, ui: &Ui, response: &Response, tool: &dyn Tool) {
        let is_down = response.is_pointer_button_down_on();
        if ui.input(|i| i.pointer.any_pressed()) {
            self.is_last = is_down;
        }
        if is_down {
            self.from = ui.input(|i| i.pointer.press_origin());
        } else if !response.clicked() {
            self.from = None;
        }
        if response.drag_started_by(PointerButton::Primary) {
            self.is_shift_drag = tool.uses_shift_drag() && ui.input(|i| i.modifiers.shift);
        } else if !response.dragged() && !response.drag_stopped() {
            self.is_shift_drag = false;
        }
    }

    /// Whether the drags of the first button are the tool's now, and do not move the sheet
    pub(super) fn is_of_tool(&self, tool: &dyn Tool) -> bool {
        tool.uses_drag() || self.is_shift_drag
    }
}

/// The events of this frame for a tool: the pointer's, then the keys in the order they were pressed
pub(super) fn of(
    ui: &Ui,
    response: &Response,
    (sight, press): (&Sight, &mut Press),
    tool: &dyn Tool,
) -> Vec<Event> {
    let modifiers = ui.input(|i| held(i.modifiers));
    let pointer = |at| Pointer {
        at: place(sight.to_world(at)),
        reach: reach(sight),
        modifiers,
    };
    let mut events = Vec::new();
    match response.hover_pos() {
        Some(at) => events.push(Event::Move(pointer(at))),
        None => events.push(Event::Leave),
    }
    if let Some(at) = response.interact_pointer_pos() {
        if press.is_of_tool(tool) {
            let first = PointerButton::Primary;
            if response.drag_started_by(first) {
                let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
                events.push(Event::DragStart(pointer(from)));
            }
            if response.dragged_by(first) {
                events.push(Event::Drag(pointer(at)));
            }
            if response.drag_stopped_by(first) {
                events.push(Event::DragEnd(pointer(at)));
            }
        }
        let at = match response.clicked() {
            true => press.from.take().unwrap_or(at),
            false => at,
        };
        if response.clicked() {
            events.push(Event::Click(pointer(at)));
        }
        if response.double_clicked() {
            events.push(Event::DoubleClick(pointer(at)));
        }
    }
    // A key typed into a field is the field's. Text may come before the pointer is back from the tool's button.
    let listens = response.hovered() || tool.takes_text();
    if ui.memory(|m| m.focused()).is_none_or(|f| f == response.id) {
        let mut keys = ui.input(|i| typed(&i.events, tool.takes_text()));
        let is_heard =
            |e: &Event| listens || (press.is_last && matches!(e, Event::Key(Key::Escape, _)));
        keys.retain(is_heard);
        events.extend(keys);
    }
    events
}

fn held(modifiers: egui::Modifiers) -> Modifiers {
    Modifiers {
        shift: modifiers.shift,
        ctrl: modifiers.command,
        alt: modifiers.alt,
    }
}

/// What was typed: as characters and the keys that are none while the tool takes text, else as keys
fn typed(events: &[egui::Event], takes_text: bool) -> Vec<Event> {
    let mut out = Vec::new();
    for event in events {
        match event {
            egui::Event::Text(text) if takes_text => {
                let characters = text.chars().filter(|c| !c.is_control());
                out.extend(characters.map(Event::Typed));
            }
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let key = KEYS.iter().find(|(k, _)| k == key).map(|(_, key)| *key);
                let key = key.filter(|k| !(takes_text && matches!(k, Key::Letter(_))));
                out.extend(key.map(|key| Event::Key(key, held(*modifiers))));
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// `R` and Backspace as the window sends them: a letter is a key and a text
    fn r_and_backspace() -> [egui::Event; 3] {
        [
            press(egui::Key::R),
            egui::Event::Text("R".into()),
            press(egui::Key::Backspace),
        ]
    }

    #[test]
    fn a_tool_that_takes_text_gets_characters_and_no_letter_keys() {
        let backspace = Event::Key(Key::Backspace, Modifiers::default());
        assert_eq!(
            typed(&r_and_backspace(), true),
            [Event::Typed('R'), backspace]
        );
    }

    #[test]
    fn another_tool_gets_keys_and_no_characters() {
        let key = |key| Event::Key(key, Modifiers::default());
        assert_eq!(
            typed(&r_and_backspace(), false),
            [key(Key::Letter('r')), key(Key::Backspace)]
        );
    }
}
