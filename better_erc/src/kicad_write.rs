//! KiCad files replaced by their edited text.
//!
//! All files of an edit are looked at before the first one is written: one that KiCad has open, that is
//! write-protected or that changed since it was read refuses the whole edit. Each is looked at again right before it
//! is replaced, in one step.

use erc_checks::Project;
use erc_checks::project_file::Staged;
use erc_kicad::lock::{KicadLock, held_now, sheet_held_now};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt;
use std::path::{Path, PathBuf};

/// Why an edit was not written
#[derive(Debug)]
pub enum WriteError {
    /// KiCad has the file open and would overwrite the change
    Locked {
        /// The file with the lock: the one to write, or the root schematic of its design
        file: PathBuf,
        /// Who has it open, when the lock says
        owner: Option<String>,
    },
    /// The file is not as it was read
    Changed { file: PathBuf },
    /// The file could not be read or written
    Io {
        file: PathBuf,
        error: std::io::Error,
    },
    /// A file was refused after others had been replaced, which keep their change
    Partly {
        written: Vec<PathBuf>,
        error: Box<WriteError>,
    },
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::Locked { file, owner } => {
                f.write_str(&open_in_kicad(file, owner.as_deref()))
            }
            WriteError::Changed { file } => write!(
                f,
                "{} was changed by another program meanwhile: try again",
                file.display()
            ),
            WriteError::Io { file, error } => write!(f, "{}: {error}", file.display()),
            WriteError::Partly { written, error } => {
                let names: Vec<String> = written.iter().map(|w| w.display().to_string()).collect();
                write!(f, "{error}; already written: {}", names.join(", "))
            }
        }
    }
}

impl std::error::Error for WriteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WriteError::Io { error, .. } => Some(error),
            WriteError::Partly { error, .. } => Some(error),
            WriteError::Locked { .. } | WriteError::Changed { .. } => None,
        }
    }
}

/// What is said of a file that KiCad has open, by `owner` when the lock names one
pub(crate) fn open_in_kicad(file: &Path, owner: Option<&str>) -> String {
    let by = owner.map(|o| format!(" by {o}")).unwrap_or_default();
    format!(
        "{} is open in KiCad{by}: close it there first",
        file.display()
    )
}

/// A file to replace
pub(crate) struct Rewrite<'a> {
    pub file: PathBuf,
    /// The root schematic of the design it is a sheet of; `None` for a library
    pub root: Option<&'a Path>,
    /// Its text as it was read
    pub read: &'a str,
    pub new: &'a str,
}

/// Finds the lock KiCad holds on a file, or on the root schematic given with it
type Held<'h> = &'h mut dyn FnMut(&Path, Option<&Path>) -> Option<(PathBuf, KicadLock)>;

impl Rewrite<'_> {
    /// Refuses when KiCad has the file open, or when it is not as it was read
    fn ready(&self, held: Held<'_>) -> Result<(), WriteError> {
        if let Some((file, lock)) = held(&self.file, self.root) {
            return Err(WriteError::Locked {
                file,
                owner: lock.owner,
            });
        }
        let now = std::fs::read(&self.file).map_err(|error| self.io(error))?;
        if now != self.read.as_bytes() {
            return Err(WriteError::Changed {
                file: self.file.clone(),
            });
        }
        Ok(())
    }

    /// The new text on disk beside the file. A write-protected file is refused: a rename over it would need the
    /// right to write only its directory.
    fn stage(&self) -> Result<Staged, WriteError> {
        let open = std::fs::OpenOptions::new().write(true).open(&self.file);
        open.and_then(|_| Staged::new(&self.file, self.new))
            .map_err(|error| self.io(error))
    }

    fn io(&self, error: std::io::Error) -> WriteError {
        WriteError::Io {
            file: self.file.clone(),
            error,
        }
    }
}

