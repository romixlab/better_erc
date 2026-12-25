//! [`BoardCache`]: imports kept by what shapes them, so a board opened alone and linked to another project is
//! imported once.

use super::OpenSpec;
use super::inputs::{Hash, Inputs, hash, hash_names, plain};
use erc_checks::{BoardSource, ImportRequest};
use erc_model::{Files, ImportError, Imported, ReadError};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

/// What an import is of: the main file by its resolved path, the importer and every import option
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    dir: PathBuf,
    main: String,
    importer: &'static str,
    /// The debug text of the options, so an option added later is part of the key too
    options: String,
}

/// What an import read of its file set
#[derive(Clone, Debug, Default)]
struct Reads {
    /// By path in the file set; `None`: asked for and not there
    files: BTreeMap<String, Option<Hash>>,
    listing: Option<Hash>,
}

impl Reads {
    /// Whether `files` still give what was read
    fn hold(&self, files: &dyn Files) -> bool {
        self.files
            .iter()
            .all(|(path, was)| files.read(path).map(|b| hash(&b)) == *was)
            && self
                .listing
                .is_none_or(|was| hash_names(&files.list()) == was)
    }

    fn note(&self, dir: &Path, inputs: &mut Inputs) {
        for (path, hash) in &self.files {
            inputs.file(&dir.join(path), *hash);
        }
        if let Some(hash) = self.listing {
            inputs.listing(dir, hash);
        }
    }

    /// The reads of files that were picked one by one. A name that is none of theirs has no place on disk, and what
    /// is beside them does not count.
    fn note_picked(&self, picked: &BTreeMap<String, PathBuf>, inputs: &mut Inputs) {
        for (name, hash) in &self.files {
            if let Some(path) = picked.get(name) {
                inputs.file(path, *hash);
            }
        }
    }
}

/// A file set that writes down what is read of it
struct Recording<'a> {
    files: &'a dyn Files,
    reads: RefCell<Reads>,
}

impl Files for Recording<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let bytes = self.files.read(path);
        let now = bytes.as_deref().map(hash);
        let mut reads = self.reads.borrow_mut();
        reads.files.entry(path.to_owned()).or_insert(now);
        bytes
    }

    fn read_at_most(&self, path: &str, bytes_max: usize) -> Result<Vec<u8>, ReadError> {
        let read = self.files.read_at_most(path, bytes_max);
        let now = match &read {
            Ok(bytes) => Some(hash(bytes)),
            Err(ReadError::Missing) => None,
            // What is noted is read again without a limit, to see whether it changed
            Err(ReadError::NotAFile | ReadError::TooLarge(_)) => return read,
        };
        let mut reads = self.reads.borrow_mut();
        reads.files.entry(path.to_owned()).or_insert(now);
        read
    }

    fn list(&self) -> Vec<String> {
        let names = self.files.list();
        let now = hash_names(&names);
        self.reads.borrow_mut().listing.get_or_insert(now);
        names
    }
}

/// A kept import
#[derive(Clone, Debug)]
struct Kept {
    imported: Arc<Imported>,
    reads: Reads,
    /// When it was last given, on the cache's own count
    used: u64,
}

#[derive(Debug)]
enum Slot {
    /// A thread checks or imports it; others wait
    Busy,
    Kept(Kept),
}

#[derive(Debug, Default)]
struct State {
    slots: BTreeMap<Key, Slot>,
    /// Counts the uses, to find the import used longest ago
    clock: u64,
    imports: u64,
}

/// Imports kept while their files' contents stay the same
#[derive(Debug)]
pub(super) struct BoardCache {
    state: Mutex<State>,
    free: Condvar,
    boards_max: usize,
}

impl BoardCache {
    /// A cache of at most `boards_max` imports; the one used longest ago makes room
    pub(super) fn new(boards_max: usize) -> BoardCache {
        BoardCache {
            state: Mutex::default(),
            free: Condvar::new(),
            boards_max,
        }
    }

    /// How many imports ran, those that failed included
    pub(super) fn imports(&self) -> u64 {
        self.lock().imports
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .expect("nothing panics while the cache is locked")
    }

