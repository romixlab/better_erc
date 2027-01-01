//! The start page: what can run in the folder of the design.

use crate::agent::{Launch, Preset, Programs, split};
use crate::session::{Request, Session};
use egui::{Id, Key, TextEdit, Ui};
use std::path::Path;
use ve_theme::props::notice;
use ve_theme::{ActionButton, Tone, UiExt};

/// The name a screen reader and a test find the field by
const COMMAND: &str = "Command line";
const COMMAND_CHARS_MAX: usize = 4096;
const COMMAND_WIDTH: f32 = 360.0;

/// The start page's state. The line stays in memory only: it may hold a password.
#[derive(Default)]
pub(super) struct StartPage {
    typed: String,
}

impl StartPage {
    /// Draws the page; what the person wants to start
    pub(super) fn show(&mut self, ui: &mut Ui, session: &Session, folder: &Path) -> Option<Launch> {
        ui.section_header("Start a program", "It runs in a terminal on this page");
        ui.muted_label(format!("In {}", folder.display()));
        let Some(programs) = session.agents().programs(session.repainter()) else {
            ui.muted_label("Looking for the programs, with the environment of your login shell…");
            return None;
        };
        if let Some(why) = &programs.fallback {
            let text = format!(
                "The programs get the environment of this app, as {why}. A program may miss folders of PATH."
            );
            notice(ui, Tone::Warn, text);
        }
        let gap = ui.tokens().space.m;
        let mut asked = None;
        for preset in Preset::ALL {
            ui.add_space(gap);
            asked = asked.or(match preset {
                Preset::Command => self.command(ui),
                _ => row(ui, preset, &programs),
            });
        }
        ui.add_space(gap);
        let again = ActionButton::new(
            "Search again",
            "Look for the programs once more, as after an install",
        );
        if ui.add(again).clicked() {
            session.agents().look_again(session.repainter());
        }
        match asked? {
            Ok(launch) => Some(launch),
            Err(why) => {
                session.apply([Request::Refuse(why)]);
                None
            }
        }
    }

    /// The row with a line to type
    fn command(&mut self, ui: &mut Ui) -> Option<Result<Launch, String>> {
        let words = split(&self.typed);
        let is_asked = ui
            .horizontal_wrapped(|ui| {
                let why_not = words.as_ref().err().map(ToString::to_string);
                let is_ready = why_not.is_none();
                let start = ActionButton::new("Start command", Preset::Command.summary());
                let is_clicked = ui.add(start.disabled_because(why_not)).clicked();
                let edit = TextEdit::singleline(&mut self.typed)
                    .id(Id::unique("agent-command").with(ui.scope_id()))
                    .desired_width(COMMAND_WIDTH)
                    .char_limit(COMMAND_CHARS_MAX)
                    .hint_text("program argument \"argument with spaces\"");
                let field = ui.add(edit);
                ui.ctx()
                    .accesskit_node_builder(field.id, |node| node.set_label(COMMAND));
                let is_entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                is_clicked || is_entered && is_ready
            })
            .inner;
        ui.muted_label(Preset::Command.summary());
        match words {
            Ok(words) if is_asked => Some(Launch::new(Preset::Command, words)),
            _ => None,
        }
    }
}

/// The row of a program that is searched
fn row(ui: &mut Ui, preset: Preset, programs: &Programs) -> Option<Result<Launch, String>> {
    let missing = programs.missing(preset);
    let title = preset.title();
    let asked = ui
        .horizontal_wrapped(|ui| {
            let start = ActionButton::new(format!("Start {title}"), preset.summary());
            if ui.add(start.disabled_because(missing.clone())).clicked() {
                return Some(Launch::new(preset, Vec::new()));
            }
            if !preset.has_conversations() {
                return None;
            }
            let resume = ActionButton::new(
                format!("Resume {title}…"),
                "Pick an earlier conversation from the agent's own list",
            );
            let is_picked = ui.add(resume.disabled_because(missing.clone())).clicked();
            is_picked.then(|| Ok(Launch::pick(preset)))
        })
        .inner;
    match missing {
        Some(why) => notice(ui, Tone::Warn, why),
        None => ui.muted_label(preset.summary()),
    };
    asked
}
