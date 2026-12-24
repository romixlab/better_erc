//! The way of the started agents into the app: a Unix socket in a folder that only this user can enter. A connection
//! first says the token of its agent; without a good one it is closed and learns nothing.

use super::token::{TEXT_LEN, Token};
use super::{answer, lock, mcp};
use crate::session::WeakSession;
use crate::task;
use better_erc::workspace::ProjectName;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a connection may take to say its token
const TOKEN_WAIT: Duration = Duration::from_secs(5);

/// How long an agent may take to read a part of an answer
const WRITE_WAIT: Duration = Duration::from_secs(30);

/// How long the listener rests after the system refused a connection, as without a free file handle
const REFUSED_WAIT: Duration = Duration::from_millis(200);

/// Most connections at once, with those that have not said their token
const CONNECTIONS_MAX: usize = 32;

/// The longest line of an agent, in bytes
const LINE_MAX: u64 = 1 << 20;

/// The agents that work, each with its token and project
type Guests = Arc<Mutex<Vec<(Token, ProjectName)>>>;

/// The open socket. Dropping it takes the socket away.
pub(super) struct Door {
    folder: PathBuf,
    socket: PathBuf,
    guests: Guests,
    is_closed: Arc<AtomicBool>,
}

/// One agent's right to ask the app. Once it is dropped the token is worth nothing, also on an open connection.
pub(super) struct Pass {
    token: Token,
    socket: PathBuf,
    guests: Guests,
}

impl Door {
    /// Opens a socket whose agents ask `session`
    pub(super) fn open(session: WeakSession) -> io::Result<Door> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let parent = runtime.filter(|dir| dir.is_absolute() && dir.is_dir());
        let parent = parent.unwrap_or_else(std::env::temp_dir);
        let name = Token::random().map_err(io::Error::other)?.to_text();
        let folder = parent.join(format!("better_erc-{}", &name[..12]));
        // Made with its mode, and refused when something of that name is there: nobody else gets in between
        std::fs::DirBuilder::new().mode(0o700).create(&folder)?;
        let door = Door {
            socket: folder.join("agents"),
            folder,
            guests: Guests::default(),
            is_closed: Arc::default(),
        };
        let listener = UnixListener::bind(&door.socket)?;
        std::fs::set_permissions(&door.socket, std::fs::Permissions::from_mode(0o600))?;
        let (guests, is_closed) = (door.guests.clone(), door.is_closed.clone());
        task::spawn("agent-door", move || {
            listen(&listener, &session, &guests, &is_closed);
        })?;
        Ok(door)
    }

    /// Lets the agent of `project` in, with a token of its own
    pub(super) fn pass(&self, project: ProjectName) -> Result<Pass, getrandom::Error> {
        let token = Token::random()?;
        lock(&self.guests).push((token.clone(), project));
        Ok(Pass {
            token,
            socket: self.socket.clone(),
            guests: self.guests.clone(),
        })
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.is_closed.store(true, Ordering::Release);
        lock(&self.guests).clear();
        // Wakes the listener, which sees that it is over
        UnixStream::connect(&self.socket).ok();
        let gone = std::fs::remove_file(&self.socket);
        if let Err(e) = gone.and_then(|()| std::fs::remove_dir(&self.folder)) {
            log::warn!("the agents' socket {} stays: {e}", self.socket.display());
        }
    }
}

impl Pass {
    /// The variables that let the agent's server in
    pub(super) fn variables(&self) -> io::Result<[(String, String); 2]> {
        let socket = self
            .socket
            .to_str()
            .ok_or_else(|| io::Error::other(format!("{} is not Unicode", self.socket.display())))?;
        Ok([
            (super::SOCKET_VARIABLE.to_owned(), socket.to_owned()),
            (super::TOKEN_VARIABLE.to_owned(), self.token.to_text()),
        ])
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        lock(&self.guests).retain(|(token, _)| *token != self.token);
    }
}

