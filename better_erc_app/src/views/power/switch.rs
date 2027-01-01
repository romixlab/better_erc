//! What a click on a switch does: it turns that switch and keeps the others, from a menu when several switches could be
//! meant.

use super::diagram::Asked;
use super::query::{Click, PowerMap};
use crate::session::{Request, StateChange};
use crate::views::states::words;
use better_erc::workspace::states::{SwitchKey, SwitchSet};
use egui::{Id, Pos2, Ui};
use ve_theme::UiExt;

/// The menu of the switches a click can mean
#[derive(Debug, Default)]
pub(in crate::views) struct Menu {
    open: Option<(Asked, Pos2)>,
}

impl Menu {
    /// Turns the switch of a click at `at`, or opens the menu there; why not when the click asks for nothing. `maps`:
    /// those the click is in.
    pub(in crate::views) fn ask(
        &mut self,
        (asked, maps): (&Asked, &[PowerMap]),
        at: Pos2,
        out: &mut Vec<Request>,
    ) -> Option<String> {
        let change = match &asked.click {
            Click::Turn(switches) => match switches.as_slice() {
                [one] => StateChange::Toggle(one.clone()),
                _ => {
                    self.open = Some((asked.clone(), at));
                    return None;
                }
            },
            Click::PutBack(keys) => {
                let changed = maps.get(asked.map).map(|m| &m.state.changed);
                let stay = changed.into_iter().flatten();
                let stay: SwitchSet = stay.filter(|k| !keys.contains(k)).cloned().collect();
                StateChange::Switches(stay)
            }
            Click::Nothing(why) => {
                return Some(format!("{} cannot be switched off: {why}", asked.rail));
            }
        };
        out.push(Request::State(asked.project.clone(), change));
        None
    }

    pub(in crate::views) fn show(
        &mut self,
        ui: &mut Ui,
        maps: &[PowerMap],
        out: &mut Vec<Request>,
    ) {
        let Some((asked, at)) = &self.open else {
            return;
        };
        let Click::Turn(switches) = &asked.click else {
            return;
        };
        let map = maps.get(asked.map);
        let is_changed = |key: &SwitchKey| map.is_some_and(|m| m.state.changed.contains(key));
        let mut is_open = true;
        let id = Id::unique(("power switch menu", &asked.rail));
        egui::Popup::new(id, ui.ctx().clone(), *at, ui.layer_id())
            .open_bool(&mut is_open)
            .show(|ui| {
                ui.muted_label(format!("What takes {} down", asked.rail));
                for key in switches {
                    let is_changed = is_changed(key);
                    let turned = if is_changed {
                        words::usual(key)
                    } else {
                        words::changed(key)
                    };
                    let row = ui.selectable_label(false, turned);
                    let takes = map.and_then(|m| m.switches.iter().find(|s| s.key == *key));
                    let row = match takes {
                        Some(takes) if !is_changed && !takes.rails.is_empty() => {
                            let rails: Vec<String> =
                                takes.rails.iter().map(|r| words::rail(r)).collect();
                            row.on_hover_text(format!("Takes down {}", rails.join(", ")))
                        }
                        _ => row,
                    };
                    if row.clicked() {
                        let change = StateChange::Toggle(key.clone());
                        out.push(Request::State(asked.project.clone(), change));
                        ui.close();
                    }
                }
            });
        if !is_open {
            self.open = None;
        }
    }
}
