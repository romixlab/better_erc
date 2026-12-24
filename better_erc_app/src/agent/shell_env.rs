//! The environment of the person's login shell: an app started from the desktop has not the `PATH` a terminal has.
//!
//! The shell prints its variables between two markers. Its own output around them, such as a greeting, is thrown away.
//! No value is ever logged or shown: an environment holds keys and passwords.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The variables of the terminal the app was started from. A program also inherits the app's own variables, so one the
/// app has is given empty, not only left out.
const OF_ANOTHER_TERMINAL: [&str; 8] = [
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "TMUX",
    "TERMINFO",
    "COLUMNS",
    "LINES",
    // Those of an agent that started this app: its token is not for the programs started here
    super::SOCKET_VARIABLE,
    super::TOKEN_VARIABLE,
];

/// The variables that are only left out: the pseudoterminal sets the first two itself, and a shell the others
const LEFT_OUT: [&str; 6] = ["TERM", "COLORTERM", "PWD", "OLDPWD", "SHLVL", "_"];

/// The variables a program gets
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct ShellEnv {
    variables: HashMap<String, String>,
    /// Why it is the app's own environment in place of the login shell's
    pub(crate) fallback: Option<ShellEnvError>,
}

impl fmt::Debug for ShellEnv {
    /// Without the values
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShellEnv")
            .field("variables", &self.variables.len())
            .field("fallback", &self.fallback)
            .finish()
    }
}

/// Why the login shell did not say its environment
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ShellEnvError {
    TimedOut(Duration),
    /// The system does not start it; its reason
    NotStarted(String),
    /// It printed no environment between the markers
    Unread,
}

impl fmt::Display for ShellEnvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShellEnvError::TimedOut(wait) => {
                write!(f, "the login shell took longer than {} s", wait.as_secs())
            }
            ShellEnvError::NotStarted(why) => write!(f, "the login shell did not start: {why}"),
            ShellEnvError::Unread => f.write_str("the login shell printed no environment"),
        }
    }
}

impl std::error::Error for ShellEnvError {}

impl ShellEnv {
    /// `variables` as a program gets them
    pub(crate) fn of(variables: HashMap<String, String>) -> ShellEnv {
        ShellEnv {
            variables: for_a_program(variables, |name| std::env::var_os(name).is_some()),
            fallback: None,
        }
    }

    /// Asks the person's login shell, or takes the app's own environment when it gives none in time. Blocks up to
    /// `wait`: never on the UI thread.
    pub(crate) fn ask(wait: Duration) -> ShellEnv {
        match asked(wait) {
            Some(Ok(variables)) => ShellEnv::of(variables),
            answer => {
                let own = std::env::vars_os();
                let text = own.filter_map(|(name, value)| {
                    Some((name.into_string().ok()?, value.into_string().ok()?))
                });
                ShellEnv {
                    fallback: answer.and_then(Result::err),
                    ..ShellEnv::of(text.collect())
                }
            }
        }
    }

    /// The value of `name`
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.variables.get(name).map(String::as_str)
    }

    /// The variables for the file `program`: its folder stands last in `PATH`. A program found in an installer's folder
    /// may be a script whose interpreter lies beside it, as with npm and Homebrew.
    pub(crate) fn for_program(&self, program: &Path) -> HashMap<String, String> {
        let mut variables = self.variables.clone();
        let folder = program.parent().filter(|folder| folder.is_absolute());
        if let (Some(folder), Some(path)) = (folder, variables.get_mut("PATH")) {
            let mut folders: Vec<PathBuf> = std::env::split_paths(path.as_str()).collect();
            if !folders.iter().any(|on_path| on_path == folder) {
                folders.push(folder.to_owned());
                // A folder with the separator in its name cannot stand in `PATH`, which stays as it is then
                let longer = std::env::join_paths(folders).ok();
                if let Some(longer) = longer.and_then(|path| path.into_string().ok()) {
                    *path = longer;
                }
            }
        }
        variables
    }
}

/// `variables` without those of a terminal; one the program would inherit, as `is_inherited` says, is empty
fn for_a_program(
    mut variables: HashMap<String, String>,
    is_inherited: impl Fn(&str) -> bool,
) -> HashMap<String, String> {
    variables.retain(|name, _| {
        !LEFT_OUT.contains(&name.as_str()) && !OF_ANOTHER_TERMINAL.contains(&name.as_str())
    });
    let inherited = OF_ANOTHER_TERMINAL
        .into_iter()
        .filter(|name| is_inherited(name));
    variables.extend(inherited.map(|name| (name.to_owned(), String::new())));
    variables
}

/// What the login shell says; `None` where the app's own environment is as good
#[cfg(unix)]
fn asked(wait: Duration) -> Option<Result<HashMap<String, String>, ShellEnvError>> {
    let in_terminal = std::fs::File::open("/dev/tty").is_ok();
    // An interactive shell in a terminal needs `setsid`, which comes with Linux alone. Elsewhere an app started in a
    // terminal has the terminal's environment already.
    if in_terminal && !cfg!(target_os = "linux") {
        return None;
    }
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let asking = asking::Asking::start(shell.as_ref(), in_terminal);
    Some(asking.and_then(|mut asking| asking.answer(wait)))
}

