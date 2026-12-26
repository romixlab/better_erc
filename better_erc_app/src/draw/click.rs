use egui::{PointerButton, Ui};

/// Whether this click is the second of a double click on the same item; `last` keeps the item clicked before
pub fn is_double<T: PartialEq>(ui: &Ui, last: &mut Option<T>, item: Option<T>) -> bool {
    let is_second = item.is_some() && *last == item;
    *last = item;
    is_second && ui.input(|i| i.pointer.button_double_clicked(PointerButton::Primary))
}
