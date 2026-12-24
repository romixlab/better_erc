//! The Agent page: a coding agent, a shell or a typed command in a terminal, in the folder of the design in front.
//!
//! The programs belong to the session (`crate::agent`), so this view asks no [`crate::session::Query`]: it draws the
//! place of the project in front, `start.rs` while nothing was started there, else the terminal. It saves nothing.

mod start;

use crate::agent::{Launch, Place, Running, Slot, outcome};
use crate::session::{Request, Session};
use better_erc::workspace::{ProjectInfo, ProjectName};
use start::StartPage;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ve_app::prelude::*;
use ve_pty::End;
use ve_terminal::{NoLinks, Target, TerminalView};
use ve_theme::{ActionButton, EmptyAction, EmptyState, Tone, UiExt};

const OPEN: &str = "open";
const HERE: &str = "here";
const AGAIN: &str = "again";
const OTHER: &str = "other";

/// A program in the folder of the design in front
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentView {
    #[serde(skip)]
    kept: Kept,
}

/// What the view keeps between frames; none of it is saved
#[derive(Default)]
struct Kept {
    start: StartPage,
    screen: Option<TerminalView>,
    /// The program drawn last, and this tile's id with it
    shown: Option<(Arc<Running>, Id)>,
    /// Whether the screen was drawn since the last [`Widget::logic`]
    is_drawn: bool,
    folder: Option<(PathBuf, PathBuf)>,
}

impl Drop for Kept {
    fn drop(&mut self) {
        self.let_go();
    }
}

#[typetag::serde(name = "agent")]
impl Widget for AgentView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Agent"
    }

    fn logic(&mut self, _cx: &Context) {
        if !std::mem::take(&mut self.kept.is_drawn) {
            self.kept.let_go();
        }
    }

    fn moved(&mut self, _ctx: &egui::Context) {
        if let Some(screen) = &mut self.kept.screen {
            screen.moved();
        }
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let projects = session.workspace().projects();
        let scope = session.focus().scope;
        let front = projects.iter().find(|p| scope.project() == Some(&p.name));
        ui.push_id(id, |ui| match front {
            Some(project) => self.kept.show(ui, &session, project, id),
            None => no_design(ui, &session, projects.is_empty()),
        });
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "A coding agent, a shell or a command in the folder of the design in front, one for each open \
                    design. It goes on while another page shows and ends when its design or the app closes."
                .into(),
            ..FrameSpec::default()
        }
    }
}

/// The page without a design in front
fn no_design(ui: &mut Ui, session: &Session, is_nothing_open: bool) {
    if !is_nothing_open {
        let _nothing_to_click = EmptyState::new("No design is in front")
            .text("A program starts in the folder of one design: choose the tab of a project.")
            .show(ui);
        return;
    }
    let shown = EmptyState::new("No project is open")
        .text("A coding agent or a shell runs here, in the folder of a design.")
        .action(EmptyAction::new(
            OPEN,
            "Open…",
            "Open design files, each in a tab of its own",
        ))
        .show(ui);
    if shown.clicked.is_some() {
        session.apply([Request::OpenFiles]);
    }
}

impl Kept {
    fn show(&mut self, ui: &mut Ui, session: &Session, project: &ProjectInfo, id: Id) {
        let folder = self.folder_of(&project.path);
        let slot = session.agents().slot(&project.name);
        if !matches!(slot, Some(Slot::Running(_))) {
            self.let_go();
        }
        let launch = match slot {
            None => self.start.show(ui, session, &folder),
            Some(Slot::Starting(_, launch)) => {
                ui.muted_label(format!("Starting {}…", launch.preset.title()));
                None
            }
            Some(Slot::Failed(launch, why)) => failed(ui, session, (&project.name, &launch), &why),
            Some(Slot::Running(running)) => {
                self.running(ui, session, (&project.name, &folder), (&running, id))
            }
        };
        if let Some(launch) = launch {
            let place = Place {
                project: project.name.clone(),
                folder,
                repainter: session.repainter(),
                session: session.downgrade(),
                speaker: session.speaker(),
            };
            session.agents().start(place, launch);
        }
    }

    /// The folder of the design at `path`; the disk is asked when the design changes
    fn folder_of(&mut self, path: &Path) -> PathBuf {
        if let Some((of, folder)) = &self.folder
            && of == path
        {
            return folder.clone();
        }
        let folder = match path.parent() {
            Some(parent) if !path.is_dir() => parent.to_owned(),
            _ => path.to_owned(),
        };
        self.folder = Some((path.to_owned(), folder.clone()));
        folder
    }

    /// The screen is not drawn now: its program hears that the keyboard went, and another tile may take it
    fn let_go(&mut self) {
        let Some((running, id)) = self.shown.take() else {
            return;
        };
        if let Some(screen) = &mut self.screen {
            // A lost report of the keyboard changes nothing for the person
            running.send(&screen.hidden()).ok();
        }
        running.release(id);
    }

