//! The programs of the Agent page: a coding agent, a shell or a typed command, one per open project, each in a terminal
//! in the folder of its design.
//!
//! They belong to the session, not to a tile: a program goes on while another page shows. `find.rs` finds a program,
//! `shell_env.rs` asks the login shell for its environment, `command.rs` has the arguments, `running.rs` the program in
//! its terminal, `question.rs` the question before something that works is closed.
//!
//! An agent asks the app and acts on it through `door.rs`, a socket where it shows its token (`token.rs`) and speaks the
//! protocol of `mcp.rs`. `commands.rs` is the list of what it can ask, `answer.rs` what the app says. The agent reaches the
//! socket with `bridge.rs`, which is this same program under another argument.
//!
//! Nothing here is saved: no command line, environment, text or conversation id. No argument given to an agent changes
//! what it trusts, its sandbox or its permissions.

#[cfg(unix)]
mod answer;
#[cfg(unix)]
mod bridge;
mod command;
#[cfg_attr(
    not(unix),
    expect(dead_code, reason = "the agents' way to the app is a Unix socket")
)]
mod commands;
#[cfg(unix)]
mod door;
mod find;
mod living;
#[cfg(unix)]
mod mcp;
mod question;
mod running;
mod shell_env;
#[cfg(unix)]
mod token;

#[cfg(unix)]
pub use bridge::{BridgeError, bridge};

pub(crate) use command::split;
pub use commands::{CommandInfo, commands};
pub(crate) use question::{Question, show as show_question};
pub(crate) use running::{Launch, Running, outcome};

use crate::session::{Speaker, WeakSession};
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
use ve_dash::Message;
use ve_pty::Start;
use ve_theme::Tone;

/// The name an agent knows the app's MCP server by
const SERVER: &str = "better_erc";

/// The variable of an agent with the path of the app's socket
const SOCKET_VARIABLE: &str = "BETTER_ERC_AGENT_SOCKET";

/// The variable of an agent with its token
const TOKEN_VARIABLE: &str = "BETTER_ERC_AGENT_TOKEN";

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
    /// This app's program, which an agent starts as its way to the open design; `None`: the agents have none
    pub bridge: Option<PathBuf>,
}

impl Default for AgentOptions {
    fn default() -> AgentOptions {
        AgentOptions {
            env: None,
            installers: find::installers(),
            env_wait: Duration::from_secs(5),
            // Asked at the start: an update of the app replaces the file later
            bridge: std::env::current_exe().ok(),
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
            .field("bridge", &self.bridge)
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

    /// Whether the program gets a way to the open design
    fn is_connected(self) -> bool {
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
    /// The agents' way to the open designs, once one starts
    #[cfg(unix)]
    door: Option<door::Door>,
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
    /// What an agent can ask, without keeping it alive
    pub(crate) session: WeakSession,
    pub(crate) speaker: Speaker,
}

/// An agent's way to the open design. It ends with this.
pub(crate) struct Access {
    /// The variables the agent gets, one of them secret
    variables: [(String, String); 2],
    /// Takes the token back when it is dropped
    #[cfg(unix)]
    _pass: door::Pass,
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
            bridge: self.options.bridge.clone(),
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
        let (slots, _door) = {
            let mut state = lock(&self.state);
            state.is_over = true;
            // Closed outside the lock, at the end of this call
            #[cfg(unix)]
            let door = state.door.take();
            #[cfg(not(unix))]
            let door = ();
            (std::mem::take(&mut state.slots), door)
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
    bridge: Option<PathBuf>,
    state: Arc<Mutex<State>>,
    lease: Lease,
}

impl Starter {
    fn run(self, place: Place, launch: Launch) {
        let Starter {
            number,
            env,
            installers,
            bridge,
            state,
            lease,
        } = self;
        let repainter = place.repainter.clone();
        let access = launch.preset.is_connected().then(|| {
            let bridge = bridge.as_deref().and_then(Path::to_str);
            let bridge = bridge.ok_or("the app does not know the path of its own program")?;
            Ok::<_, String>((bridge, let_in(&state, &place)?))
        });
        let access = access.and_then(|access| {
            let shown = |why| {
                let name = launch.preset.title();
                let text = format!("{name} runs without the open design: {why}");
                place.speaker.say(Message::new(Tone::Warn, text));
            };
            access.map_err(shown).ok()
        });
        let slot = match started(&place, &launch, (&env, &installers), (access, lease)) {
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

/// Lets the agent of `place` ask the app; why it cannot
#[cfg(unix)]
fn let_in(state: &Mutex<State>, place: &Place) -> Result<Access, String> {
    let is_open = lock(state).door.is_some();
    let mut opened = match is_open {
        true => None,
        false => Some(door::Door::open(place.session.clone()).map_err(|e| e.to_string())?),
    };
    let pass = {
        let mut state = lock(state);
        if state.door.is_none() && !state.is_over {
            state.door = opened.take();
        }
        let door = state.door.as_ref().ok_or("the app closes")?;
        door.pass(place.project.clone())
    };
    // Another start was first: outside the lock, as it closes a socket
    drop(opened);
    let pass = pass.map_err(|e| e.to_string())?;
    let variables = pass.variables().map_err(|e| e.to_string())?;
    Ok(Access {
        variables,
        _pass: pass,
    })
}

#[cfg(not(unix))]
fn let_in(_: &Mutex<State>, _: &Place) -> Result<Access, String> {
    Err("the app has no way for agents on this system yet".to_owned())
}

fn started(
    place: &Place,
    launch: &Launch,
    (env, installers): (&ShellEnv, &[PathBuf]),
    (access, lease): (Option<(&str, Access)>, Lease),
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
    let mut args = Vec::new();
    let mut env = env.for_program(&program);
    let access = access.map(|(bridge, access)| {
        args = command::server_args(launch.preset, bridge);
        env.extend(access.variables.iter().cloned());
        access
    });
    args.extend(command::args(launch.preset, &launch.conversation, typed));
    let start = Start {
        args,
        env,
        folder: Some(place.folder.clone()),
        ..Start::new(program.to_string_lossy(), Running::first_size())
    };
    let hears = (place.repainter.clone(), lease, access);
    Running::start(launch.clone(), start, hears).map_err(|e| e.to_string())
}
