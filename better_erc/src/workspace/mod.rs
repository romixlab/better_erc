//! A session with several open projects: the GUI's state without its widgets, for the CLI and the MCP server too.
//!
//! A [`Workspace`] opens projects from paths ([`OpenSpec`]) and loads them on worker threads. Each has a
//! [`Snapshot`]: its boards, those its project file links to them, the check run and the analyses, whole. When a file
//! it was read from changes, the project is loaded again and the new snapshot takes the old one's place; a load that
//! fails leaves the old one. What happens comes as [`Event`]s.
//!
//! - An [`ItemRef`] names any item of an open project by its names, with a text form (`fixture:sensor/U501.3`).
//! - [`Workspace::select`] gives the boards of a [`Scope`] as a [`Selection`], whose queries answer the views with
//!   plain data: findings, nets, parts, links, power and I2C buses.
//! - One power state per project is chosen for every query ([`Workspace::set_power_state`]).
//! - A board is imported once while its files stay the same, whichever projects it is in.
//!
//! What is read again on a change: the design's files, its project file with the files that names, the parts
//! snapshot, the part files, and the files of linked boards. Fonts and libraries outside these are not watched:
//! [`Workspace::reload`] reads them.
//!
//! ```no_run
//! use better_erc::workspace::{Event, FindingFilter, GroupBy, OpenSpec, Scope, Workspace, WorkspaceOptions};
//!
//! let (workspace, events) = Workspace::new(WorkspaceOptions::default());
//! workspace.open(OpenSpec::new("hw/fixture"));
//! while let Some(event) = events.next_blocking() {
//!     if let Event::Loaded { .. } = event {
//!         let all = workspace.select(&Scope::Workspace);
//!         for group in all.findings(&FindingFilter::default(), GroupBy::Check) {
//!             println!("{}: {}", group.name, group.findings.len());
//!         }
//!     }
//! }
//! ```

mod cache;
mod drawn;
mod event;
mod inputs;
mod item;
mod job;
mod load;
mod names;
mod product;
pub mod query;
mod snapshot;
mod source;
pub mod states;
mod switches;
#[cfg(not(target_arch = "wasm32"))]
mod watch;

pub use drawn::{Drawn, DrawnAt, DrawnKey, DrawnKind};
pub use event::{Event, Events, Stage};
pub use inputs::{Hash as FileHash, hash as file_hash};
pub use item::{Item, ItemRef, ItemRefError, Nth};
pub use query::{FindingFilter, GroupBy, Scope, Selection, SelectionKey};
pub(crate) use snapshot::product_of;
pub use snapshot::{Analyses, Circuit, Snapshot};
pub use source::design_file;

use erc_checks::{CheckError, CheckOptions, OpenOptions};
use erc_model::Subject;
use serde::{Deserialize, Serialize};
use states::{ProjectState, StateError, SwitchKey, SwitchSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// The name of an open project, unique in its workspace
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct ProjectName(String);

impl ProjectName {
    /// A name; `None` for an empty one
    pub fn new(name: &str) -> Option<ProjectName> {
        (!name.is_empty()).then(|| ProjectName(name.to_owned()))
    }

    /// The name as text
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProjectName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<ProjectName> for String {
    fn from(name: ProjectName) -> String {
        name.0
    }
}

impl TryFrom<String> for ProjectName {
    type Error = &'static str;

    fn try_from(name: String) -> Result<ProjectName, &'static str> {
        ProjectName::new(&name).ok_or("a project name is not empty")
    }
}

/// How a workspace works
#[derive(Clone, Debug)]
pub struct WorkspaceOptions {
    /// Projects loaded at the same time, one thread each
    pub workers: usize,
    /// Events waiting for the reader before the next ones are dropped ([`Event::Missed`])
    pub events_max: usize,
    /// Imported boards kept
    pub boards_max: usize,
    /// How often a load starts over because files changed under it, before it fails
    pub load_tries_max: u32,
    /// Whether files are watched; without it [`Workspace::files_changed`] and [`Workspace::reload`] are the only
    /// ways to a new snapshot. Never on wasm.
    pub watch: bool,
    /// How long files stay quiet after a change before they are read
    pub debounce: Duration,
}

impl Default for WorkspaceOptions {
    fn default() -> WorkspaceOptions {
        WorkspaceOptions {
            workers: 2,
            events_max: 256,
            boards_max: 64,
            load_tries_max: 3,
            watch: true,
            debounce: Duration::from_millis(300),
        }
    }
}

/// A project to open
#[derive(Clone, Debug, Default)]
pub struct OpenSpec {
    /// A design file, or a directory with one design
    pub path: PathBuf,
    /// The other files of a design whose files were picked one by one (an Altium netlist pair)
    pub others: Vec<PathBuf>,
    /// The name it had in an earlier session; `None`: the file's or directory's
    pub name: Option<ProjectName>,
    /// Settings of the open; the workspace gives the imports itself
    pub open: OpenOptions,
    /// Settings of the check run; its variant is the one analysed
    pub check: CheckOptions,
}

impl OpenSpec {
    /// The design at `path` with the default settings
    pub fn new(path: impl Into<PathBuf>) -> OpenSpec {
        OpenSpec {
            path: path.into(),
            ..OpenSpec::default()
        }
    }
}

/// Where a project is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadState {
    /// It waits for its first load, or its files are being read
    Loading,
    /// It is read; the analyses and checks run
    Checking,
    /// Its snapshot is of the last load
    Ready,
    /// The last load failed; a snapshot is of an earlier one
    Failed,
}

