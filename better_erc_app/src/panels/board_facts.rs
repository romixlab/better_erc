//! The dialog that states what kind of board a project is, as `[intent]` of its project file (CFG-15).

use crate::session::{Request, Session};
use better_erc::checks::project_file::edit::Edit;
use better_erc::checks::project_file::stated_facts::{PowerSource, StatedFacts, Word};
use better_erc::workspace::ProjectName;
use egui::{Context, Grid, Id, Ui};
use std::collections::BTreeSet;
use ve_theme::props::Segmented;
use ve_theme::{ActionButton, Dialog, DialogOutcome, Tone, UiExt};

const WIDTH: f32 = 620.0;
const CHANGES_WIDTH: f32 = 480.0;

const ABOUT: &str = "The checks follow these facts: some findings become one severity lower, some limits tighter or \
                     more generous. A finding that can mean damage keeps its severity, and none goes away. What is \
                     not stated changes nothing.";
/// What each key changes, under its choice
const STAGE: &str = "A study: findings about the count of different parts, part numbers and conveniences are one \
                     severity lower. The other two change nothing today.";
const HOST: &str = "Yes: missing protection, reset parts and drivers are one severity lower at the connectors to \
                    the host. A linked board is judged with its real parts.";
const POWER: &str =
    "The current the leakage checks accept: more with the mains, USB or another supply alone.";
const LEAKAGE: &str = "The current the leakage checks accept, whatever the power. Very low, with a battery: a missing \
                       LED on a rail is one severity lower.";
const MOUNTING: &str =
    "The mix of mounting types is one severity lower. A part mounted another way is a finding.";

const NOT_STATED: &str = "The project file says nothing about it, and nothing changes";

/// The dialog, while one is open
#[derive(Default)]
pub(crate) struct FactsDialog {
    draft: Option<Draft>,
    openings: u64,
}

struct Draft {
    project: ProjectName,
    /// What the project file said when the dialog opened
    given: StatedFacts,
    facts: StatedFacts,
}

#[derive(Clone, Copy)]
enum Answer {
    Cancel,
    Save,
}

impl FactsDialog {
    /// Opens the dialog of a project whose project file can be read; the tab's menu says why it cannot open else
    pub(crate) fn open(&mut self, session: &Session, project: ProjectName) {
        let Some(given) = stated(session, &project) else {
            return;
        };
        self.openings += 1;
        self.draft = Some(Draft {
            project,
            facts: given.clone(),
            given,
        });
    }

    /// Draws the open dialog over the window
    pub(crate) fn show(&mut self, ctx: &Context, session: &Session) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let id = Id::unique(("board facts", self.openings));
        let why_not = draft.problem(session);
        let title = format!("Board facts of {}", draft.project);
        let asked = Dialog::new(id, title)
            .width(WIDTH)
            .show(ctx, |ui, answers| {
                ui.muted_label(ABOUT);
                ui.add_space(8.0);
                draft.rows(ui);
                if let Some(why) = &why_not {
                    ui.add_space(8.0);
                    ui.badge("not now", Tone::Neutral, "Why Save is off");
                    ui.label(why);
                }
                let cancel = ActionButton::new("Cancel", "Leaves the project file as it is");
                answers.button(cancel, Answer::Cancel);
                let save = ActionButton::new("Save", "Writes the facts to the project file");
                answers.button(save.disabled_because(why_not.clone()), Answer::Save);
            });
        match asked {
            None => self.draft = Some(draft),
            Some(DialogOutcome::Answer(Answer::Save)) => {
                let edits = vec![Edit::Facts(draft.facts)];
                session.apply([Request::Edit(draft.project, edits)]);
            }
            Some(DialogOutcome::Answer(Answer::Cancel) | DialogOutcome::Dismissed) => {}
        }
    }
}

impl Draft {
    fn rows(&mut self, ui: &mut Ui) {
        let facts = &mut self.facts;
        Grid::new("board facts").num_columns(2).show(ui, |ui| {
            ui.label("Stage")
                .on_hover_text("How far the design is from a product");
            choice(ui, "stage", &mut facts.stage);
            changes(ui, STAGE);
            ui.label("Host board")
                .on_hover_text("Whether another board supplies, drives and protects this one");
            Segmented::new(&mut facts.host_board)
                .item(None, "Not stated", NOT_STATED)
                .item(
                    Some(true),
                    "Yes",
                    "Another board supplies, drives and protects this one",
                )
                .item(Some(false), "No", "The board stands by itself")
                .id_salt("host board")
                .show(ui);
            changes(ui, HOST);
            ui.label("Power")
                .on_hover_text("Where the board's power comes from: every source it can have");
            ui.horizontal_wrapped(|ui| sources(ui, &mut facts.power));
            changes(ui, POWER);
            ui.label("Leakage")
                .on_hover_text("How much the board may draw at rest");
            choice(ui, "leakage", &mut facts.leakage);
            changes(ui, LEAKAGE);
            ui.label("Mounting")
                .on_hover_text("How the parts are mounted");
            choice(ui, "mounting", &mut facts.mounting);
            changes(ui, MOUNTING);
        });
    }

    /// Why the facts cannot be saved now
    fn problem(&self, session: &Session) -> Option<String> {
        match stated(session, &self.project) {
            None => Some(format!("{} is not open, or cannot be read", self.project)),
            Some(now) if now != self.given => Some(
                "The project file says something else now: cancel, and open the dialog again"
                    .to_owned(),
            ),
            Some(_) if self.facts == self.given => Some("Nothing is changed".to_owned()),
            Some(_) => None,
        }
    }
}

/// Ends the row of a key, with what the key changes in the row below
fn changes(ui: &mut Ui, text: &str) {
    ui.end_row();
    ui.label("");
    ui.vertical(|ui| {
        ui.set_width(CHANGES_WIDTH);
        ui.muted_label(text);
        ui.add_space(8.0);
    });
    ui.end_row();
}

/// What the project file of a project states; `None` for a project that is not read
fn stated(session: &Session, project: &ProjectName) -> Option<StatedFacts> {
    let snapshot = session.workspace().snapshot(project)?;
    let file = snapshot.project_file.as_ref();
    Some(file.map(|f| f.config.intent.facts()).unwrap_or_default())
}

/// One of the words of a fact, or none
fn choice<T: Word>(ui: &mut Ui, key: &'static str, value: &mut Option<T>) {
    let mut words = Segmented::new(value).item(None, "Not stated", NOT_STATED);
    for word in T::ALL {
        words = words.item(Some(*word), label(*word), word.about());
    }
    words.id_salt(key).show(ui);
}

/// A check for each source of power; none checked is not stated
fn sources(ui: &mut Ui, power: &mut Option<BTreeSet<PowerSource>>) {
    let mut chosen = power.take().unwrap_or_default();
    for source in PowerSource::ALL {
        let mut is_chosen = chosen.contains(source);
        ui.check(&mut is_chosen, label(*source))
            .on_hover_text(source.about());
        match is_chosen {
            true => chosen.insert(*source),
            false => chosen.remove(source),
        };
    }
    *power = (!chosen.is_empty()).then_some(chosen);
}

/// The word as a person reads it: `Very low` for `very_low`
fn label<T: Word>(word: T) -> String {
    let text = word.name().replace('_', " ");
    let text = text
        .replace("smd", "SMD")
        .replace("tht", "THT")
        .replace("usb", "USB");
    let mut letters = text.chars();
    let first = letters.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}