    /// The terminal under its line; what starts in its place, if the person asked for something
    fn running(
        &mut self,
        ui: &mut Ui,
        session: &Session,
        (project, folder): (&ProjectName, &Path),
        (running, id): (&Arc<Running>, Id),
    ) -> Option<Launch> {
        let is_shown = matches!(&self.shown, Some((shown, _)) if Arc::ptr_eq(shown, running));
        if !is_shown {
            self.let_go();
        }
        if !running.take(id) {
            let shown = EmptyState::new("The program of this design shows in another tile")
                .action(EmptyAction::new(
                    HERE,
                    "Show it here",
                    "The other tile lets go of it",
                ))
                .show(ui);
            if shown.clicked.is_some() {
                running.seize(id);
            }
            self.shown = None;
            return None;
        }
        let end = running.end();
        let launch = head(ui, session, project, (running, folder, end.as_ref()));
        let screen = self
            .screen
            .get_or_insert_with(|| TerminalView::new(("agent", id)));
        if !is_shown {
            self.shown = Some((running.clone(), id));
            // A program that was started a moment ago is the one the person wants to type into
            if end.is_none() {
                screen.focus(ui.ctx());
            }
        }
        self.is_drawn = true;
        // The keys are the app's again once nothing reads them
        screen.set_read_only(end.is_some());
        let answer = screen.show(ui, &running.terminal, &NoLinks);
        if let Some(size) = answer.resized {
            running.resize(size);
        }
        running.hear(answer.reports);
        if let Err(why) = running.send(&answer.bytes) {
            session.apply([Request::Refuse(why.to_owned())]);
        }
        if let Some(text) = running.take_clipboard() {
            ui.ctx().copy_text(text);
        }
        if let Some(link) = answer.link
            && link.is_clicked
            && let Target::Web(address) = link.target
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(address));
        }
        launch
    }
}

/// The line over the terminal: what runs where, and what can be done with it
fn head(
    ui: &mut Ui,
    session: &Session,
    project: &ProjectName,
    (running, folder, end): (&Running, &Path, Option<&End>),
) -> Option<Launch> {
    let launch = &running.launch;
    ui.horizontal_wrapped(|ui| {
        let title = running.title();
        let name = ui.label(launch.preset.title());
        if let Some(title) = title {
            name.on_hover_text(title);
        }
        let Some(end) = end else {
            ui.badge("works", Tone::Accent, "The program goes on while another page shows");
            let stop = ActionButton::new(
                "End",
                "Hang up, as closing a terminal does, and kill the program when it still works after 3 s",
            );
            if ui.add(stop).clicked() {
                running.hang_up();
            }
            ui.muted_label(folder.display().to_string());
            return None;
        };
        let tone = match end {
            End::Code(0) => Tone::Neutral,
            _ => Tone::Warn,
        };
        ui.badge(outcome(end), tone, "Its text stays until something else starts here");
        let started = again(ui, session, project, launch);
        ui.muted_label(folder.display().to_string());
        started
    })
    .inner
}

/// The buttons under an ended program or one that did not start
fn again(ui: &mut Ui, session: &Session, project: &ProjectName, launch: &Launch) -> Option<Launch> {
    let why_not = (!launch.preset.has_conversations()).then(|| {
        format!(
            "A {} has no conversation: start it again",
            launch.preset.title().to_lowercase()
        )
    });
    let resume = ActionButton::new("Resume", "Go on with the agent's last conversation here");
    if ui.add(resume.disabled_because(why_not)).clicked() {
        return Some(launch.resumed());
    }
    let anew = ActionButton::new(
        "Start again",
        "Start the same program with a new conversation",
    );
    if ui.add(anew).clicked() {
        return anew_or_say(session, launch);
    }
    let other = ActionButton::new(
        "Another program",
        "Back to the start page; the text here goes",
    );
    if ui.add(other).clicked() {
        session.agents().clear(project);
    }
    None
}

fn anew_or_say(session: &Session, launch: &Launch) -> Option<Launch> {
    match Launch::new(launch.preset, launch.typed.clone()) {
        Ok(launch) => Some(launch),
        Err(why) => {
            session.apply([Request::Refuse(why)]);
            None
        }
    }
}

/// A program that did not start, and why
fn failed(
    ui: &mut Ui,
    session: &Session,
    (project, launch): (&ProjectName, &Launch),
    why: &str,
) -> Option<Launch> {
    let shown = EmptyState::new(format!("{} did not start", launch.preset.title()))
        .text(why)
        .action(EmptyAction::new(
            AGAIN,
            "Start again",
            "Try the same program once more",
        ))
        .action(EmptyAction::new(
            OTHER,
            "Another program",
            "Back to the start page",
        ))
        .show(ui);
    match shown.clicked.as_deref() {
        Some(AGAIN) => anew_or_say(session, launch),
        Some(_) => {
            session.agents().clear(project);
            None
        }
        None => None,
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Agent",
    group_path: "",
    tags: &["agent", "claude", "codex", "shell", "terminal", "command"],
    spawn_fn: || Box::<AgentView>::default(),
});