/// An open project and how its last load went
#[derive(Clone, Debug)]
pub struct ProjectInfo {
    pub name: ProjectName,
    /// As it was opened
    pub path: PathBuf,
    pub state: LoadState,
    /// Why the last load failed
    pub error: Option<Arc<LoadError>>,
    /// Of its snapshot; `None` before the first
    pub generation: Option<u64>,
    /// The state of the product it is looked at in
    pub product_state: ProjectState,
}

/// Why a project was not loaded
#[derive(Debug)]
pub enum LoadError {
    /// The design cannot be opened
    Open(CheckError),
    /// Its files changed during each of the loads
    Changing { tries: u32 },
    /// The load panicked, a bug in an importer, an analysis or a check
    Panicked(String),
}

impl From<CheckError> for LoadError {
    fn from(e: CheckError) -> LoadError {
        LoadError::Open(e)
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Open(e) => e.fmt(f),
            LoadError::Changing { tries } => {
                write!(f, "the files changed during each of {tries} loads")
            }
            LoadError::Panicked(message) => write!(f, "internal error: {message}"),
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Open(e) => Some(e),
            LoadError::Changing { .. } | LoadError::Panicked(_) => None,
        }
    }
}

/// The open projects with their snapshots, loaded on threads of its own.
///
/// Its methods never wait for a load. Dropping it ends the threads after what they are doing.
#[derive(Debug)]
pub struct Workspace {
    shared: Arc<job::Shared>,
}

impl Workspace {
    /// An empty workspace and its events
    ///
    /// # Panics
    ///
    /// When the system gives no thread.
    pub fn new(options: WorkspaceOptions) -> (Workspace, Events) {
        let (sender, events) = event::channel(options.events_max);
        let shared = Arc::new(job::Shared::new(options, sender));
        for i in 0..shared.options.workers.max(1) {
            let worker = shared.clone();
            std::thread::Builder::new()
                .name(format!("berc-load-{i}"))
                .spawn(move || worker.work())
                .expect("the system gives a thread");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if shared.options.watch
            && let Err(e) = watch::start(&shared)
        {
            shared.send(Event::NotWatching { why: e.to_string() });
        }
        (Workspace { shared }, events)
    }

    /// Opens a project and queues its load; the name it goes by. A design that is open already keeps its name and
    /// settings and is not loaded again; a name that is taken gets a count (`fixture~2`).
    pub fn open(&self, spec: OpenSpec) -> ProjectName {
        self.shared.open(spec)
    }

    /// Closes a project; `false` when none has that name
    pub fn close(&self, project: &ProjectName) -> bool {
        self.shared.close(project)
    }

    /// Queues a load whether or not a file changed; `false` when no project has that name
    pub fn reload(&self, project: &ProjectName) -> bool {
        self.shared.reload(project)
    }

    /// Queues a load of each project with one of `paths` among its files, when its contents changed.
    ///
    /// The watcher calls it; a program that writes a file itself can, to not wait for the watcher.
    pub fn files_changed(&self, paths: &[PathBuf]) {
        self.shared.files_changed(paths);
    }

    /// Waits until no load is queued or running; `false` when that takes longer than `timeout`
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        self.shared.wait_idle(timeout)
    }

    /// The open projects in the order they were opened
    pub fn projects(&self) -> Vec<ProjectInfo> {
        let state = self.shared.lock();
        state.projects.iter().map(job::Entry::info).collect()
    }

