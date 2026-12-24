//! The one question before a project or the app closes while a program works.

use super::Preset;
use crate::session::Session;
use better_erc::workspace::ProjectName;
use egui::{Context, Id, ViewportCommand};
use std::collections::BTreeSet;
use ve_theme::{ActionButton, Dialog, DialogOutcome};

const WIDTH: f32 = 420.0;

/// What waits for the answer
#[derive(Clone, Debug, Default)]
pub(crate) struct Question {
    /// The projects to close
    projects: BTreeSet<ProjectName>,
    /// The window is to close
    window: bool,
    /// The person said that the window may close: it is not asked again
    is_confirmed: bool,
    /// What had the keyboard before the dialog, from its first frame until it has it back
    keyboard: Option<Option<Id>>,
}

#[derive(Clone, Copy)]
enum Answer {
    Keep,
    End,
}

impl Question {
    /// Asks before `project` closes
    pub(crate) fn add(&mut self, project: ProjectName) {
        self.projects.insert(project);
    }

    fn is_open(&self) -> bool {
        self.window || !self.projects.is_empty()
    }
}

/// Holds the window back while a program works, and shows the question. Called once per frame.
pub(crate) fn show(ctx: &Context, session: &Session) {
    let agents = session.agents();
    let working = agents.working();
    let is_closing = ctx.input(|i| i.viewport().close_requested());
    let question = agents.question(|question| {
        if is_closing && !working.is_empty() && !question.is_confirmed {
            question.window = true;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        if question.is_open() && question.keyboard.is_none() {
            question.keyboard = Some(ctx.memory(|memory| memory.focused()));
        }
        question.clone()
    });
    if !question.is_open() {
        if let Some(keyboard) = question.keyboard {
            give_back(ctx, session, keyboard);
        }
        return;
    }
    let title = match (question.window, question.projects.first()) {
        (false, Some(project)) if question.projects.len() == 1 => format!("Close {project}?"),
        (false, _) => "Close the projects?".to_owned(),
        (true, _) => format!("Close {}?", crate::TITLE),
    };
    let concerned: Vec<String> = working
        .iter()
        .filter(|(project, _)| question.window || question.projects.contains(project))
        .map(|(project, preset)| line(project, *preset))
        .collect();
    let outcome = Dialog::new("agents-work", title)
        .width(WIDTH)
        .show(ctx, |ui, answers| {
            if concerned.is_empty() {
                ui.label("The programs of the Agent page have ended meanwhile.");
            }
            for line in &concerned {
                ui.label(line);
            }
            let keep = ActionButton::new("Keep open", "Close nothing; the programs go on");
            answers.button(keep, Answer::Keep);
            let end = ActionButton::new(
                "End and close",
                "Hang up, as closing a terminal does, and kill what still works after 3 s",
            );
            answers.button(end.danger(), Answer::End);
        });
    let Some(outcome) = outcome else { return };
    let is_end = matches!(outcome, DialogOutcome::Answer(Answer::End));
    agents.question(|asked| {
        *asked = Question {
            is_confirmed: is_end && question.window,
            keyboard: question.keyboard.filter(|_| !is_end),
            ..Question::default()
        }
    });
    if !is_end {
        ctx.request_repaint();
        return;
    }
    for project in &question.projects {
        session.close(project);
    }
    if question.window {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

/// Gives `keyboard` its focus back. egui takes it from every widget under a dialog, also in the frame after its last one.
fn give_back(ctx: &Context, session: &Session, keyboard: Option<Id>) {
    if ctx.memory(|memory| memory.top_modal_layer().is_some()) {
        ctx.request_repaint();
        return;
    }
    if let Some(id) = keyboard {
        ctx.memory_mut(|memory| memory.request_focus(id));
    }
    session
        .agents()
        .question(|question| question.keyboard = None);
}

fn line(project: &ProjectName, preset: Preset) -> String {
    let program = match preset {
        Preset::Claude | Preset::Codex => preset.title(),
        Preset::Shell => "A shell",
        Preset::Command => "A command",
    };
    format!("{program} works in {project}.")
}
