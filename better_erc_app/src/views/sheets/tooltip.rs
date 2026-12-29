//! What the pointer is on, in words.

use super::card;
use super::changes::Change;
use super::facts::Facts;
use better_erc::edit::{Hit, Target};
use better_erc::workspace::Item;
use egui::{Label, Response};
use ve_theme::UiExt;

/// Shows the name of an item and what it is, or the text of a finding, at the pointer once it rests. There is none while
/// a button is held: an open tooltip would follow a drag and name all it passes.
///
/// `power` is why the part is off, or why berc cannot tell; `None` for one that has its supply. For a net it is what its
/// glow says.
/// `changes` are those since the older revision that are marked there, also where only the older sheet had something.
/// `facts` are those about the item, `None` until they are known.
pub(super) fn show(
    response: &Response,
    hit: Option<&Hit>,
    power: Option<&str>,
    changes: &[&Change],
    facts: Option<&Facts>,
) {
    if response.is_pointer_button_down_on() || (hit.is_none() && changes.is_empty()) {
        return;
    }
    response.clone().on_hover_ui_at_pointer(|ui| {
        ui.set_max_width(ui.spacing().tooltip_width);
        if let Some(hit) = hit {
            ui.label(&hit.name);
            if let Some(about) = about(hit) {
                ui.muted_label(about);
            }
            if let Some(why) = power.filter(|_| matches!(hit.target, Target::Part | Target::Net)) {
                ui.add(Label::new(why).wrap());
            }
            if let Some(facts) = facts {
                card::show(ui, facts);
            }
        }
        for change in changes {
            ui.add(Label::new(change.title()).wrap());
            for what in &change.what {
                ui.add(Label::new(what).wrap());
            }
        }
    });
}

/// What kind of thing it is, or why it stands for nothing in the design; `None` for a finding, whose text says it all
fn about(hit: &Hit) -> Option<String> {
    // A bus without a net has only itself: a drawn thing, which says nothing of the design
    let is_known = (hit.items.iter()).any(|i| !matches!(i.item, Item::Drawn { .. }));
    let text = match hit.target {
        Target::Finding => return None,
        Target::Drawing => "Drawing only: it stands for no part, pin, net or sheet",
        Target::Part if is_known => "Part",
        Target::Field if is_known => {
            let field = hit.field.as_deref();
            return Some(field.map_or_else(|| "Field".into(), |f| format!("Field {f}")));
        }
        Target::Part | Target::Field => "Not known: the design has no part for this symbol",
        Target::Pin if is_known => "Pin",
        Target::Pin => "Not known: the design has no such pin",
        Target::Net if is_known => "Net",
        Target::Net => "Not known: the design has no net here",
        Target::Sheet if is_known => "Sheet",
        Target::Sheet => "Not known: the design has no sheet for this symbol",
    };
    Some(text.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::model::geometry::Rect;
    use better_erc::model::layout::Pt;

    fn hit(target: Target, items: &[&str]) -> Hit {
        let at = Pt::new(0, 0);
        Hit {
            target,
            name: "R1".into(),
            items: items.iter().map(|i| i.parse().unwrap()).collect(),
            id: None,
            field: None,
            rect: Rect::of(at, at),
        }
    }

    #[test]
    fn a_known_item_says_its_kind_and_an_unknown_one_why() {
        let says = |target, items: &[&str]| about(&hit(target, items)).unwrap();
        assert_eq!(says(Target::Part, &["p:b/R1"]), "Part");
        let why = says(Target::Net, &[]);
        assert_eq!(why, "Not known: the design has no net here");
        let label = says(Target::Net, &["p:b/drawn:/:label:1"]);
        assert_eq!(label, why);
    }

    #[test]
    fn a_field_says_which_it_is() {
        let field = Hit {
            field: Some("Value".into()),
            ..hit(Target::Field, &["p:b/R1"])
        };
        assert_eq!(about(&field).unwrap(), "Field Value");
    }

    #[test]
    fn a_finding_has_only_its_text() {
        assert_eq!(about(&hit(Target::Finding, &["p:b/R1"])), None);
    }
}