    /// The project's snapshot; `None` before its first load is done
    pub fn snapshot(&self, project: &ProjectName) -> Option<Arc<Snapshot>> {
        self.shared.lock().entry(project)?.snapshot.clone()
    }

    /// The boards of `scope` in the snapshots and states of now
    pub fn select(&self, scope: &Scope) -> Selection {
        let state = self.shared.lock();
        let loaded: Vec<(Arc<Snapshot>, ProjectState)> = state
            .projects
            .iter()
            .filter(|e| scope.project().is_none_or(|p| *p == e.name))
            .filter_map(|e| Some((e.snapshot.clone()?, e.product_state.clone())))
            .collect();
        drop(state);
        Selection::new(scope, loaded)
    }

    /// The item an [`ItemRef`] names, with the snapshot its ids are of
    pub fn resolve(&self, item: &ItemRef) -> Option<(Arc<Snapshot>, Subject)> {
        let snapshot = self.snapshot(&item.project)?;
        let subject = snapshot.resolve(item)?;
        Some((snapshot, subject))
    }

    /// The state of the product a project is looked at in; `None` when no project has that name
    pub fn state(&self, project: &ProjectName) -> Option<ProjectState> {
        Some(self.shared.lock().entry(project)?.product_state.clone())
    }

    /// Looks at a project with these switches changed and every other one in its usual position; every query of the
    /// project then answers in that state. It stays over a reload, as far as the design still has the switches.
    ///
    /// # Errors
    ///
    /// The project is not loaded or has no such switch.
    pub fn set_state(
        &self,
        project: &ProjectName,
        changed: SwitchSet,
    ) -> Result<ProjectState, StateError> {
        self.change_state(project, |snapshot, _| snapshot.state_of(&changed))
    }

    /// Changes one switch: out of its usual position, or back
    ///
    /// # Errors
    ///
    /// The project is not loaded or has no such switch.
    pub fn toggle_switch(
        &self,
        project: &ProjectName,
        key: &SwitchKey,
    ) -> Result<ProjectState, StateError> {
        self.change_state(project, |snapshot, now| {
            let mut changed = now.changed.clone();
            if !changed.remove(key) {
                changed.insert(key.clone());
            }
            snapshot.state_of(&changed)
        })
    }

    /// Looks at a project in a state by its name: [`OFF`](states::OFF), [`ALL_ON`](states::ALL_ON), or one the
    /// project file names
    ///
    /// # Errors
    ///
    /// The project is not loaded or has no such state.
    pub fn choose_state(
        &self,
        project: &ProjectName,
        name: &str,
    ) -> Result<ProjectState, StateError> {
        self.change_state(project, |snapshot, _| snapshot.choose(name))
    }

    /// Looks at a project with every switch in its usual position
    ///
    /// # Errors
    ///
    /// The project is not loaded.
    pub fn clear_state(&self, project: &ProjectName) -> Result<ProjectState, StateError> {
        self.set_state(project, SwitchSet::new())
    }

    /// Puts a project in the state that `next` makes of its snapshot and state, worked out without the lock
    fn change_state(
        &self,
        project: &ProjectName,
        next: impl Fn(&Snapshot, &ProjectState) -> Result<ProjectState, StateError>,
    ) -> Result<ProjectState, StateError> {
        let no_project = || StateError::NoProject(project.clone());
        loop {
            let (snapshot, now) = {
                let shared = self.shared.lock();
                let entry = shared.entry(project).ok_or_else(no_project)?;
                let snapshot = entry.snapshot.clone().ok_or_else(no_project)?;
                (snapshot, entry.product_state.clone())
            };
            let state = next(&snapshot, &now)?;
            let mut shared = self.shared.lock();
            let entry = shared.entry_mut(project).ok_or_else(no_project)?;
            let is_same = entry.snapshot.as_ref();
            let is_same = is_same.is_some_and(|s| Arc::ptr_eq(s, &snapshot));
            if !is_same || entry.product_state != now {
                // A load or another change came between
                continue;
            }
            if state != now {
                entry.product_state = state.clone();
                drop(shared);
                self.shared.send(Event::State {
                    project: project.clone(),
                    state: state.clone(),
                    lost: Vec::new(),
                });
            }
            return Ok(state);
        }
    }

    /// How many imports ran since the start, for a view of what the cache saves
    pub fn imports(&self) -> u64 {
        self.shared.cache.imports()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        self.shared.stop();
    }
}