/// Refuses when one of the files cannot be replaced now
pub(crate) fn check_all(files: &[Rewrite<'_>]) -> Result<(), WriteError> {
    files.iter().try_for_each(|f| f.ready(&mut held))
}

/// Replaces every file, or none when one of them cannot be. One refused only between two replacements gives
/// [`WriteError::Partly`].
pub(crate) fn write_all(files: &[Rewrite<'_>]) -> Result<(), WriteError> {
    write_with(files, &mut held)
}

fn write_with(files: &[Rewrite<'_>], held: Held<'_>) -> Result<(), WriteError> {
    files.iter().try_for_each(|f| f.ready(held))?;
    let staged = files.iter().map(Rewrite::stage);
    let staged = staged.collect::<Result<Vec<Staged>, WriteError>>()?;
    // The new texts took a while to reach the disk
    files.iter().try_for_each(|f| f.ready(held))?;
    let mut written = Vec::new();
    for (f, new) in files.iter().zip(staged) {
        let done = f
            .ready(held)
            .and_then(|()| new.commit().map_err(|error| f.io(error)));
        match done {
            Ok(()) => written.push(f.file.clone()),
            Err(error) if written.is_empty() => return Err(error),
            Err(error) => {
                return Err(WriteError::Partly {
                    written,
                    error: Box::new(error),
                });
            }
        }
    }
    Ok(())
}

/// The lock KiCad holds now on `file`, on `root`, or on the root schematic of another project that has `file` as a
/// sheet: the design can be opened by one of its lower sheets, which does not name the root KiCad has locked
fn held(file: &Path, root: Option<&Path>) -> Option<(PathBuf, KicadLock)> {
    let Some(root) = root else {
        return held_now(file).map(|lock| (file.to_owned(), lock));
    };
    sheet_held_now(file, root).or_else(|| {
        let file = file.canonicalize().ok()?;
        projects_around(&file).into_iter().find_map(|project| {
            let root = project.with_extension("kicad_sch");
            let lock = held_now(&root)?;
            has_sheet(&project, &file).then_some((root, lock))
        })
    })
}

/// The projects in the nearest directory at or above that of `file` which has any
fn projects_around(file: &Path) -> Vec<PathBuf> {
    let projects = |dir: &Path| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        let mut found: Vec<PathBuf> = entries
            .map(|e| e.path())
            .filter(|p| p.extension() == Some(OsStr::new("kicad_pro")))
            .collect();
        found.sort();
        found
    };
    let mut above = file.ancestors().skip(1).map(projects);
    above.find(|p| !p.is_empty()).unwrap_or_default()
}

/// Whether `file`, a canonical path, is a sheet of `project`; one that cannot be read is taken to have it
fn has_sheet(project: &Path, file: &Path) -> bool {
    let Ok(project) = Project::open_without_parts(project) else {
        return true;
    };
    let mut sheets = project
        .imported
        .design
        .boards
        .iter()
        .flat_map(|b| &b.sheets);
    sheets.any(|s| {
        let sheet = project.dir.join(&s.file).canonicalize();
        sheet.is_ok_and(|s| s == file)
    })
}

/// The sheets of a design being edited, by file relative to its directory: as they were read and as they are to be
pub(crate) struct SheetTexts {
    dir: PathBuf,
    root: PathBuf,
    read: BTreeMap<String, String>,
    /// The new texts, as [`Project::reopen_with`] takes them
    pub edited: BTreeMap<String, Vec<u8>>,
}

impl SheetTexts {
    pub(crate) fn new(project: &Project) -> SheetTexts {
        SheetTexts {
            dir: project.dir.clone(),
            // The main file can be the `.kicad_pro`
            root: project.dir.join(&project.main).with_extension("kicad_sch"),
            read: BTreeMap::new(),
            edited: BTreeMap::new(),
        }
    }

    pub(crate) fn path(&self, file: &str) -> PathBuf {
        self.dir.join(file)
    }

    /// The text of a sheet with the edits made so far; the first call for a sheet reads its file
    pub(crate) fn text(&mut self, file: &str) -> std::io::Result<String> {
        if let Some(edited) = self.edited.get(file) {
            return Ok(String::from_utf8(edited.clone())
                .expect("SheetTexts::put made these bytes from a String"));
        }
        let text = std::fs::read_to_string(self.path(file))?;
        self.read.insert(file.to_owned(), text.clone());
        Ok(text)
    }

    /// Takes the new text of a sheet whose text was asked for
    pub(crate) fn put(&mut self, file: &str, new: String) {
        self.edited.insert(file.to_owned(), new.into_bytes());
    }

    /// Writes the edited sheets, all or none ([`write_all`]), and gives their paths
    pub(crate) fn write(&self) -> Result<Vec<PathBuf>, WriteError> {
        let files: Vec<Rewrite<'_>> = self
            .edited
            .iter()
            .map(|(file, new)| Rewrite {
                file: self.path(file),
                root: Some(&self.root),
                read: &self.read[file],
                new: std::str::from_utf8(new)
                    .expect("SheetTexts::put made these bytes from a String"),
            })
            .collect();
        write_all(&files)?;
        Ok(files.into_iter().map(|f| f.file).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory with `a.kicad_sch` and `b.kicad_sch`, both `old`
    fn scratch(test: &str) -> (PathBuf, [PathBuf; 2]) {
        let name = format!("berc-kicad-write-{test}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let files = ["a.kicad_sch", "b.kicad_sch"].map(|f| dir.join(f));
        for f in &files {
            std::fs::write(f, "old").unwrap();
        }
        (dir, files)
    }

    fn rewrites(files: &[PathBuf; 2]) -> Vec<Rewrite<'_>> {
        let rewrite = |f: &PathBuf| Rewrite {
            file: f.clone(),
            root: Some(&files[0]),
            read: "old",
            new: "new",
        };
        files.iter().map(rewrite).collect()
    }

    fn texts(files: &[PathBuf; 2]) -> [String; 2] {
        files.clone().map(|f| std::fs::read_to_string(f).unwrap())
    }

    /// Writes both files while KiCad opens `b.kicad_sch` just before the `nth` look at the locks
    fn opened_at(files: &[PathBuf; 2], nth: usize) -> Result<(), WriteError> {
        let mut looks = 0;
        write_with(&rewrites(files), &mut |f, _| {
            looks += 1;
            (looks >= nth && f == files[1]).then(|| {
                let lock = KicadLock {
                    path: erc_kicad::lock::lock_path(f),
                    owner: Some("someone@elsewhere".into()),
                };
                (f.to_owned(), lock)
            })
        })
    }

    #[test]
    fn a_file_opened_before_the_first_replacement_stops_all() {
        let (dir, files) = scratch("before");
        // The second look is the last of the first round, the fourth the last once the new texts are on disk
        for nth in [2, 4] {
            let refused = opened_at(&files, nth).unwrap_err();
            assert!(
                matches!(&refused, WriteError::Locked { file, .. } if *file == files[1]),
                "{refused:?}"
            );
            assert_eq!(texts(&files), ["old", "old"]);
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_opened_between_replacements_is_left_and_the_written_ones_are_named() {
        let (dir, files) = scratch("between");
        let refused = opened_at(&files, 6).unwrap_err();
        assert_eq!(texts(&files), ["new", "old"]);
        assert_eq!(
            refused.to_string(),
            format!(
                "{} is open in KiCad by someone@elsewhere: close it there first; already written: {}",
                files[1].display(),
                files[0].display()
            )
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_changed_since_it_was_read_stops_all() {
        let (dir, files) = scratch("changed");
        std::fs::write(&files[1], "theirs").unwrap();
        let refused = write_with(&rewrites(&files), &mut |_, _| None).unwrap_err();
        assert!(
            matches!(&refused, WriteError::Changed { file } if *file == files[1]),
            "{refused:?}"
        );
        assert_eq!(texts(&files), ["old", "theirs"]);

        std::fs::write(&files[1], "old").unwrap();
        write_with(&rewrites(&files), &mut |_, _| None).unwrap();
        assert_eq!(texts(&files), ["new", "new"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
