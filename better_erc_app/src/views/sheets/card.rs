//! The card about the thing under the pointer, a part of its tooltip (`VIEW-60`).

use super::facts::Facts;
use egui::Ui;
use ve_theme::props;

/// Draws the facts, each beside its name; nothing without any
pub(super) fn show(ui: &mut Ui, facts: &Facts) {
    if facts.rows.is_empty() {
        return;
    }
    props::Facts::new("sheet card").show(ui, |rows| {
        for fact in &facts.rows {
            rows.row(fact.name, |ui| ui.label(&fact.value));
        }
    });
}
