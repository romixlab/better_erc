//! The pie menus on the buttons of the 3D mouse. A tap of the left button goes back, of the right one forward. Held, the
//! left button has the pages, the right one what the page does with its drawing, and both together the other pages.
//!
//! The slots are the shell's actions, with the names and the keys of the menus. One that cannot be used now is there
//! with its reason.

use super::hand::{Aimed, Wish};
use crate::pages::{self, Page};
use egui::{Context, Id};
use ve_basics::actions::Actions;
use ve_spacemouse::{PieMenu, Slot};
use ve_theme::icons::ph;

/// The actions of the navigation
const BACK: &str = "go.back";
const FORWARD: &str = "go.forward";

/// The pages on the left button, clockwise from the top
const PAGES: [Page; 8] = [
    Page::Findings,
    Page::Sheets,
    Page::Blocks,
    Page::Power,
    Page::Buses,
    Page::Nets,
    Page::Parts,
    Page::Trace,
];

/// The other pages, on both buttons
const OTHER_PAGES: [Page; 7] = [
    Page::States,
    Page::Boards,
    Page::Mcu,
    Page::Calc,
    Page::Compare,
    Page::Review,
    Page::Agent,
];

/// What a slot does
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// An action of the shell, by its id
    Shell(&'static str),
    /// Something with the drawing on this canvas
    Drawing(Id, Wish),
}

pub(super) fn menu(ctx: &Context, actions: &Actions, aimed: &Aimed) -> PieMenu<Act> {
    let shell = |id, name: &str, icon| Some(shell(ctx, actions, (id, name, icon)));
    let page = |p: Page| shell(p.action(), p.title(), p.icon());
    let mut ring_right = vec![Some(fit(aimed))];
    ring_right.extend(offers(aimed).map(Some));
    ring_right.push(shell(pages::PANEL, "Page panel", ph::SIDEBAR_SIMPLE));
    ring_right.push(shell(ve_app::RIGHT_PANEL, "Right panel", ph::SIDEBAR));
    PieMenu {
        center_left: shell(BACK, "Back", ph::ARROW_LEFT),
        center_right: shell(FORWARD, "Forward", ph::ARROW_RIGHT),
        ring_left: PAGES.into_iter().map(page).collect(),
        ring_right,
        ring_both: OTHER_PAGES.into_iter().map(page).collect(),
        ..PieMenu::default()
    }
}

/// An action of the shell with its first key; `name` is for a window that does not have it
fn shell(
    ctx: &Context,
    actions: &Actions,
    (id, name, icon): (&'static str, &str, &str),
) -> Slot<Act> {
    let Some(state) = actions.get(id) else {
        return Slot::new(name, icon, Act::Shell(id)).disabled("This window does not have it");
    };
    let title = state.action.title();
    let label = match state.keys.first() {
        Some(key) => format!("{title} · {}", key.label(ctx)),
        None => title.to_owned(),
    };
    let slot = Slot::new(label, icon, Act::Shell(id));
    match state.enabled {
        Ok(()) => slot,
        Err(why) => slot.disabled(why),
    }
}

fn fit(aimed: &Aimed) -> Slot<Act> {
    // Without a drawing the slot is off, and its action is never done
    let on = aimed.on.unwrap_or(Id::NULL);
    Slot::new("Fit", ph::ARROWS_OUT, Act::Drawing(on, Wish::Fit)).disabled_if(
        aimed.on.is_none(),
        "No sheet or diagram is on the screen: open a page with one",
    )
}

fn offers(aimed: &Aimed) -> impl Iterator<Item = Slot<Act>> {
    let on = aimed.on.into_iter();
    on.flat_map(move |on| aimed.offers.iter().map(move |offer| (on, offer)))
        .map(|(on, offer)| Slot {
            disabled: offer.off.clone(),
            ..Slot::new(
                offer.name.as_str(),
                offer.icon,
                Act::Drawing(on, Wish::Offer(offer.name.clone())),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::super::hand::Offer;
    use super::*;
    use ve_basics::actions::Action;

    fn labels(ring: &[Option<Slot<Act>>]) -> Vec<&str> {
        let slots = ring.iter().map(|s| s.as_ref().expect("no free slot"));
        slots.map(|s| s.label.as_str()).collect()
    }

    #[test]
    fn every_page_is_in_one_ring() {
        for page in Page::ALL {
            let slots = PAGES.iter().chain(&OTHER_PAGES);
            let count = slots.filter(|p| **p == page).count();
            assert_eq!(count, 1, "{}", page.title());
        }
    }

    #[test]
    fn a_slot_has_the_name_the_key_and_the_reason_of_its_action() {
        let mut actions = Actions::from_list(pages::actions().chain([
            Action::new(BACK, "Back").keys(&["Alt+Left"]),
            Action::new(FORWARD, "Forward"),
        ]));
        actions.set_enabled(FORWARD, Err("Nothing to go forward to".into()));
        let ctx = Context::default();
        let menu = menu(&ctx, &actions, &Aimed::default());

        let back = menu.center_left.expect("Back");
        assert_eq!(back.action, Act::Shell(BACK));
        assert!(back.label.starts_with("Back · "), "{}", back.label);
        assert_eq!(back.disabled, None);
        let forward = menu.center_right.expect("Forward");
        assert_eq!(forward.label, "Forward");
        assert_eq!(
            forward.disabled.as_deref(),
            Some("Nothing to go forward to")
        );
        assert!(labels(&menu.ring_left)[0].starts_with("Findings"));
        let right = menu.ring_right.iter().flatten().last().expect("a slot");
        assert_eq!(
            right.disabled.as_deref(),
            Some("This window does not have it")
        );
    }

    #[test]
    fn the_drawing_of_the_page_brings_its_own_slots() {
        let ctx = Context::default();
        let actions = Actions::from_list(pages::actions());
        let none = menu(&ctx, &actions, &Aimed::default());
        let none = none.ring_right[0].as_ref().expect("Fit");
        assert!(none.disabled.is_some(), "there is nothing to fit");

        let on = Id::unique("a sheet");
        let offer = Offer {
            name: "Undo".to_owned(),
            icon: "",
            off: Some("nothing to undo".to_owned()),
        };
        let aimed = Aimed {
            on: Some(on),
            offers: vec![offer],
        };
        let menu = menu(&ctx, &actions, &aimed);
        assert_eq!(labels(&menu.ring_right)[..2], ["Fit", "Undo"]);
        let slots: Vec<_> = menu.ring_right.iter().flatten().collect();
        assert_eq!(slots[0].action, Act::Drawing(on, Wish::Fit));
        assert_eq!(slots[0].disabled, None);
        assert_eq!(slots[1].disabled.as_deref(), Some("nothing to undo"));
    }
}
