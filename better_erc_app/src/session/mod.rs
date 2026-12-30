//! What every view shares: the open projects, the selection and the hover, and the answers of the queries. It sits
//! in the shell's [`Context`]; a view takes it with [`Session::of`].
//!
//! | Need | Call |
//! |---|---|
//! | The rows of a query | [`Session::ask`] with a [`Query`] |
//! | What is selected or hovered, the shared scope | [`Session::focus`] |
//! | What a page is filtered by | [`Session::filters`] |
//! | Which board has which colour | [`Session::board_colours`] |
//! | To change something | [`Session::apply`] with [`Request`]s |
//! | The projects and their state | [`Session::workspace`] |
//! | The steps back and forward | `history.rs` |
//! | The boards of a design as projects | `linked.rs` |

mod answers;
mod board_colours;
mod bridge;
mod calc;
mod datasheet;
mod edit;
mod focus;
mod history;
mod linked;
mod page_filters;
mod request;
mod saved;
mod state;
mod theme;
mod trace;

pub use answers::{AnswerOptions, Query, Reply};
pub use board_colours::BoardColours;
pub(crate) use board_colours::board_of;
use bridge::Bridge;
pub(crate) use bridge::{Bar, reload_asked};
pub use calc::CalcEntry;
pub use datasheet::LibraryCommand;
pub use focus::{Focus, ViewScope};
pub(crate) use history::Way;
pub(crate) use linked::LinkedTabs;
pub use page_filters::{FilteredPage, GroupFilter, PageFilter, PageFilters};
pub use request::Request;
pub use saved::SavedProject;
pub(crate) use saved::{
    load, load_open_linked, load_page_panel, save, save_open_linked, save_page_panel,
};
pub use state::StateChange;
pub use theme::SheetTheme;