    /// Takes the slot of `key` for this thread, after any other is done with it, with the import kept there
    fn claim(&self, key: &Key) -> (Claim<'_>, Option<Kept>) {
        let mut state = self.lock();
        while matches!(state.slots.get(key), Some(Slot::Busy)) {
            state = self
                .free
                .wait(state)
                .expect("nothing panics while the cache is locked");
        }
        let kept = match state.slots.insert(key.clone(), Slot::Busy) {
            Some(Slot::Kept(kept)) => Some(kept),
            _ => None,
        };
        let claim = Claim {
            cache: self,
            key: key.clone(),
        };
        (claim, kept)
    }

    /// The import of `request`, kept or new, and what it read of the files
    fn get(&self, request: &ImportRequest) -> (Result<Arc<Imported>, ImportError>, Reads) {
        let dir = request.dir;
        let key = Key {
            dir: dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf()),
            main: request.main.to_owned(),
            importer: request.importer.name(),
            options: format!("{:?}", request.options),
        };
        let (claim, kept) = self.claim(&key);
        if let Some(kept) = kept.filter(|k| k.reads.hold(request.files)) {
            let (imported, reads) = (kept.imported.clone(), kept.reads.clone());
            claim.keep(kept);
            return (Ok(imported), reads);
        }
        let recording = Recording {
            files: request.files,
            reads: RefCell::default(),
        };
        let imported = ImportRequest {
            files: &recording,
            ..*request
        }
        .run();
        let reads = recording.reads.into_inner();
        self.lock().imports += 1;
        let imported = imported.map(Arc::new);
        if let Ok(imported) = &imported {
            claim.keep(Kept {
                imported: imported.clone(),
                reads: reads.clone(),
                used: 0,
            });
        }
        (imported, reads)
    }
}

/// A slot this thread holds; dropped without an import (an error, a panic), the slot is empty again
struct Claim<'c> {
    cache: &'c BoardCache,
    key: Key,
}

impl Claim<'_> {
    fn keep(self, kept: Kept) {
        let mut state = self.cache.lock();
        state.clock += 1;
        let used = state.clock;
        state
            .slots
            .insert(self.key.clone(), Slot::Kept(Kept { used, ..kept }));
        while state.slots.len() > self.cache.boards_max {
            let oldest = state
                .slots
                .iter()
                .filter_map(|(key, slot)| match slot {
                    Slot::Kept(kept) => Some((kept.used, key)),
                    Slot::Busy => None,
                })
                .min()
                .map(|(_, key)| key.clone());
            match oldest {
                Some(key) => state.slots.remove(&key),
                None => break,
            };
        }
    }
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        let mut state = self.cache.lock();
        if matches!(state.slots.get(&self.key), Some(Slot::Busy)) {
            state.slots.remove(&self.key);
        }
        drop(state);
        self.cache.free.notify_all();
    }
}

/// The cache as one open uses it, with the files its imports rest on
#[derive(Debug)]
pub(super) struct CachedOpen {
    cache: Arc<BoardCache>,
    /// The design whose files were picked one by one
    picked: Option<Picked>,
    inputs: Mutex<Inputs>,
}

/// Files picked one by one, from anywhere
#[derive(Debug)]
struct Picked {
    main: PathBuf,
    /// The main file and the others by the names the import knows them by
    files: BTreeMap<String, PathBuf>,
}

impl Picked {
    fn of(spec: &OpenSpec) -> Option<Picked> {
        if spec.others.is_empty() {
            return None;
        }
        let name = |p: &PathBuf| Some((p.file_name()?.to_str()?.to_owned(), p.clone()));
        let files = std::iter::once(&spec.path).chain(&spec.others);
        Some(Picked {
            main: plain(&spec.path),
            files: files.filter_map(name).collect(),
        })
    }
}

impl CachedOpen {
    /// For the open of `spec`
    pub(super) fn new(cache: Arc<BoardCache>, spec: &OpenSpec) -> CachedOpen {
        CachedOpen {
            cache,
            picked: Picked::of(spec),
            inputs: Mutex::default(),
        }
    }

    /// The files the imports so far rest on, a failed one's included
    pub(super) fn inputs(&self) -> Inputs {
        self.inputs
            .lock()
            .expect("nothing panics while the inputs are locked")
            .clone()
    }
}

