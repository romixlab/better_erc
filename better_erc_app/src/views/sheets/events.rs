//! What the person does on the canvas, as events of a tool with places on the sheet.

use super::shapes::place;
use better_erc::edit::{Event, Key, Modifiers, Pointer, Tool};
use egui::{PointerButton, Response, Ui};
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

/// The events of this frame for a tool: the pointer's, then the keys in the order they were pressed
pub(super) fn of(ui: &Ui, response: &Response, sight: &Sight, tool: &dyn Tool) -> Vec<Event> {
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
        if tool.uses_drag() {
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
        if response.clicked() {
            events.push(Event::Click(pointer(at)));
        }
        if response.double_clicked() {
            events.push(Event::DoubleClick(pointer(at)));
        }
    }
    // A key typed into a field is the field's. Text may come before the pointer is back from the tool's button.
    let listens = response.hovered() || tool.takes_text();
    if listens && ui.memory(|m| m.focused()).is_none_or(|f| f == response.id) {
        ui.input(|i| events.extend(typed(&i.events, tool.takes_text())));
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
