//! The older revision of a design, read with the project file it had.

use super::git::{self, Checkout, Commit, Wanted};
use super::revision::{Revision, RevisionError};
use crate::{CheckError, Config};
use erc_checks::project::{design_of, pick_main};
use erc_checks::{engine, link, project_file};
use erc_import::Registry;
use erc_model::{Design, DirFiles, ImportError, ImportOptions, Source};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// An older design with its linked boards
pub(super) struct Older {
    pub(super) design: Design,
    pub(super) unread: Unread,
}

/// Why linked boards of the older design are not known
#[derive(Default)]
pub(super) struct Unread {
    /// The project file does not read: no link is known
    pub(super) file: Option<RevisionError>,
    /// By the link's name (`bluepill`)
    pub(super) links: BTreeMap<String, RevisionError>,
}

impl Unread {
    /// Why the linked board `board` (`bluepill@A`) is not in the older design; `None`: it was not linked
    pub(super) fn why(&self, board: &str) -> Option<RevisionError> {
        let link = self.links.get(link_name(board));
        link.or(self.file.as_ref()).cloned()
    }
}

/// The link's name of a linked board: `bluepill` of `bluepill@A`
pub(super) fn link_name(board: &str) -> &str {
    board.split_once('@').map_or(board, |(name, _)| name)
}

/// The files of an older revision: the ones on disk, or a commit's
pub(super) struct Place {
    pub(super) dir: PathBuf,
    pub(super) main: String,
    /// The commit's name and its files
    commit: Option<(String, Checkout)>,
}

impl Place {
    /// Finds the older revision `old` of the design with the main file `main`
    pub(super) fn of(main: &Path, old: &Revision, wanted: Wanted) -> Result<Place, RevisionError> {
        match old {
            Revision::Path(path) => Place::on_disk(path),
            Revision::Git(revision) => {
                let (dir, name) = split(main);
                let checkout = Commit::open(&dir, revision)?.checkout(&name, wanted)?;
                Ok(Place {
                    dir: checkout.dir.clone(),
                    main: checkout.main.clone(),
                    commit: Some((revision.clone(), checkout)),
                })
            }
        }
    }

    fn on_disk(path: &Path) -> Result<Place, RevisionError> {
        let open = |error: CheckError| RevisionError::Open(error.to_string());
        let path = design_of(path);
        let (dir, main) = if path.is_dir() {
            let main = pick_main(&Registry::default(), &path).map_err(open)?;
            (path, main)
        } else if path.exists() {
            split(&path)
        } else {
            return Err(open(CheckError::NotFound(path)));
        };
        Ok(Place {
            dir,
            main,
            commit: None,
        })
    }

    /// The error of something of this revision, with the revision's name for a commit
    pub(super) fn error(&self, message: &str) -> RevisionError {
        RevisionError::Open(match &self.commit {
            Some((revision, checkout)) => {
                format!("revision {revision}: {}", checkout.in_repository(message))
            }
            None => message.to_owned(),
        })
    }

    /// Why the linked board at `path` cannot be read from this revision, when it is not in the repository
    pub(super) fn outside(&self, path: &str) -> Option<RevisionError> {
        let (revision, checkout) = self.commit.as_ref()?;
        (!checkout.holds(path)).then(|| {
            RevisionError::Open(format!(
                "revision {revision}: the linked board {path} is outside the repository, its state then is not known"
            ))
        })
    }

    fn import(&self) -> Result<Design, RevisionError> {
        let files = DirFiles(self.dir.clone());
        let source = Source::new(self.main.clone(), &files);
        let imported = Registry::default().import(&source, &ImportOptions::default());
        imported
            .map(|imported| imported.design)
            .map_err(|error| self.not_imported(error))
    }

    fn not_imported(&self, error: ImportError) -> RevisionError {
        match &self.commit {
            Some((revision, _)) => RevisionError::Import {
                revision: revision.clone(),
                error,
            },
            None => {
                let file = self.dir.join(&self.main);
                RevisionError::Open(CheckError::Import { file, error }.to_string())
            }
        }
    }

    /// The settings of the project file with the linked boards that read, and why others did not
    fn settings(&self) -> (Config, Unread) {
        let mut unread = Unread::default();
        let file = project_file::find(&self.dir, &self.main)
            .map(|name| project_file::load(&self.dir, &name))
            .transpose();
        let mut config = match file {
            Ok(file) => file.map(|file| file.config).unwrap_or_default(),
            Err(error) => {
                unread.file = Some(self.error(&error.to_string()));
                return (Config::default(), unread);
            }
        };
        for (name, def) in &mut config.linked {
            let board = match self.outside(&def.path) {
                Some(error) => Err(error),
                None => link::read(&self.dir, def, &ImportOptions::default(), None)
                    .map_err(|e| self.error(&format!("{}: {e}", def.path))),
            };
            match board {
                Ok(board) => def.board = Some(Arc::new(board)),
                Err(error) => {
                    unread.links.insert(name.clone(), error);
                }
            }
        }
        if let Err(message) = config.read_part_files(&self.dir) {
            unread.file = Some(self.error(&message));
        }
        (config, unread)
    }
}

/// The main file of the design at `path`, for a revision that has it too: a file as it is, also one that is only in a
/// commit, the design of a directory
pub(super) fn main_file(path: &Path) -> Result<PathBuf, RevisionError> {
    if path.exists() {
        let place = Place::on_disk(path)?;
        return Ok(place.dir.join(place.main));
    }
    Ok(path.to_path_buf())
}

/// The branches and tags of the repository that the design at `path` is in
pub(super) fn names(path: &Path) -> Vec<(String, String)> {
    if path.is_dir() {
        git::names(path)
    } else {
        git::names(&split(path).0)
    }
}

/// The directory and the name of a file
fn split(file: &Path) -> (PathBuf, String) {
    let dir = match file.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    (dir, name.into_owned())
}

/// Reads the revision `old` of the design with the main file `main`
pub(super) fn read(main: &Path, old: &Revision) -> Result<Older, RevisionError> {
    let place = Place::of(main, old, Wanted::Design)?;
    let design = place.import()?;
    let (config, unread) = place.settings();
    let (design, _) = engine::applied(&design, &config, None);
    Ok(Older {
        design: design.into_owned(),
        unread,
    })
}
