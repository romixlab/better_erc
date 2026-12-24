//! What the person does on the canvas, as events of a tool with places on the sheet.

use super::shapes::place;
use better_erc::edit::{Event, Key, Modifiers, Pointer};
use egui::{PointerButton, Response, Ui};
use paint_canvas::Sight;

/// How far from the pointer something still counts as touched, screen points
const REACH: f64 = 4.0;

/// The keys that tools may use
const KEYS: [(egui::Key, Key); 5] = [
    (egui::Key::Escape, Key::Escape),
    (egui::Key::Enter, Key::Enter),
    (egui::Key::Delete, Key::Delete),
    (egui::Key::Backspace, Key::Delete),
    (egui::Key::R, Key::Letter('r')),
];

/// [`REACH`] in nanometres on the sheet
pub(super) fn reach(sight: &Sight) -> i64 {
    (REACH * sight.world_per_point()) as i64
}

/// The events of this frame, in the order they happened. `uses_drag` is the tool's.
pub(super) fn of(ui: &Ui, response: &Response, sight: &Sight, uses_drag: bool) -> Vec<Event> {
    let modifiers = ui.input(|i| Modifiers {
        shift: i.modifiers.shift,
        ctrl: i.modifiers.command,
        alt: i.modifiers.alt,
    });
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
        if uses_drag {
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
    // A key typed into a field is the field's
    if response.hovered() && ui.memory(|m| m.focused()).is_none_or(|f| f == response.id) {
        let pressed = |key| ui.input(|i| i.key_pressed(key));
        let keys = KEYS.iter().filter(|(key, _)| pressed(*key));
        events.extend(keys.map(|(_, key)| Event::Key(*key, modifiers)));
    }
    events
}
