//! The files of a git revision, written into a temporary directory from the repository's objects. The working tree and
//! the repository are not touched.
//!
//! A design rests on more than its sheets: the project file, the parts snapshot, part files, libraries and linked
//! boards, each by a path relative to the design. The directory has the layout of the repository, so all of them
//! resolve to the state the commit has.

use super::revision::{REVISION_FILE_SIZE_BYTES_MAX, REVISION_SIZE_BYTES_MAX, RevisionError};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{ChildStdout, Command, Output, Stdio};
use tempfile::TempDir;

/// What the files are for
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Wanted {
    /// Reading the design and its linked boards
    Design,
    /// Checking it: the libraries, the 3D models and the boards of linked projects too
    Check,
}

/// The largest file of a kind berc does not know that is written: a setting may name any text
const OTHER_FILE_SIZE_BYTES_MAX: u64 = 1 << 20;

/// The most branches and tags that [`names`] lists, for a shell completion
const NAMES_MAX: usize = 1000;

/// The files only a check reads
const LIBRARY_FILES: [&str; 6] = ["kicad_mod", "step", "stp", "stpz", "wrl", "wrz"];

/// The design files and the texts beside them
const DESIGN_FILES: [&str; 16] = [
    "kicad_sch",
    "kicad_sym",
    "kicad_pro",
    "kicad_wks",
    "net",
    "xml",
    "edf",
    "edn",
    "edif",
    "schdoc",
    "dat",
    "csv",
    "pos",
    "txt",
    "pdf",
    "toml",
];

/// Where the repository's top is in the temporary directory: a path of a design that leads out of the repository
/// (`../../lib`) ends in the empty directories above, not in what else the system keeps beside temporary files
const TOP: &str = "1/2/3/4/5/6/7/8";

/// A commit of the repository that a directory is in
pub(super) struct Commit<'a> {
    dir: &'a Path,
    revision: &'a str,
    /// The object name of the commit
    id: String,
}

/// A design as a commit has it, in a directory that goes away with this
pub(super) struct Checkout {
    /// Held for its drop
    _temp: TempDir,
    top: PathBuf,
    /// The design's directory
    pub(super) dir: PathBuf,
    /// The main file in [`Checkout::dir`]
    pub(super) main: String,
}

/// A file in a commit
struct Entry {
    /// From the top of the repository
    path: String,
    symlink: bool,
    object: String,
    /// `None`: the object is not in this clone
    size_bytes: Option<u64>,
}

