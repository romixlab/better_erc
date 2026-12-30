//! The right panel: what is selected, with its pins, nets and findings, and what each value comes from. Its query
//! (`query.rs`) and the pieces of its sections (`parts.rs`) are shared with the card of the Sheets page (VIEW-60).

mod board;
mod calcs;
mod circuit;
mod drawn;
mod harness;
mod net;
mod part;
pub(crate) mod parts;
mod pin;
mod pin_words;
pub(crate) mod query;
mod sheet;
mod signal;
pub(crate) mod source;

use crate::draw;
use crate::item_findings;
use crate::session::{Focus, Reply, Request, Session};
use better_erc::workspace::Scope;
use calcs::Calcs;
use egui::Ui;
use query::{Brief, Detail, DetailQuery, Details, Sums, What};
use std::sync::Arc;
use ve_theme::loading::SkeletonRows;
use ve_theme::props::notice;
use ve_theme::{EmptyState, Tone, UiExt};

const SKELETON_ROWS: usize = 6;

/// The right panel
#[derive(Debug, Default)]
pub(crate) struct Inspector {
    last: Option<Arc<Details>>,
    calcs: Calcs,
}

impl Inspector {
    pub(crate) fn show(&mut self, ui: &mut Ui, session: &Session) {
        let focus = session.focus();
        if focus.selection.is_empty() {
            self.last = None;
            let _nothing_to_click = EmptyState::new("Nothing is selected")
                .text("Click the name of a part, a pin or a net in any view.")
                .show(ui);
            return;
        }
        let query = DetailQuery(focus.selection.iter().cloned().collect());
        let details = session
            .ask(&Scope::Workspace, &query)
            .or_last(&mut self.last);
        let mut out = Vec::new();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let calcs = &mut self.calcs;
                show_details(ui, (session, &focus), &details, calcs, &mut out);
            });
        session.apply(out);
    }
}

fn show_details(
    ui: &mut Ui,
    (session, focus): (&Session, &Focus),
    details: &Reply<Details>,
    calcs: &mut Calcs,
    out: &mut Vec<Request>,
) {
    if let Some(error) = &details.error {
        notice(ui, Tone::Crit, error.as_str());
    }
    match details.value.as_deref() {
        Some(Details::One(detail)) => one(ui, (session, focus), detail, calcs, out),
        Some(Details::Several(briefs, sums)) => {
            if briefs.iter().all(|b| b.kind == "net") {
                harness::show(ui, (session, focus), out);
            }
            several(ui, focus, (briefs, sums), out);
        }
        None if details.pending => {
            ui.add(SkeletonRows::new(SKELETON_ROWS).waiting_for("Reading the selected items"));
        }
        None => {}
    }
}

fn one(
    ui: &mut Ui,
    (session, focus): (&Session, &Focus),
    detail: &Detail,
    calcs: &mut Calcs,
    out: &mut Vec<Request>,
) {
    match &detail.what {
        What::Net(net, more) => {
            net::show(ui, focus, net, more, out);
            parts::gap(ui);
            harness::show(ui, (session, focus), out);
        }
        What::Part(part, more) => {
            part::show(ui, focus, part, more, out);
            if more.facts.as_ref().is_some_and(|f| f.has_roles) {
                calcs.show(ui, session, &part.row.part.item, out);
            }
        }
        What::Pin(pin, more) => pin::show(ui, focus, pin, more, out),
        What::Sheet(own) => sheet::show(ui, focus, own, out),
        What::Board(board) => board::show(ui, board),
        What::Drawn(own) => {
            drawn::show(ui, focus, own, out);
            return;
        }
        What::Other(name) => parts::title(ui, (name, None), "item", ""),
        What::Gone(name) => {
            parts::title(ui, (name, None), "item", "");
            ui.muted_label("The design has this item no more.");
            return;
        }
    }
    drawn::clicked(ui, focus, &detail.drawn, out);
    parts::gap(ui);
    item_findings::show(ui, focus, &detail.findings, out);
    if let What::Part(_, more) = &detail.what {
        part::fields(ui, more);
    }
}

/// What several items come to: parts by value, and the net their pins share
fn sums(ui: &mut Ui, focus: &Focus, sums: &Sums, out: &mut Vec<Request>) {
    if let Some(net) = &sums.shared {
        ui.horizontal(|ui| {
            ui.label("All on");
            draw::name(ui, focus, net, &[], out);
        });
    } else if sums.is_apart {
        ui.muted_label("The pins are not on one net.");
    }
    if sums.parts.is_empty() {
        return;
    }
    let help = "The selected parts by class and value";
    parts::long_list("By value", sums.parts.len(), help).show(ui, |ui| {
        for (value, parts) in &sums.parts {
            let value = match value.as_str() {
                "" => "without a class or value",
                value => value,
            };
            ui.label(format!("{} x {value}", parts.len()));
            draw::names(ui, focus, parts.iter().map(|part| (part, &[][..])), out);
        }
    });
}

/// Which items are selected: a click on one selects it alone
fn several(ui: &mut Ui, focus: &Focus, (briefs, total): (&[Brief], &Sums), out: &mut Vec<Request>) {
    let help = "Click one to see its details";
    ui.section_header(format!("{} items selected", briefs.len()), help);
    ui.muted_label(help);
    sums(ui, focus, total, out);
    for brief in briefs {
        parts::row(
            ui,
            2,
            |ui| {
                draw::name(ui, focus, &brief.named, &brief.members, out);
                parts::muted_cut(ui, &brief.about);
            },
            |ui| {
                ui.muted_label(brief.kind);
            },
        );
    }
}
