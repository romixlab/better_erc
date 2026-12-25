//! Watches KiCad's settings and reads the colour theme again when it changes there (`VIEW-59`).

use erc_kicad::settings::{ChosenTheme, theme_among};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;

/// How long no file may change before the theme is read: KiCad writes several of them in a row
const SETTLE: Duration = Duration::from_millis(200);

/// Watches until it is dropped
#[derive(Debug)]
pub struct ThemeWatch {
    /// Wakes the thread. One waiting wake is enough: the thread reads everything again.
    wake: SyncSender<()>,
    is_over: Arc<AtomicBool>,
}

impl ThemeWatch {
    /// Calls `changed` with the theme chosen in `dirs` ([`erc_kicad::settings::dirs`]) each time it is another one than
    /// before, `known` at first. It is called on a thread of its own, which may outlive the watch for one call.
    ///
    /// # Errors
    ///
    /// The system gives no watcher or no thread.
    pub fn start(
        dirs: Vec<PathBuf>,
        known: ChosenTheme,
        changed: impl Fn(ChosenTheme) + Send + 'static,
    ) -> Result<ThemeWatch, notify::Error> {
        let (wake, woken) = sync_channel(1);
        let handler = {
            let wake = wake.clone();
            move |event: notify::Result<notify::Event>| {
                // Reading the files is an access too
                let is_read = event.is_ok_and(|e| matches!(e.kind, EventKind::Access(_)));
                if !is_read && wake.try_send(()).is_err() {
                    // Full: the thread is woken already
                }
            }
        };
        let is_over = Arc::new(AtomicBool::new(false));
        let mut watching = Watching {
            watcher: notify::recommended_watcher(handler)?,
            watched: BTreeSet::new(),
            dirs,
            known,
            is_over: is_over.clone(),
        };
        std::thread::Builder::new()
            .name("kicad-theme".to_owned())
            .spawn(move || watching.run(&woken, &changed))
            .map_err(notify::Error::io)?;
        Ok(ThemeWatch { wake, is_over })
    }
}

impl Drop for ThemeWatch {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::SeqCst);
        if self.wake.try_send(()).is_err() {
            // Full: the thread is woken already, and reads the flag then
        }
    }
}

struct Watching {
    watcher: RecommendedWatcher,
    /// The directories watched now
    watched: BTreeSet<PathBuf>,
    /// Those that can have KiCad's settings
    dirs: Vec<PathBuf>,
    known: ChosenTheme,
    is_over: Arc<AtomicBool>,
}

impl Watching {
    fn run(&mut self, woken: &Receiver<()>, changed: &dyn Fn(ChosenTheme)) {
        loop {
            // Before the read, so that no change falls between the two
            self.watch();
            let theme = theme_among(&self.dirs);
            if self.is_over.load(Ordering::SeqCst) {
                return;
            }
            if theme != self.known {
                self.known = theme.clone();
                changed(theme);
            }
            if woken.recv().is_err() {
                return;
            }
            while !self.is_over.load(Ordering::SeqCst) && woken.recv_timeout(SETTLE).is_ok() {}
        }
    }

    /// Watches the directories that are there now: of the settings, of the themes in them, and the one around them, where
    /// a new version of KiCad makes its own
    fn watch(&mut self) {
        let wanted = self.dirs.iter().flat_map(|dir| {
            let around = dir.parent().map(Path::to_path_buf);
            [Some(dir.clone()), Some(dir.join("colors")), around]
        });
        let wanted: BTreeSet<PathBuf> = wanted.flatten().filter(|d| d.is_dir()).collect();
        // The system drops the watch of a directory that goes away
        self.watched.retain(|d| wanted.contains(d));
        for dir in wanted {
            if !self.watched.contains(&dir)
                && self
                    .watcher
                    .watch(&dir, RecursiveMode::NonRecursive)
                    .is_ok()
            {
                self.watched.insert(dir);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// Only a hang takes this long
    const HANG: Duration = Duration::from_secs(60);

    #[test]
    fn a_theme_chosen_later_and_one_changed_are_told() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("10.0");
        let (tell, told) = channel();
        let tell = move |theme: ChosenTheme| tell.send(theme.theme.name).unwrap();
        let watch = ThemeWatch::start(vec![dir.clone()], ChosenTheme::default(), tell).unwrap();
        let next = || told.recv_timeout(HANG).expect("a change that is told");

        std::fs::create_dir(&dir).unwrap();
        let choose = |name: &str| {
            let text = format!(r#"{{"appearance": {{"color_theme": "{name}"}}}}"#);
            std::fs::write(dir.join("eeschema.json"), text).unwrap();
        };
        choose("_builtin_classic");
        assert_eq!(next(), "KiCad Classic");

        // Written beside its place and moved there, as many programs save
        let write = |name: &str| {
            let text = format!(r#"{{"meta": {{"name": "{name}"}}, "schematic": {{}}}}"#);
            let new = base.path().join("new.json");
            std::fs::write(&new, text).unwrap();
            std::fs::rename(&new, dir.join("colors/own.json")).unwrap();
        };
        std::fs::create_dir(dir.join("colors")).unwrap();
        write("One");
        choose("own");
        assert_eq!(next(), "One");
        write("Two");
        assert_eq!(next(), "Two");

        drop(watch);
        // The thread ends, and what it told with goes with it
        assert!(told.recv_timeout(HANG).is_err());
    }
}