impl<'a> Commit<'a> {
    /// The commit that `revision` names in the repository of `dir`
    pub(super) fn open(dir: &'a Path, revision: &'a str) -> Result<Commit<'a>, RevisionError> {
        let unknown = || RevisionError::NoSuchRevision(revision.to_owned());
        // No revision starts with a dash, and git would take it as an option
        if revision.starts_with('-') {
            return Err(unknown());
        }
        let commit = format!("{revision}^{{commit}}");
        let out = git(dir, &["rev-parse", "--verify", "--quiet", &commit])?;
        if !out.status.success() {
            // Quiet about a name it does not know, not about a repository it cannot use
            return Err(if out.stderr.trim_ascii().is_empty() {
                unknown()
            } else {
                refusal(&out)
            });
        }
        Ok(Commit {
            dir,
            revision,
            id: text(&out),
        })
    }

    /// Writes the design with the main file `main` in the commit's directory, and what it may rest on in the rest of
    /// the repository. Symbolic links and submodules are left out.
    pub(super) fn checkout(&self, main: &str, wanted: Wanted) -> Result<Checkout, RevisionError> {
        let out = answered(git(self.dir, &["rev-parse", "--show-prefix"])?)?;
        let prefix = text(&out);
        let args = ["ls-tree", "-r", "-z", "-l", "--full-tree", &self.id];
        let out = answered(git(self.dir, &args)?)?;
        let list = String::from_utf8_lossy(&out.stdout);
        let entries: Vec<Entry> = list.split('\0').filter_map(Entry::parse).collect();

        let main = self.main_file(&entries, &prefix, main)?;
        let main_path = format!("{prefix}{main}");
        let mut files = Vec::new();
        let mut total_bytes = 0;
        for entry in entries {
            if entry.symlink || !(entry.path == main_path || entry.is_wanted(&prefix, wanted)) {
                continue;
            }
            total_bytes += self.size_bytes(&entry)?;
            files.push(entry);
        }
        if total_bytes > REVISION_SIZE_BYTES_MAX {
            let revision = self.revision;
            return Err(RevisionError::Git(format!(
                "the design files of {revision} have {total_bytes} bytes, at most {REVISION_SIZE_BYTES_MAX} are read"
            )));
        }

        let temp = tempfile::Builder::new().prefix("berc-revision-").tempdir();
        let temp = temp.map_err(|e| self.unwritten(&e))?;
        let top = temp.path().join(TOP);
        let dir = top.join(&prefix);
        std::fs::create_dir_all(&dir).map_err(|e| self.unwritten(&e))?;
        self.write(&files, &top)?;
        Ok(Checkout {
            _temp: temp,
            top,
            dir,
            main,
        })
    }

    /// The design's main file in the commit: `main`, or its schematic when the project file or the board came later
    fn main_file(
        &self,
        entries: &[Entry],
        prefix: &str,
        main: &str,
    ) -> Result<String, RevisionError> {
        let schematic = [".kicad_pro", ".kicad_pcb"]
            .iter()
            .find_map(|end| main.strip_suffix(end))
            .map(|stem| format!("{stem}.kicad_sch"));
        for name in std::iter::once(main.to_owned()).chain(schematic) {
            let path = format!("{prefix}{name}");
            match entries.iter().find(|entry| entry.path == path) {
                Some(entry) if entry.symlink => {
                    return Err(self.refused(&path, "is a symbolic link, which is not followed"));
                }
                Some(_) => return Ok(name),
                None => {}
            }
        }
        Err(RevisionError::NotInRevision {
            file: main.to_owned(),
            revision: self.revision.to_owned(),
        })
    }

    /// The size of a file that may be written
    fn size_bytes(&self, entry: &Entry) -> Result<u64, RevisionError> {
        let path = &entry.path;
        if !is_inside(path) {
            return Err(self.refused(path, "is not a path inside a repository"));
        }
        match entry.size_bytes {
            None => Err(self.refused(path, "is not in this clone, and nothing is fetched")),
            Some(size) if size > REVISION_FILE_SIZE_BYTES_MAX => {
                let why =
                    format!("has {size} bytes, at most {REVISION_FILE_SIZE_BYTES_MAX} are read");
                Err(self.refused(path, &why))
            }
            Some(size) => Ok(size),
        }
    }

    /// Writes `files` under `top`, their contents from one git process. Not `git show` or `git archive`: they convert
    /// a file by the repository's attributes.
    fn write(&self, files: &[Entry], top: &Path) -> Result<(), RevisionError> {
        let mut child = command(self.dir, &["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| not_started(self.dir, &e))?;
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        let written = std::thread::scope(|scope| {
            // git answers while it is asked: both pipes would fill up with one thread
            scope.spawn(move || {
                let mut stdin = stdin?;
                // A closed pipe is a git that ended: the reader says so
                files
                    .iter()
                    .try_for_each(|file| writeln!(stdin, "{}", file.object))
                    .ok()
            });
            // Taken by value: git and the thread above end when a failure drops it
            stdout.map_or(Ok(()), |stdout| self.receive(files, stdout, top))
        });
        let ended = child.wait().map_err(|e| self.unwritten(&e));
        written?;
        let status = ended?;
        if status.success() {
            Ok(())
        } else {
            Err(RevisionError::Git(format!("cat-file failed ({status})")))
        }
    }

    /// Writes what `git cat-file --batch` sends: for each file `object type size`, its contents and a line end
    fn receive(
        &self,
        files: &[Entry],
        stdout: ChildStdout,
        top: &Path,
    ) -> Result<(), RevisionError> {
        let mut stdout = BufReader::new(stdout);
        for file in files {
            let mut head = String::new();
            stdout
                .read_line(&mut head)
                .map_err(|e| self.unwritten(&e))?;
            let size = file.size_bytes.unwrap_or_default();
            if head.trim_end() != format!("{} blob {size}", file.object) {
                let said = format!("cannot be read: git says `{}`", head.trim_end());
                return Err(self.refused(&file.path, &said));
            }
            let path = top.join(&file.path);
            let write = |stdout: &mut BufReader<ChildStdout>| {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                let mut out = std::fs::File::create(&path)?;
                let copied = std::io::copy(&mut stdout.by_ref().take(size), &mut out)?;
                let mut end = [0];
                stdout.read_exact(&mut end)?;
                Ok(copied)
            };
            let copied = write(&mut stdout).map_err(|e: std::io::Error| self.unwritten(&e))?;
            if copied != size {
                return Err(self.refused(&file.path, "ends early"));
            }
        }
        Ok(())
    }

    fn refused(&self, path: &str, why: &str) -> RevisionError {
        RevisionError::Git(format!("{path} in {} {why}", self.revision))
    }

    fn unwritten(&self, error: &std::io::Error) -> RevisionError {
        let revision = self.revision;
        RevisionError::Git(format!(
            "the files of {revision} cannot be written to a temporary directory: {error}"
        ))
    }
}

impl Checkout {
    /// Whether a path relative to the design's directory stays in the repository
    pub(super) fn holds(&self, path: &str) -> bool {
        let Ok(inner) = self.dir.strip_prefix(&self.top) else {
            return false;
        };
        let mut depth = inner.components().count();
        for component in Path::new(path).components() {
            match component {
                Component::Normal(_) => depth += 1,
                Component::CurDir => {}
                Component::ParentDir if depth > 0 => depth -= 1,
                _ => return false,
            }
        }
        true
    }

    /// `text` with the paths of the temporary directory as paths in the repository
    pub(super) fn in_repository(&self, text: &str) -> String {
        text.replace(&format!("{}/", self.top.display()), "")
    }
}

impl Entry {
    /// A record of `git ls-tree -l`: `mode type object size<TAB>path`; `None` for a submodule
    fn parse(record: &str) -> Option<Entry> {
        let (head, path) = record.split_once('\t')?;
        let mut head = head.split_whitespace();
        let (mode, kind, object, size) = (head.next()?, head.next()?, head.next()?, head.next()?);
        (kind == "blob").then_some(())?;
        Some(Entry {
            path: path.to_owned(),
            symlink: mode == "120000",
            object: object.to_owned(),
            size_bytes: size.parse().ok(),
        })
    }

    /// Whether a design in the directory `prefix` may rest on the file
    fn is_wanted(&self, prefix: &str, wanted: Wanted) -> bool {
        let extension = Path::new(&self.path).extension().unwrap_or_default();
        let extension = extension.to_string_lossy().to_lowercase();
        let extension = extension.as_str();
        if LIBRARY_FILES.contains(&extension) {
            wanted == Wanted::Check
        } else if extension == "kicad_pcb" {
            wanted == Wanted::Check || self.path.starts_with(prefix)
        } else {
            DESIGN_FILES.contains(&extension)
                || self
                    .size_bytes
                    .is_some_and(|size| size <= OTHER_FILE_SIZE_BYTES_MAX)
        }
    }
}

/// Whether a path from a tree object names a file below the top, and none of a repository's own
fn is_inside(path: &str) -> bool {
    let mut components = Path::new(path).components();
    !path.is_empty()
        && components.all(|component| match component {
            Component::Normal(name) => !name.eq_ignore_ascii_case(".git"),
            _ => false,
        })
}

/// git in `dir`, on the repository `dir` is in. It asks nothing and fetches nothing: a partial clone could start a
/// program its configuration names.
fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    command
}