use crate::agent::{AgentOptions, Agents};
use crate::pages::Page;
use crate::views::sheets::SheetFiles;
use better_erc::OpenOptions;
use better_erc::diff::revision::Revision;
use better_erc::kicad::settings;
use better_erc::workspace::states::ProjectState;
use better_erc::workspace::{
    Events, ItemRef, OpenSpec, ProjectName, Scope, Workspace, WorkspaceOptions,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::thread::JoinHandle;
use ve_app::prelude::Context;
use ve_basics::Repainter;
use ve_dash::Message;

/// How the session works; the defaults are the app's, tests give their own
#[derive(Clone, Debug)]
pub struct SessionOptions {
    /// How the workspace loads and watches
    pub workspace: WorkspaceOptions,
    /// The settings every design is opened with
    pub open: OpenOptions,
    /// KiCad's colour theme, for the sheets
    pub sheet_theme: SheetTheme,
    /// How the views' queries are answered
    pub answers: AnswerOptions,
    /// How the Agent page finds and starts programs
    pub agent: AgentOptions,
    /// What opens a datasheet
    pub library: LibraryCommand,
    /// Whether the boards that a design links open as projects of their own, until the person sets it
    pub open_linked: bool,
}

impl Default for SessionOptions {
    fn default() -> SessionOptions {
        SessionOptions {
            workspace: WorkspaceOptions::default(),
            open: OpenOptions {
                // Texts measured in the font KiCad draws them in
                kicad_font: settings::default_font(),
                path_vars: settings::path_vars(),
                ..OpenOptions::default()
            },
            sheet_theme: SheetTheme::Settings(settings::dirs()),
            answers: AnswerOptions::default(),
            agent: AgentOptions::default(),
            library: LibraryCommand::default(),
            open_linked: true,
        }
    }
}

/// The app's shared state; a clone is the same session
#[derive(Clone, Debug)]
pub struct Session(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    workspace: Workspace,
    open: OpenOptions,
    sheet_theme: theme::State,
    opened: Mutex<BTreeMap<ProjectName, Opened>>,
    focus: Mutex<focus::State>,
    /// The boards in the order they were first seen
    board_colours: Mutex<board_colours::State>,
    answers: answers::Answers,
    /// The sheet files that are changed, with their undo lists
    sheet_files: SheetFiles,
    agents: Agents,
    trace: Mutex<trace::State>,
    /// Where the person was
    history: Mutex<history::State>,
    /// The calculation a view asked for
    calc: Mutex<Option<CalcEntry>>,
    library: LibraryCommand,
    /// A view asked for the dialog that opens files
    open_files: Mutex<bool>,
    /// The page an agent asked for
    page: Mutex<Option<Page>>,
    /// The chip whose circuit a view asked for in a tile
    circuit: Mutex<Option<ItemRef>>,
    /// A page with a panel shows it, not the list of pages
    page_panel: Mutex<bool>,
    /// The boards that a design links open as projects
    open_linked: Mutex<bool>,
    /// Wakes the window, once there is one; the shell keeps its context
    repainter: OnceLock<Repainter>,
    /// What shows the workspace's events, once there is a window and until [`Session::end`]
    bridge: Arc<Mutex<Option<Bridge>>>,
    /// The thread that reads the events
    reader: Mutex<Option<JoinHandle<()>>>,
}

/// What the workspace does not give back of a project
#[derive(Clone, Debug, Default)]
struct Opened {
    others: Vec<PathBuf>,
    /// The state of the last session, until the project is loaded and can take it
    state: ProjectState,
    /// What its pages are filtered by
    filters: PageFilters,
    /// What the Compare page compares it with
    older: Option<Revision>,
    /// What it has to do with the boards that designs link
    links: linked::Links,
}

/// The lock, also after a panic in another holder: every change under these locks is a single step
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Session {
    /// A session without projects, and the events of its workspace
    pub(crate) fn new(options: SessionOptions) -> (Session, Events) {
        let (workspace, events) = Workspace::new(options.workspace);
        let session = Session(Arc::new(Inner {
            workspace,
            open: options.open,
            sheet_theme: theme::State::new(options.sheet_theme),
            opened: Mutex::default(),
            focus: Mutex::default(),
            board_colours: Mutex::default(),
            answers: answers::Answers::new(options.answers),
            sheet_files: SheetFiles::default(),
            agents: Agents::new(options.agent),
            trace: Mutex::default(),
            history: Mutex::default(),
            calc: Mutex::default(),
            library: options.library,
            open_files: Mutex::default(),
            page: Mutex::default(),
            circuit: Mutex::default(),
            page_panel: Mutex::new(true),
            open_linked: Mutex::new(options.open_linked),
            repainter: OnceLock::new(),
            bridge: Arc::default(),
            reader: Mutex::default(),
        }));
        (session, events)
    }

    /// The session of the shell's context
    ///
    /// # Panics
    ///
    /// The context is not one of this app ([`Session::context`]).
    pub fn of(cx: &Context) -> Session {
        let user = cx.user.blocking_read();
        user.downcast_ref::<Session>()
            .expect("the app puts its session into the context")
            .clone()
    }

    /// The shell's context with this session in it
    pub fn context(&self) -> Context {
        Context::new(Box::new(self.clone()))
    }

    /// The open projects, their snapshots and queries
    pub fn workspace(&self) -> &Workspace {
        &self.0.workspace
    }

    /// The programs of the Agent page
    pub(crate) fn agents(&self) -> &Agents {
        &self.0.agents
    }

    /// Opens the design at `path`, with the `others` of a design whose files were picked one by one; it loads on the
    /// workspace's threads
    pub fn open(&self, path: PathBuf, others: Vec<PathBuf>) -> ProjectName {
        self.note_step();
        if others.is_empty()
            && let Some(name) = self.take_over(&path)
        {
            return name;
        }
        self.reopen(SavedProject {
            path,
            others,
            in_front: true,
            ..SavedProject::default()
        })
    }

    /// Opens a project as an earlier session had it. The first one stays in front until one comes that was.
    pub fn reopen(&self, saved: SavedProject) -> ProjectName {
        let is_in_front = saved.in_front || self.focus().scope.project().is_none();
        self.add(saved, is_in_front)
    }

    /// Opens a project, in front of the others or behind them
    fn add(&self, saved: SavedProject, is_in_front: bool) -> ProjectName {
        // A path of the command line stays right when the next start is in another directory
        let absolute = |p: PathBuf| std::path::absolute(&p).unwrap_or(p);
        let others: Vec<PathBuf> = saved.others.into_iter().map(absolute).collect();
        let path = absolute(saved.path);
        let links = linked::Links::new(&path, saved.offered, saved.opened_by);
        let spec = OpenSpec {
            others: others.clone(),
            name: saved.name,
            open: self.0.open.clone(),
            ..OpenSpec::new(path)
        };
        // Held over the open, so that the load's event finds the entry
        let mut opened = lock(&self.0.opened);
        let name = self.0.workspace.open(spec);
        opened.entry(name.clone()).or_insert(Opened {
            others,
            state: saved.state,
            filters: saved.filters,
            older: saved.older,
            links,
        });
        if is_in_front {
            lock(&self.0.focus).set_scope(Scope::System(name.clone()));
        }
        name
    }

    /// The older revision that the project `scope` is about is compared with; for all projects at once, that of the
    /// project in front. `None`: none was chosen.
    pub fn compared_with(&self, scope: &Scope) -> Option<Revision> {
        let front = self.focus().scope;
        let project = scope.project().or(front.project())?;
        lock(&self.0.opened).get(project)?.older.clone()
    }

    fn compare_with(&self, project: &ProjectName, older: Option<Revision>) {
        if let Some(opened) = lock(&self.0.opened).get_mut(project) {
            opened.older = older;
        }
    }

    /// What writes changes into sheet files
    pub(crate) fn sheet_files(&self) -> &SheetFiles {
        &self.0.sheet_files
    }

    /// Closes a project, after the change of a sheet that is being written; its program on the Agent page ends
    pub fn close(&self, project: &ProjectName) {
        self.0.sheet_files.wait();
        self.0.sheet_theme.end();
        let projects = self.0.workspace.projects();
        let at = projects.iter().position(|p| p.name == *project);
        // The tab after it, else the one before
        let next = at.and_then(|at| {
            projects
                .get(at + 1)
                .or_else(|| projects.get(at.checked_sub(1)?))
        });
        self.0.agents.clear(project);
        self.0.workspace.close(project);
        lock(&self.0.opened).remove(project);
        lock(&self.0.focus).forget(project, next.map(|p| p.name.clone()));
    }

    /// Shows a message in the bottom bar
    pub fn say(&self, message: Message) {
        if let Some(bridge) = lock(&self.0.bridge).as_ref() {
            bridge.say(message);
        }
    }

    /// What a thread asks for a frame with; `None` without a window
    pub(crate) fn repainter(&self) -> Option<Repainter> {
        self.0.repainter.get().cloned()
    }

    /// What a thread shows its result with
    pub(crate) fn speaker(&self) -> Speaker {
        Speaker {
            bridge: self.0.bridge.clone(),
            repainter: self.repainter(),
        }
    }

    /// Waits for the change of a sheet that is being written, takes the window's jobs and messages back from the
    /// threads, closes the projects and waits for the thread of the events. The app calls it on the UI thread when it
    /// closes. A load or a query under way still ends by itself, but has nothing of the window left to free.
    pub(crate) fn end(&self) {
        self.0.sheet_files.wait();
        let bridge = lock(&self.0.bridge).take();
        drop(bridge);
        // The event of a closed project wakes the reader, which ends without a bridge. With no project open it may
        // wait for an event that never comes: it ends with the workspace, and until then has only weak handles.
        let mut woken = false;
        for project in self.0.workspace.projects() {
            woken |= self.0.workspace.close(&project.name);
        }
        let reader = lock(&self.0.reader).take();
        if let Some(reader) = reader
            && (woken || reader.is_finished())
            && reader.join().is_err()
        {
            log::error!("the thread of the workspace's events panicked");
        }
        self.0.agents.end();
    }

    /// The open projects, for the next session
    pub fn saved(&self) -> Vec<SavedProject> {
        let opened = lock(&self.0.opened).clone();
        let projects = self.0.workspace.projects().into_iter();
        let scope = self.focus().scope;
        projects
            .map(|p| {
                let known = opened.get(&p.name).cloned().unwrap_or_default();
                // Not loaded yet: it still waits for the state of the last session
                let state = if p.product_state.is_everything_on() {
                    known.state
                } else {
                    p.product_state
                };
                SavedProject {
                    in_front: scope.project() == Some(&p.name),
                    path: p.path,
                    others: known.others,
                    name: Some(p.name),
                    state,
                    filters: known.filters,
                    older: known.older,
                    offered: known.links.offered,
                    opened_by: known.links.opened_by,
                }
            })
            .collect()
    }

    /// The session for a thread or a program that does not keep it alive
    pub(crate) fn downgrade(&self) -> WeakSession {
        WeakSession(Arc::downgrade(&self.0))
    }
}

/// A thread's way to show a message in the bottom bar. It says nothing after [`Session::end`], and until then only
/// borrows the bar.
pub(crate) struct Speaker {
    bridge: Arc<Mutex<Option<Bridge>>>,
    repainter: Option<Repainter>,
}

impl Speaker {
    /// Shows a message and asks for a frame
    pub(crate) fn say(&self, message: Message) {
        if let Some(bridge) = lock(&self.bridge).as_ref() {
            bridge.say(message);
        }
        if let Some(repainter) = &self.repainter {
            repainter.repaint();
        }
    }
}

/// A session that does not keep the workspace alive, for a thread that ends with it
#[derive(Clone, Default)]
pub(crate) struct WeakSession(Weak<Inner>);

impl WeakSession {
    pub(crate) fn upgrade(&self) -> Option<Session> {
        self.0.upgrade().map(Session)
    }
}