/// Nothing to ask: the system gives every program the same environment
#[cfg(not(unix))]
fn asked(_wait: Duration) -> Option<Result<HashMap<String, String>, ShellEnvError>> {
    None
}

#[cfg(unix)]
mod asking {
    //! The run of the login shell that prints its environment.

    use super::{ShellEnvError, parse};
    use crate::task;
    use rustix::process::{Pid, Signal, kill_process_group};
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Read};
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
    use std::time::Duration;

    /// The most bytes read of what the shell prints: Linux gives a program at most 2 MiB of arguments and environment
    const OUTPUT_MAX: u64 = 4 << 20;

    /// A login shell that was asked for its environment
    pub(super) struct Asking {
        /// The first of a process group of its own
        shell: Child,
        /// What it printed up to the second marker, or to its end
        pub(super) output: Receiver<Vec<u8>>,
        /// Stands before and after the environment
        marker: String,
    }

    fn not_started(why: impl ToString) -> ShellEnvError {
        ShellEnvError::NotStarted(why.to_string())
    }

    impl Asking {
        /// Starts `shell`. In a terminal an interactive shell takes the keyboard from the app, or stops when it cannot,
        /// so it gets a session of its own there.
        pub(super) fn start(shell: &Path, in_terminal: bool) -> Result<Asking, ShellEnvError> {
            let mut bytes = [0; 16];
            getrandom::fill(&mut bytes).map_err(not_started)?;
            let marker = format!("{:032x}", u128::from_be_bytes(bytes));
            let mut command = if in_terminal {
                let mut command = Command::new("setsid");
                command.arg(shell);
                command
            } else {
                let mut command = Command::new(shell);
                command.process_group(0);
                command
            };
            command
                .args(["-l", "-i", "-c", &question(&marker)])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            let mut shell = command.spawn().map_err(not_started)?;
            let printed = shell.stdout.take();
            let (sender, output) = sync_channel(1);
            let end = marker.clone();
            let reader = task::spawn("login-shell", move || {
                let read = printed.map(|p| read(p, &end)).unwrap_or_default();
                // Nobody waits any more once the time is over
                let _taken = sender.send(read);
            });
            let mut asking = Asking {
                shell,
                output,
                marker,
            };
            if let Err(why) = reader {
                asking.end();
                return Err(not_started(why));
            }
            Ok(asking)
        }

        /// The variables it says within `wait`; then the shell and all it started are gone
        pub(super) fn answer(
            &mut self,
            wait: Duration,
        ) -> Result<HashMap<String, String>, ShellEnvError> {
            let output = self.output.recv_timeout(wait);
            self.end();
            match output {
                Ok(output) => parse(&output, &self.marker),
                Err(RecvTimeoutError::Timeout) => Err(ShellEnvError::TimedOut(wait)),
                Err(RecvTimeoutError::Disconnected) => Err(ShellEnvError::Unread),
            }
        }

        /// Kills the shell and what it started, which may hold the pipe open. One that is gone needs no signal.
        fn end(&mut self) {
            // Before the wait: until then no other process gets the number
            let _signalled = kill_process_group(Pid::from_child(&self.shell), Signal::KILL);
            let _killed = self.shell.kill();
            let _waited = self.shell.wait();
        }
    }

    /// The command that prints the environment between two of `marker`, the second ended by a zero byte.
    ///
    /// `/bin/sh` takes the shell's place, so every kind of shell reads the same few words. The marker is in two halves:
    /// a shell that prints each command it runs, for the title of a window, does not print the marker.
    fn question(marker: &str) -> String {
        let (first, second) = marker.split_at(marker.len() / 2);
        let mark = format!("{first} {second}");
        format!(
            r#"exec /bin/sh -c 'printf "%s%s\n" {mark}; /usr/bin/env -0; printf "%s%s\0" {mark}'"#
        )
    }

    /// What `printed` holds up to the second `marker`, its end or [`OUTPUT_MAX`]. A program the shell left behind keeps
    /// the pipe open, so the end may never come.
    fn read(printed: impl Read, marker: &str) -> Vec<u8> {
        let mut printed = BufReader::new(printed.take(OUTPUT_MAX));
        let mut output = Vec::new();
        loop {
            let mut piece = Vec::new();
            // A pipe that breaks ends the text; without its second marker it is refused
            let is_over = !matches!(printed.read_until(0, &mut piece), Ok(1..));
            let is_marker = piece.strip_suffix(&[0]) == Some(marker.as_bytes());
            output.append(&mut piece);
            if is_over || is_marker {
                return output;
            }
        }
    }
}

