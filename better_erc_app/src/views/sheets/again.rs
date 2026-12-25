//! What one more click selects, in words, where several things lie on each other.

use better_erc::edit::{Again, Target};
use egui::Response;
use ve_theme::UiExt;

/// Shows it at the pointer, under the tooltip of what the pointer is on
pub(super) fn show(response: &Response, again: Option<&Again>) {
    let Some(again) = again.filter(|_| !response.is_pointer_button_down_on()) else {
        return;
    };
    response.clone().on_hover_ui_at_pointer(|ui| {
        ui.muted_label(text(again));
    });
}

fn text(again: &Again) -> String {
    let what = match again.hit.target {
        Target::Part | Target::Field if again.hit.field.is_none() => "part",
        Target::Part | Target::Field => {
            let field = again.hit.field.as_deref().unwrap_or_default();
            return format!(
                "{} selects the field {field} of {}",
                click(again),
                again.hit.name
            );
        }
        Target::Pin => "pin",
        Target::Net => "net",
        Target::Sheet => "sheet",
        // The text of a finding is too long to be its name
        Target::Finding => return format!("{} selects what the finding is about", click(again)),
        // Its name says what it is
        Target::Drawing => return format!("{} selects the {}", click(again), again.hit.name),
    };
    format!("{} selects the {what} {}", click(again), again.hit.name)
}

fn click(again: &Again) -> &'static str {
    match again.is_next {
        true => "The next click here",
        false => "A second click here",
    }
}
