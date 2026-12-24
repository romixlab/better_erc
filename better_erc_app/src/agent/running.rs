//! A program in its terminal.

use super::command::Conversation;
use super::living::Lease;
use super::{Access, Preset, lock};
use std::sync::{Arc, Mutex};
use ve_basics::Repainter;
use ve_pty::{End, Pty, PtySize, SendError, Sink, Start, StartError};
use ve_terminal::{Access as Rights, Report, SharedTerminal, Size};

/// What a program was started as. It stays in memory: a saved layout has nothing of it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Launch {
    pub(crate) preset: Preset,
    pub(crate) conversation: Conversation,
    /// The words of a typed command
    pub(crate) typed: Vec<String>,
}

impl std::fmt::Debug for Launch {
    /// Without the typed words: a person can type a password there
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Launch")
            .field("preset", &self.preset)
            .finish_non_exhaustive()
    }
}

impl Launch {
    /// `preset` with a new conversation; why there is none
    pub(crate) fn new(preset: Preset, typed: Vec<String>) -> Result<Launch, String> {
        let conversation = Conversation::new().map_err(|e| {
            format!("No id for a conversation: the system gives no random bytes: {e}")
        })?;
        Ok(Launch {
            preset,
            conversation,
            typed,
        })
    }

    /// The agent's own list of conversations
    pub(crate) fn pick(preset: Preset) -> Launch {
        Launch {
            preset,
            conversation: Conversation::Pick,
            typed: Vec::new(),
        }
    }

    /// The same agent, on with the conversation it had
    pub(crate) fn resumed(&self) -> Launch {
        let conversation = match &self.conversation {
            Conversation::New(id) | Conversation::Resume(id) => Conversation::Resume(id.clone()),
            Conversation::Pick => Conversation::Pick,
        };
        Launch {
            conversation,
            ..self.clone()
        }
    }
}

/// A program that was started, with its text also after its end. Dropping it ends the program.
pub(crate) struct Running {
    pub(crate) launch: Launch,
    pub(crate) terminal: SharedTerminal,
    pty: Pty,
    said: Arc<Mutex<Said>>,
    /// The tile that draws it: two would fight over the size of the screen
    tile: Mutex<Option<egui::Id>>,
}

/// What the program said beside its text
#[derive(Default)]
struct Said {
    title: Option<String>,
    /// Text for the clipboard, until a tile takes it
    clipboard: Option<String>,
    end: Option<End>,
}

impl Running {
    /// Starts the program of `start`, whose size is the terminal's
    pub(super) fn start(
        launch: Launch,
        start: Start,
        (repainter, lease, access): (Option<Repainter>, Lease, Option<Access>),
    ) -> Result<Running, StartError> {
        let terminal = SharedTerminal::new(Size::CONSOLE, Rights::PROGRAM);
        let said = Arc::<Mutex<Said>>::default();
        let feed = Feed {
            terminal: terminal.clone(),
            said: said.clone(),
            repainter,
            access,
            _lease: lease,
        };
        Ok(Running {
            launch,
            terminal,
            pty: ve_pty::start(start, feed)?,
            said,
            tile: Mutex::default(),
        })
    }

    /// The size of a terminal that no tile has shown yet
    pub(super) fn first_size() -> PtySize {
        pty_size(Size::CONSOLE)
    }

    /// Whether the tile `id` draws it; it does when no other one has it
    pub(crate) fn take(&self, id: egui::Id) -> bool {
        *lock(&self.tile).get_or_insert(id) == id
    }

    /// Gives it to the tile `id`
    pub(crate) fn seize(&self, id: egui::Id) {
        *lock(&self.tile) = Some(id);
    }

    /// The tile `id` draws it no more
    pub(crate) fn release(&self, id: egui::Id) {
        lock(&self.tile).take_if(|tile| *tile == id);
    }

    /// How it ended; `None` while it works
    pub(crate) fn end(&self) -> Option<End> {
        lock(&self.said).end.clone()
    }

    /// The title it gave its terminal
    pub(crate) fn title(&self) -> Option<String> {
        lock(&self.said).title.clone()
    }

    /// Text it wants on the clipboard, once
    pub(crate) fn take_clipboard(&self) -> Option<String> {
        lock(&self.said).clipboard.take()
    }

    /// Takes what the program said that is not text
    pub(crate) fn hear(&self, reports: Vec<Report>) {
        lock(&self.said).hear(reports);
    }

    /// Sends what was typed; why it was lost
    pub(crate) fn send(&self, bytes: &[u8]) -> Result<(), &'static str> {
        if bytes.is_empty() {
            return Ok(());
        }
        match self.pty.send(bytes) {
            // A key pressed after the end is for nobody
            Ok(()) | Err(SendError::Ended) => Ok(()),
            Err(SendError::Full) => {
                Err("The program does not read its input: what was typed is lost")
            }
            Err(SendError::TooLong) => Err("The pasted text is longer than 1 MiB: it was not sent"),
        }
    }

    /// Tells the program the size of its screen
    pub(crate) fn resize(&self, size: Size) {
        // An ended program needs none
        self.pty.resize(pty_size(size)).ok();
    }

    /// Hangs up; the program is killed when it still runs after [`ve_pty::GRACE`]
    pub(crate) fn hang_up(&self) {
        // One that has ended needs no more
        self.pty.end().ok();
    }
}

fn pty_size(size: Size) -> PtySize {
    PtySize {
        columns: size.columns,
        rows: size.rows,
    }
}

/// What the terminal says of an end
pub(crate) fn outcome(end: &End) -> String {
    match end {
        End::Code(0) => "ended".to_owned(),
        End::Code(code) => format!("ended with exit code {code}"),
        End::Signal(signal) => format!("was ended by signal {signal}"),
        End::Unknown => "ended, the system does not say how".to_owned(),
        End::Lost(why) => format!("was lost: {why}"),
    }
}

impl Said {
    fn hear(&mut self, reports: Vec<Report>) {
        for report in reports {
            match report {
                Report::Title(title) => self.title = title,
                Report::Clipboard(text) => self.clipboard = Some(text),
                // The answers are sent by who fed the terminal; the page has no place for the others yet
                _ => {}
            }
        }
    }
}

/// Takes the program's output on the thread of its pseudoterminal
struct Feed {
    terminal: SharedTerminal,
    said: Arc<Mutex<Said>>,
    repainter: Option<Repainter>,
    /// Its way to the open design, until it ends
    access: Option<Access>,
    /// Given back when the program and its children are gone
    _lease: Lease,
}

impl Feed {
    fn repaint(&self) {
        if let Some(repainter) = &self.repainter {
            repainter.repaint();
        }
    }
}

impl Sink for Feed {
    fn output(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut answers = Vec::new();
        let mut others = Vec::new();
        for report in self.terminal.feed(bytes) {
            match report {
                Report::Answer(answer) => answers.extend(answer),
                other => others.push(other),
            }
        }
        lock(&self.said).hear(others);
        self.repaint();
        answers
    }

    fn ended(&mut self, end: End) {
        self.access = None;
        lock(&self.said).end = Some(end);
        self.repaint();
    }
}
