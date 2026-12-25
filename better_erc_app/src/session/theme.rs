//! KiCad's colour theme for the sheets, read again when it changes in KiCad (`VIEW-59`).

use super::{Session, lock};
use better_erc::kicad::settings::{ChosenTheme, theme_among};
use better_erc::theme_watch::ThemeWatch;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use ve_basics::Repainter;
use ve_dash::Message;
use ve_theme::Tone;

/// Where the colour theme of the sheets comes from
#[derive(Clone, Debug)]
pub enum SheetTheme {
    /// This one
    Fixed(ChosenTheme),
    /// The one chosen in the first of these directories of KiCad's settings that has one, and again when it changes
    Settings(Vec<PathBuf>),
}

/// The theme as it is now
#[derive(Debug)]
pub(super) struct State {
    /// The watch's thread sets it
    now: Arc<Mutex<Arc<ChosenTheme>>>,
    /// The directories to watch; empty for a fixed theme
    dirs: Vec<PathBuf>,
    watch: Mutex<Option<ThemeWatch>>,
}

impl State {
    pub(super) fn new(from: SheetTheme) -> State {
        let (theme, dirs) = match from {
            SheetTheme::Fixed(theme) => (theme, Vec::new()),
            SheetTheme::Settings(dirs) => (theme_among(&dirs), dirs),
        };
        State {
            now: Arc::new(Mutex::new(Arc::new(theme))),
            dirs,
            watch: Mutex::default(),
        }
    }

    /// Reads the theme again whenever it changes, until [`State::end`], and wakes the window then
    pub(super) fn watch(&self, repainter: Repainter) -> Result<(), String> {
        if self.dirs.is_empty() {
            return Ok(());
        }
        let known = ChosenTheme::clone(&lock(&self.now));
        let now = self.now.clone();
        let changed = move |theme| {
            *lock(&now) = Arc::new(theme);
            repainter.repaint();
        };
        let watch = ThemeWatch::start(self.dirs.clone(), known, changed);
        *lock(&self.watch) = Some(watch.map_err(|e| e.to_string())?);
        Ok(())
    }

    pub(super) fn end(&self) {
        drop(lock(&self.watch).take());
    }
}

impl Session {
    /// KiCad's colour theme as it is now
    pub(crate) fn sheet_theme(&self) -> Arc<ChosenTheme> {
        lock(&self.0.sheet_theme.now).clone()
    }

    /// Starts to follow KiCad's theme, and says so when that cannot be done
    pub(super) fn follow_theme(&self, repainter: Repainter) {
        if let Err(why) = self.0.sheet_theme.watch(repainter) {
            let text = format!("A theme changed in KiCad shows only after a restart: {why}");
            self.say(Message::new(Tone::Warn, text));
        }
    }
}