/// The variables in `output` between two lines `marker`, each ended by a zero byte; one that is not UTF-8 stays out
#[cfg(unix)]
fn parse(output: &[u8], marker: &str) -> Result<HashMap<String, String>, ShellEnvError> {
    let text = String::from_utf8_lossy(output);
    let between = text
        .split_once(marker)
        .and_then(|(_greeting, rest)| rest.split_once(marker))
        .map(|(between, _farewell)| between)
        .ok_or(ShellEnvError::Unread)?;
    let variables: HashMap<String, String> = between
        .split('\0')
        .filter(|pair| !pair.contains(char::REPLACEMENT_CHARACTER))
        .filter_map(|pair| pair.trim_start_matches('\n').split_once('='))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    if variables.is_empty() {
        Err(ShellEnvError::Unread)
    } else {
        Ok(variables)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::asking::Asking;
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    /// Something that never comes fails its test after this
    const PATIENCE: Duration = Duration::from_secs(20);

    fn map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        let owned = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
        pairs.iter().map(owned).collect()
    }

    #[test]
    fn a_greeting_around_the_markers_is_left_out() {
        let output =
            b"welcome A=1\n--m--\nPATH=/bin:/usr/bin\0TEXT=two\nlines=yes\0BAD=\xff\0--m--\0bye";
        let wanted = map(&[("PATH", "/bin:/usr/bin"), ("TEXT", "two\nlines=yes")]);
        assert_eq!(parse(output, "--m--"), Ok(wanted));
    }

    #[test]
    fn an_environment_without_both_markers_is_refused() {
        for output in ["A=1", "--m--\nA=1\0", "--m--\n--m--\0", ""] {
            let read = parse(output.as_bytes(), "--m--");
            assert_eq!(read, Err(ShellEnvError::Unread), "{output:?}");
        }
    }

    #[test]
    fn no_value_is_printed_and_no_other_terminal_named() {
        let variables = map(&[
            ("TMUX", "x"),
            ("TERM", "x"),
            ("PWD", "/"),
            ("KEY", "secret"),
        ]);
        let variables = for_a_program(variables, |name| name == "TMUX" || name == "TERM");
        // An empty TERM would keep the pseudoterminal from setting its own
        assert_eq!(variables, map(&[("KEY", "secret"), ("TMUX", "")]));
        let env = ShellEnv {
            variables,
            fallback: None,
        };
        assert!(!format!("{env:?}").contains("secret"));
    }

    #[test]
    fn the_folder_of_a_program_is_last_in_its_path_and_only_once() {
        let env = ShellEnv {
            variables: map(&[("PATH", "/one:/two")]),
            fallback: None,
        };
        let path = |program: &str| env.for_program(Path::new(program)).remove("PATH");
        assert_eq!(path("/tools/codex").as_deref(), Some("/one:/two:/tools"));
        assert_eq!(path("/one/codex").as_deref(), Some("/one:/two"));
    }

    /// A shell that runs `text`, in a folder of its own
    fn shell(text: &str) -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let shell = folder.path().join("shell");
        std::fs::write(&shell, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(&shell, std::fs::Permissions::from_mode(0o755)).unwrap();
        (folder, shell)
    }

    #[test]
    fn a_shell_says_what_its_files_set() {
        // It greets, prints the command it runs, and leaves a program behind that holds its output open
        let text = "echo 'welcome A=1'\nexport FROM_FILE='two\nlines'\nsleep 600 &\necho \"$4\"\neval \"$4\"";
        let (_folder, shell) = shell(text);
        let variables = Asking::start(&shell, false)
            .unwrap()
            .answer(PATIENCE)
            .unwrap();
        assert_eq!(variables.get("FROM_FILE").unwrap(), "two\nlines");
        assert!(!variables.keys().any(|name| name.contains("welcome")));
    }

    #[test]
    fn a_shell_that_hangs_is_killed_with_its_children() {
        let (folder, shell) = shell("sleep 600 &\n: > \"$0.ready\"\nwait");
        let mut asking = Asking::start(&shell, false).unwrap();
        let start = Instant::now();
        while !folder.path().join("shell.ready").exists() {
            assert!(start.elapsed() < PATIENCE, "its child never runs");
            std::thread::yield_now();
        }
        let none = asking.answer(Duration::ZERO);
        assert_eq!(none, Err(ShellEnvError::TimedOut(Duration::ZERO)));
        // The pipe ends once nobody holds it: neither the shell nor its child
        assert!(asking.output.recv_timeout(PATIENCE).is_ok());
    }

    #[test]
    fn a_shell_that_fails_is_told_from_one_that_is_missing() {
        let (folder, shell) = shell("echo broken\nexit 3");
        let mut asking = Asking::start(&shell, false).unwrap();
        assert_eq!(asking.answer(PATIENCE), Err(ShellEnvError::Unread));
        let missing = Asking::start(&folder.path().join("none"), false).map(|_| ());
        assert!(matches!(missing, Err(ShellEnvError::NotStarted(_))));
    }
}