impl BoardSource for CachedOpen {
    fn import(&self, request: &ImportRequest) -> Result<Arc<Imported>, ImportError> {
        let (imported, reads) = self.cache.get(request);
        let mut met = Inputs::default();
        let main = plain(&request.dir.join(request.main));
        match self.picked.as_ref().filter(|p| p.main == main) {
            Some(picked) => reads.note_picked(&picked.files, &mut met),
            None => reads.note(request.dir, &mut met),
        }
        self.inputs
            .lock()
            .expect("nothing panics while the inputs are locked")
            .extend(&met);
        imported
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::{Confidence, ImportOptions, Importer, MemFiles, Source};

    /// Reads its main file and `sub`, and fails on a main file that says so
    struct TwoFiles;

    impl Importer for TwoFiles {
        fn name(&self) -> &'static str {
            "two"
        }

        fn sniff(&self, _: &Source) -> Confidence {
            Confidence::Yes
        }

        fn import(&self, src: &Source, _: &ImportOptions) -> Result<Imported, ImportError> {
            let text = src.text(&src.main)?;
            src.files.read("sub");
            match text.as_str() {
                "bad" => Err(ImportError::Unsupported(text)),
                _ => Ok(Imported::default()),
            }
        }
    }

    fn get(cache: &BoardCache, main: &str, files: &MemFiles, options: &ImportOptions) -> bool {
        let request = ImportRequest {
            dir: Path::new("nowhere"),
            main,
            files,
            importer: &TwoFiles,
            options,
        };
        cache.get(&request).0.is_ok()
    }

    #[test]
    fn an_import_is_kept_while_nothing_it_read_changes() {
        let cache = BoardCache::new(8);
        let options = ImportOptions::default();
        let files = MemFiles::default().with("a", "1").with("other", "1");
        assert!(get(&cache, "a", &files, &options));
        assert!(get(
            &cache,
            "a",
            &files.clone().with("other", "2"),
            &options
        ));
        assert_eq!(cache.imports(), 1, "a file it never read");
        let with_sub = files.clone().with("sub", "1");
        assert!(get(&cache, "a", &with_sub, &options));
        assert_eq!(cache.imports(), 2, "a file it looked for appears");
        assert!(get(&cache, "a", &with_sub.with("sub", "2"), &options));
        assert_eq!(cache.imports(), 3, "a file it read changes");
        let other = ImportOptions {
            no_layout: true,
            ..ImportOptions::default()
        };
        assert!(get(&cache, "a", &files, &other));
        assert_eq!(cache.imports(), 4, "other options");
    }

    #[test]
    fn a_file_beyond_its_limit_is_not_noted() {
        let files = MemFiles::default()
            .with("small", "1")
            .with("large", "12345");
        let recording = Recording {
            files: &files,
            reads: RefCell::default(),
        };
        assert!(recording.read_at_most("small", 4).is_ok());
        assert_eq!(recording.read_at_most("gone", 4), Err(ReadError::Missing));
        assert_eq!(
            recording.read_at_most("large", 4),
            Err(ReadError::TooLarge(4))
        );
        let noted = recording.reads.into_inner().files;
        assert_eq!(noted.keys().collect::<Vec<_>>(), ["gone", "small"]);
        assert!(noted["gone"].is_none() && noted["small"].is_some());
    }

    #[test]
    fn a_failed_import_is_not_kept_and_frees_its_slot() {
        let cache = BoardCache::new(8);
        let options = ImportOptions::default();
        let bad = MemFiles::default().with("a", "bad");
        assert!(!get(&cache, "a", &bad, &options));
        assert!(!get(&cache, "a", &bad, &options));
        assert!(get(&cache, "a", &bad.with("a", "good"), &options));
        assert_eq!(cache.imports(), 3);
    }

    #[test]
    fn the_import_used_longest_ago_makes_room() {
        let cache = BoardCache::new(2);
        let options = ImportOptions::default();
        let files = MemFiles::default()
            .with("a", "1")
            .with("b", "1")
            .with("c", "1");
        for main in ["a", "b", "a", "c"] {
            assert!(get(&cache, main, &files, &options));
        }
        assert_eq!(cache.imports(), 3);
        assert!(get(&cache, "a", &files, &options));
        assert_eq!(cache.imports(), 3, "used after b");
        assert!(get(&cache, "b", &files, &options));
        assert_eq!(cache.imports(), 4);
    }
}
