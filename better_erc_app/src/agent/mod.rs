//! The programs of the Agent page: a coding agent, a shell or a typed command, one per open project, each in a terminal
//! in the folder of its design.
//!
//! They belong to the session, not to a tile: a program goes on while another page shows. `find.rs` finds a program,
//! `shell_env.rs` asks the login shell for its environment, `command.rs` has the arguments, `running.rs` the program in
//! its terminal, `question.rs` the question before something that works is closed.
//!
//! Nothing here is saved: no command line, environment, text or conversation id. No argument given to an agent changes
//! what it trusts, its sandbox or its permissions.

mod command;
mod find;
mod living;
mod question;
mod running;
mod shell_env;

pub(crate) use command::split;
pub(crate) use question::{Question, show as show_question};
pub(crate) use running::{Launch, Running, outcome};

use crate::task;
use better_erc::workspace::ProjectName;
use find::{NotFound, find};
use living::{Lease, Living};
use shell_env::ShellEnv;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use ve_basics::Repainter;
use ve_pty::Start;

/// How much longer than [`ve_pty::GRACE`] the app waits at its end, for the kill itself
const KILL_WAIT: Duration = Duration::from_secs(1);

/// How the Agent page finds and starts programs; the defaults are the app's, tests give their own
#[derive(Clone)]
pub struct AgentOptions {
    /// The variables of the programs; `None`: the login shell is asked, once
    pub env: Option<HashMap<String, String>>,
    /// The folders searched after those of `PATH`
    pub installers: Vec<PathBuf>,
    /// How long the login shell may take
    pub env_wait: Duration,
}

impl Default for AgentOptions {
    fn default() -> AgentOptions {
        AgentOptions {
            env: None,
            installers: find::installers(),
            env_wait: Duration::from_secs(5),
        }
    }
}

impl fmt::Debug for AgentOptions {
    /// Without the values of the variables
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AgentOptions")
            .field("env", &self.env.as_ref().map(HashMap::len))
            .field("installers", &self.installers)
            .field("env_wait", &self.env_wait)
            .finish()
    }
}

/// What the start page offers
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Preset {
    Claude,
    Codex,
    Shell,
    Command,
}

impl Preset {
    pub(crate) const ALL: [Preset; 4] = [
        Preset::Claude,
        Preset::Codex,
        Preset::Shell,
        Preset::Command,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Preset::Claude => "Claude",
            Preset::Codex => "Codex",
            Preset::Shell => "Shell",
            Preset::Command => "Command",
        }
    }

    pub(crate) fn summary(self) -> &'static str {
        match self {
            Preset::Claude => "Claude Code, Anthropic's coding agent",
            Preset::Codex => "Codex, OpenAI's coding agent",
            Preset::Shell => "Your login shell",
            Preset::Command => "A program with its arguments; no shell reads the line",
        }
    }

    /// Whether the program keeps conversations it can go on with
    pub(crate) fn has_conversations(self) -> bool {
        matches!(self, Preset::Claude | Preset::Codex)
    }
}

/// The lock, also after a panic in another holder: every change under these locks is a single step
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the programs of the presets lie
#[derive(Clone, Debug)]
pub(crate) struct Programs {
    claude: Result<PathBuf, NotFound>,
    codex: Result<PathBuf, NotFound>,
    shell: Result<PathBuf, NotFound>,
    /// Why the programs get the app's own environment
    pub(crate) fallback: Option<String>,
}

impl Programs {
    fn look(env: &ShellEnv, installers: &[PathBuf]) -> Programs {
        let program = |name| find(name, env.get("PATH"), installers);
        let shell = env.get("SHELL").filter(|shell| !shell.is_empty());
        Programs {
            claude: program("claude"),
            codex: program("codex"),
            shell: locate(shell.unwrap_or("sh"), Path::new("/"), env, installers),
            fallback: env.fallback.as_ref().map(ToString::to_string),
        }
    }

    /// Why `preset` cannot start; `None` when it can, and for a command, which nobody has typed yet
    pub(crate) fn missing(&self, preset: Preset) -> Option<String> {
        let program = match preset {
            Preset::Claude => &self.claude,
            Preset::Codex => &self.codex,
            Preset::Shell => &self.shell,
            Preset::Command => return None,
        };
        program.as_ref().err().map(ToString::to_string)
    }
}

