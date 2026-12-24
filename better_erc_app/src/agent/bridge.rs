//! The other end of the door: this program as the stdio server an agent starts, `better_erc --agent-bridge`.

use super::token::Token;
use super::{SOCKET_VARIABLE, TOKEN_VARIABLE};
use crate::task;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Carries what the agent and the app say to each other between this process's stdin and stdout and the app that
/// started the agent, until the agent closes stdin
///
/// # Errors
///
/// The app did not start this agent, or it went away.
pub fn bridge() -> Result<(), BridgeError> {
    let socket = variable(SOCKET_VARIABLE)?;
    let token = variable(TOKEN_VARIABLE)?;
    let token = token.to_str().and_then(Token::parse);
    let token = token.ok_or(BridgeError::NotStarted)?;
    let mut app = UnixStream::connect(socket).map_err(BridgeError::Gone)?;
    let said = format!("{}\n", token.to_text());
    app.write_all(said.as_bytes()).map_err(BridgeError::Lost)?;
    let is_over = Arc::new(AtomicBool::new(false));
    let (to_app, is_done) = (app.try_clone().map_err(BridgeError::Lost)?, is_over.clone());
    // A read of stdin cannot be cancelled: the thread ends with the process
    task::spawn("agent-says", move || {
        // Either end may have gone; the other direction tells
        carry(io::stdin().lock(), &to_app).ok();
        is_done.store(true, Ordering::Release);
        to_app.shutdown(Shutdown::Write).ok();
    })
    .map_err(BridgeError::Lost)?;
    carry(&app, io::stdout().lock()).map_err(BridgeError::Lost)?;
    if is_over.load(Ordering::Acquire) {
        Ok(())
    } else {
        Err(BridgeError::Refused)
    }
}

/// Passes on what comes, as soon as it comes, until the end. Not [`io::copy`]: on Linux it splices the socket into the
/// pipe, and then a message can wait in the pipe, out of its reader's reach, until the next one comes.
fn carry(mut from: impl Read, mut to: impl Write) -> io::Result<()> {
    let mut part = [0; 8192];
    loop {
        let length = match from.read(&mut part) {
            Ok(0) => return Ok(()),
            Ok(length) => length,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        to.write_all(&part[..length])?;
        to.flush()?;
    }
}

fn variable(name: &str) -> Result<OsString, BridgeError> {
    let value = std::env::var_os(name).filter(|value| !value.is_empty());
    value.ok_or(BridgeError::NotStarted)
}

/// Why the bridge ended badly
#[derive(Debug)]
pub enum BridgeError {
    /// The app did not start the agent that started this
    NotStarted,
    /// The app does not answer
    Gone(io::Error),
    /// The app closed the connection: the agent's token is worth nothing any more
    Refused,
    /// A read or a write failed
    Lost(io::Error),
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BridgeError::NotStarted => f.write_str(
                "only an agent started on the app's Agent page reaches the open design: start it there",
            ),
            BridgeError::Gone(e) => write!(f, "the app that started this agent does not answer: {e}"),
            BridgeError::Refused => {
                f.write_str("the app closed the connection: start the agent again on its Agent page")
            }
            BridgeError::Lost(e) => write!(f, "the connection to the app was lost: {e}"),
        }
    }
}

impl std::error::Error for BridgeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            BridgeError::Gone(e) | BridgeError::Lost(e) => Some(e),
            BridgeError::NotStarted | BridgeError::Refused => None,
        }
    }
}
