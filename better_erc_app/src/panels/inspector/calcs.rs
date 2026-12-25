//! The calculations a part takes part in, from the answer the Calculations page shows.

use super::parts::long_list;
use crate::session::{CalcEntry, Request, Session};
use crate::views::{CalcQuery, Sections, members};
use better_erc::workspace::ItemRef;
use egui::{Label, Ui};
use std::sync::Arc;
use ve_theme::{ActionButton, UiExt};

/// The entries about the selected part, found again when the answer or the part changes
#[derive(Debug, Default)]
pub(super) struct Calcs {
    last: Option<Arc<Sections>>,
    found: Option<Found>,
}

#[derive(Debug)]
struct Found {
    part: ItemRef,
    of: Arc<Sections>,
    /// The calculation and the entry in it
    entries: Vec<(usize, usize)>,
}

impl Calcs {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        session: &Session,
        part: &ItemRef,
        out: &mut Vec<Request>,
    ) {
        let scope = session.focus().scope;
        // The question of a Calculations page without inputs of its own, so that both share the answer
        let reply = session
            .ask(&scope, &CalcQuery::default())
            .or_last(&mut self.last);
        if let Some(error) = &reply.error {
            ui.muted_label(format!("The calculations are not known: {error}"));
        }
        let Some(sections) = reply.value else {
            if reply.pending {
                ui.muted_label("Working out the calculations");
            }
            return;
        };
        let is_known = |f: &Found| f.part == *part && Arc::ptr_eq(&f.of, &sections);
        if !self.found.as_ref().is_some_and(is_known) {
            self.found = Some(Found {
                part: part.clone(),
                entries: entries_of(&sections, part),
                of: sections.clone(),
            });
        }
        let entries = self.found.iter().flat_map(|f| f.entries.iter().copied());
        let entries: Vec<(usize, usize)> = entries.collect();
        list(ui, &sections, &entries, out);
    }
}

fn entries_of(sections: &Sections, part: &ItemRef) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (at, section) in sections.iter().enumerate() {
        let entries = section.entries.iter().enumerate();
        let own = entries.filter(|(_, entry)| {
            let mut subjects = entry.entry.subjects.iter();
            subjects.any(|s| s.named.item == *part || s.members.contains(part))
        });
        out.extend(own.map(|(entry, _)| (at, entry)));
    }
    out
}

fn list(ui: &mut Ui, sections: &Sections, entries: &[(usize, usize)], out: &mut Vec<Request>) {
    if entries.is_empty() {
        ui.muted_label("No calculation has this part in it.");
        return;
    }
    let help = "The circuits berc works out that the part is in, each with its first figure";
    long_list("Calculations", entries.len(), help).show(ui, |ui| {
        for (section, entry) in entries {
            let section = &sections[*section];
            let entry = &section.entries[*entry];
            let title = format!("{}: {}", section.name, entry.entry.title);
            let help = "Opens it on the Calculations page";
            if ui.add(ActionButton::new(title, help)).clicked() {
                out.push(Request::OpenCalc(CalcEntry {
                    calculation: section.name.clone(),
                    title: entry.entry.title.clone(),
                    about: members(entry),
                }));
            }
            if let Some(figure) = entry.entry.figures.first() {
                let text = format!("{}: {}", figure.name, figure.value.show());
                let label = ui.add(Label::new(text).wrap());
                label.on_hover_text(figure.value.reason().unwrap_or(&figure.help));
            }
        }
    });
}