/// The file of `program`: a path as it stands, seen from `folder`, or a name to search
fn locate(
    program: &str,
    folder: &Path,
    env: &ShellEnv,
    installers: &[PathBuf],
) -> Result<PathBuf, NotFound> {
    let path = Path::new(program);
    if path.components().count() < 2 {
        return find(program, env.get("PATH"), installers);
    }
    let file = folder.join(path);
    if find::may_run(&file) {
        return Ok(file);
    }
    Err(NotFound {
        program: program.to_owned(),
        searched: file.parent().map(Path::to_owned).into_iter().collect(),
    })
}

/// What a project's place on the page has
#[derive(Clone)]
pub(crate) enum Slot {
    /// A thread starts it; the number tells this start from another
    Starting(u64, Launch),
    /// It works, or has ended and keeps its text
    Running(Arc<Running>),
    /// It did not start, and why
    Failed(Launch, String),
}

impl Slot {
    fn works(&self) -> bool {
        match self {
            Slot::Starting(..) => true,
            Slot::Running(running) => running.end().is_none(),
            Slot::Failed(..) => false,
        }
    }

    pub(crate) fn preset(&self) -> Preset {
        match self {
            Slot::Starting(_, launch) | Slot::Failed(launch, _) => launch.preset,
            Slot::Running(running) => running.launch.preset,
        }
    }
}

/// The programs of the open projects
pub(crate) struct Agents {
    options: AgentOptions,
    living: Arc<Living>,
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    /// What the login shell said, once it did
    env: Option<Arc<ShellEnv>>,
    programs: Option<Arc<Programs>>,
    is_looking: bool,
    slots: BTreeMap<ProjectName, Slot>,
    starts: u64,
    question: Question,
    /// The app closes: nothing starts any more
    is_over: bool,
}

impl fmt::Debug for Agents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Agents")
            .field("options", &self.options)
            .field("programs", &lock(&self.state).slots.len())
            .finish()
    }
}

/// Where a program starts, and who hears of it
pub(crate) struct Place {
    pub(crate) project: ProjectName,
    pub(crate) folder: PathBuf,
    pub(crate) repainter: Option<Repainter>,
}

impl Agents {
    pub(crate) fn new(options: AgentOptions) -> Agents {
        Agents {
            options,
            living: Arc::default(),
            state: Arc::default(),
        }
    }

    /// Where the presets' programs lie; `None` while a thread looks, which the first call starts
    pub(crate) fn programs(&self, repainter: Option<Repainter>) -> Option<Arc<Programs>> {
        let programs = lock(&self.state).programs.clone();
        if programs.is_none() {
            self.look(repainter);
        }
        programs
    }

    /// Looks for the programs again, as after an install. The login shell is not asked twice.
    pub(crate) fn look_again(&self, repainter: Option<Repainter>) {
        lock(&self.state).programs = None;
        self.look(repainter);
    }

    fn look(&self, repainter: Option<Repainter>) {
        let known = {
            let mut state = lock(&self.state);
            if state.is_looking || state.is_over {
                return;
            }
            state.is_looking = true;
            state.env.clone()
        };
        let (options, state) = (self.options.clone(), self.state.clone());
        let looking = task::spawn("agent-programs", move || {
            let env = known.unwrap_or_else(|| {
                Arc::new(match options.env {
                    Some(variables) => ShellEnv::of(variables),
                    None => ShellEnv::ask(options.env_wait),
                })
            });
            let programs = Programs::look(&env, &options.installers);
            let mut state = lock(&state);
            state.env = Some(env);
            state.programs = Some(Arc::new(programs));
            state.is_looking = false;
            drop(state);
            if let Some(repainter) = repainter {
                repainter.repaint();
            }
        });
        if let Err(why) = looking {
            // The next frame tries again
            log::error!("no thread looks for the agents' programs: {why}");
            lock(&self.state).is_looking = false;
        }
    }

    /// What the page has for `project`
    pub(crate) fn slot(&self, project: &ProjectName) -> Option<Slot> {
        lock(&self.state).slots.get(project).cloned()
    }

    /// Starts `launch` on a thread. It takes the place of an ended program, never of one that works.
    pub(crate) fn start(&self, place: Place, launch: Launch) {
        let (number, env) = {
            let mut state = lock(&self.state);
            let is_taken = state.slots.get(&place.project).is_some_and(Slot::works);
            let Some(env) = state.env.clone().filter(|_| !is_taken && !state.is_over) else {
                return;
            };
            state.starts += 1;
            let number = state.starts;
            let slot = Slot::Starting(number, launch.clone());
            state.slots.insert(place.project.clone(), slot);
            (number, env)
        };
        let starter = Starter {
            number,
            env,
            installers: self.options.installers.clone(),
            state: self.state.clone(),
            lease: self.living.lease(),
        };
        let (project, failed) = (place.project.clone(), launch.clone());
        if let Err(why) = task::spawn("agent-start", move || starter.run(place, launch)) {
            let slot = Slot::Failed(failed, why.to_string());
            lock(&self.state).slots.insert(project, slot);
        }
    }