fn listen(listener: &UnixListener, session: &WeakSession, guests: &Guests, is_closed: &AtomicBool) {
    let open = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        if is_closed.load(Ordering::Acquire) {
            return;
        }
        let stream = match stream {
            Ok(stream) => stream,
            Err(e) => {
                log::warn!("a connection of an agent failed: {e}");
                std::thread::sleep(REFUSED_WAIT);
                continue;
            }
        };
        if open.load(Ordering::Acquire) >= CONNECTIONS_MAX {
            log::warn!("more than {CONNECTIONS_MAX} connections of agents: one is refused");
            continue;
        }
        let place = Taken::new(&open);
        let (session, guests) = (session.clone(), guests.clone());
        let served = task::spawn("agent-guest", move || {
            let _place = place;
            // An agent that went away is no fault
            if let Err(e) = serve(&stream, &session, &guests) {
                log::debug!("the connection of an agent ended: {e}");
            }
        });
        if let Err(e) = served {
            log::error!("no thread serves an agent: {e}");
        }
    }
}

/// One of the [`CONNECTIONS_MAX`] places
struct Taken(Arc<AtomicUsize>);

impl Taken {
    fn new(open: &Arc<AtomicUsize>) -> Taken {
        open.fetch_add(1, Ordering::AcqRel);
        Taken(open.clone())
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// The project of the agent with `token`, while it works
fn guest(guests: &Guests, token: &Token) -> Option<ProjectName> {
    let guests = lock(guests);
    let found = guests.iter().find(|(known, _)| known == token);
    found.map(|(_, project)| project.clone())
}

fn serve(stream: &UnixStream, session: &WeakSession, guests: &Guests) -> io::Result<()> {
    stream.set_read_timeout(Some(TOKEN_WAIT))?;
    stream.set_write_timeout(Some(WRITE_WAIT))?;
    let mut said = [0; TEXT_LEN + 1];
    let mut reader = BufReader::new(stream);
    reader.read_exact(&mut said)?;
    let text = said.strip_suffix(b"\n").map(std::str::from_utf8);
    let token = text.and_then(Result::ok).and_then(Token::parse);
    let Some(token) = token.filter(|token| guest(guests, token).is_some()) else {
        log::warn!("a program without the token of a started agent was refused");
        return Ok(());
    };
    stream.set_read_timeout(None)?;
    let mut writer = stream;
    while let Some(line) = line(&mut reader)? {
        // Asked for each line: the agent may have ended meanwhile
        let Some(project) = guest(guests, &token) else {
            return Ok(());
        };
        let answer = mcp::answer(&line, |command| {
            let session = session.upgrade().ok_or("the app is closing")?;
            answer::answer(&session, &project, command)
        });
        if let Some(answer) = answer {
            let mut text = answer.to_string();
            text.push('\n');
            writer.write_all(text.as_bytes())?;
        }
    }
    Ok(())
}

/// The next line that is not empty; `None` at the end
fn line(reader: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    loop {
        let mut line = Vec::new();
        reader
            .by_ref()
            .take(LINE_MAX)
            .read_until(b'\n', &mut line)?;
        if line.is_empty() {
            return Ok(None);
        }
        if line.last() != Some(&b'\n') && line.len() as u64 == LINE_MAX {
            return Err(io::Error::other("a line of the agent is too long"));
        }
        if !line.trim_ascii().is_empty() {
            return Ok(Some(line));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn only_this_user_reaches_the_socket_and_it_goes_with_the_door() {
        let door = Door::open(WeakSession::default()).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&door.folder), 0o700);
        assert_eq!(mode(&door.socket), 0o600);
        let folder = door.folder.clone();
        drop(door);
        assert!(!folder.exists());
    }

    #[test]
    fn a_line_has_a_longest_length() {
        let mut long = io::Cursor::new(vec![b'x'; LINE_MAX as usize + 1]);
        assert!(line(&mut long).is_err());
        let mut lines = io::Cursor::new(b"\n\na\nb");
        assert_eq!(line(&mut lines).unwrap().unwrap(), b"a\n");
        assert_eq!(line(&mut lines).unwrap().unwrap(), b"b");
        assert_eq!(line(&mut lines).unwrap(), None);
    }
}