fn git(dir: &Path, args: &[&str]) -> Result<Output, RevisionError> {
    let out = command(dir, args).output();
    out.map_err(|e| not_started(dir, &e))
}

/// The branches and tags of the repository `dir` is in with the subject of each, the newest first; empty where git
/// gives none
pub(super) fn names(dir: &Path) -> Vec<(String, String)> {
    let format = "--format=%(refname:short)%09%(contents:subject)";
    let count = format!("--count={NAMES_MAX}");
    let args = [
        "for-each-ref",
        "--sort=-creatordate",
        &count,
        format,
        "refs/heads",
        "refs/tags",
        "refs/remotes",
    ];
    let out = git(dir, &args).and_then(answered);
    let list = out.map_or(String::new(), |out| text(&out));
    let names = list.lines().filter_map(|line| line.split_once('\t'));
    names
        .map(|(name, subject)| (name.to_owned(), subject.to_owned()))
        .collect()
}

fn not_started(dir: &Path, error: &std::io::Error) -> RevisionError {
    RevisionError::Git(format!("cannot be started in {}: {error}", dir.display()))
}

/// What a command that must succeed gave
fn answered(out: Output) -> Result<Output, RevisionError> {
    if out.status.success() {
        Ok(out)
    } else {
        Err(refusal(&out))
    }
}

/// The one line a command answers with
fn text(out: &Output) -> String {
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim_end_matches(['\r', '\n']).to_owned()
}

/// What git said when it failed
fn refusal(out: &Output) -> RevisionError {
    let text = String::from_utf8_lossy(&out.stderr);
    let text = text.trim();
    RevisionError::Git(if text.is_empty() {
        format!("failed without a message ({})", out.status)
    } else {
        text.strip_prefix("fatal: ").unwrap_or(text).to_owned()
    })
}