    /// Leaves the page of `project` to the start page; a program there ends
    pub(crate) fn clear(&self, project: &ProjectName) {
        let slot = lock(&self.state).slots.remove(project);
        // Outside the lock: the last owner of a program ends it
        drop(slot);
    }

    /// Whether a program of `project` works
    pub(crate) fn works(&self, project: &ProjectName) -> bool {
        lock(&self.state)
            .slots
            .get(project)
            .is_some_and(Slot::works)
    }

    /// The programs that work, each with its project
    pub(crate) fn working(&self) -> Vec<(ProjectName, Preset)> {
        let state = lock(&self.state);
        let working = state.slots.iter().filter(|(_, slot)| slot.works());
        working
            .map(|(name, slot)| (name.clone(), slot.preset()))
            .collect()
    }

    /// Changes the question that is open
    pub(crate) fn question<R>(&self, change: impl FnOnce(&mut Question) -> R) -> R {
        change(&mut lock(&self.state).question)
    }

    /// Ends every program and waits until they are gone. What does not end by the hang-up is killed after
    /// [`ve_pty::GRACE`] by a thread of this process, so the process must live that long.
    pub(crate) fn end(&self) {
        let slots = {
            let mut state = lock(&self.state);
            state.is_over = true;
            std::mem::take(&mut state.slots)
        };
        for slot in slots.values() {
            // A tile may still hold it
            if let Slot::Running(running) = slot {
                running.hang_up();
            }
        }
        drop(slots);
        if !self.living.wait(ve_pty::GRACE + KILL_WAIT) {
            log::error!("a program of the Agent page did not end");
        }
    }
}

/// What the thread that starts a program has
struct Starter {
    number: u64,
    env: Arc<ShellEnv>,
    installers: Vec<PathBuf>,
    state: Arc<Mutex<State>>,
    lease: Lease,
}

impl Starter {
    fn run(self, place: Place, launch: Launch) {
        let Starter {
            number,
            env,
            installers,
            state,
            lease,
        } = self;
        let repainter = place.repainter.clone();
        let slot = match started(&place, &launch, (&env, &installers), lease) {
            Ok(running) => Slot::Running(Arc::new(running)),
            Err(why) => Slot::Failed(launch, why),
        };
        let mut state = lock(&state);
        // The project or the app may have closed meanwhile: the program ends with `slot` then
        let is_awaited =
            matches!(state.slots.get(&place.project), Some(Slot::Starting(n, _)) if *n == number);
        if is_awaited {
            state.slots.insert(place.project, slot);
        }
        drop(state);
        if let Some(repainter) = repainter {
            repainter.repaint();
        }
    }
}

fn started(
    place: &Place,
    launch: &Launch,
    (env, installers): (&ShellEnv, &[PathBuf]),
    lease: Lease,
) -> Result<Running, String> {
    let path = env.get("PATH");
    let (program, typed) = match (launch.preset, launch.typed.split_first()) {
        (Preset::Claude, _) => (find("claude", path, installers), &[][..]),
        (Preset::Codex, _) => (find("codex", path, installers), &[][..]),
        (Preset::Shell, _) => {
            let shell = env.get("SHELL").filter(|shell| !shell.is_empty());
            let shell = locate(shell.unwrap_or("sh"), Path::new("/"), env, installers);
            (shell, &[][..])
        }
        (Preset::Command, Some((program, args))) => {
            (locate(program, &place.folder, env, installers), args)
        }
        (Preset::Command, None) => return Err("No command was typed".to_owned()),
    };
    let program = program.map_err(|e| e.to_string())?;
    let start = Start {
        args: command::args(launch.preset, &launch.conversation, typed),
        env: env.for_program(&program),
        folder: Some(place.folder.clone()),
        ..Start::new(program.to_string_lossy(), Running::first_size())
    };
    let hears = (place.repainter.clone(), lease);
    Running::start(launch.clone(), start, hears).map_err(|e| e.to_string())
}
