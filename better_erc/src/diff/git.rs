//! The files of a git revision, read from the repository's objects. The working tree and the repository are not touched.

use super::revision::{REVISION_FILE_SIZE_BYTES_MAX, RevisionError};
use erc_model::Files;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};

/// The files of a directory as a commit has them, read from git's objects: the working tree is not touched
pub(super) struct GitFiles<'a> {
    dir: &'a Path,
    revision: &'a str,
    /// The object name of the commit
    commit: String,
    /// What was read: importers look at a file several times
    read: RefCell<BTreeMap<String, Option<Vec<u8>>>>,
    /// The first file that is there and could not be read
    failed: RefCell<Option<RevisionError>>,
}

/// A file in a commit
struct Entry {
    path: String,
    symlink: bool,
    object: String,
    size_bytes: u64,
}

impl<'a> GitFiles<'a> {
    pub(super) fn open(dir: &'a Path, revision: &'a str) -> Result<GitFiles<'a>, RevisionError> {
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
        Ok(GitFiles {
            dir,
            revision,
            commit: String::from_utf8_lossy(&out.stdout).trim().to_owned(),
            read: RefCell::default(),
            failed: RefCell::default(),
        })
    }

    /// Why a file that is there could not be read
    pub(super) fn failure(&self) -> Result<(), RevisionError> {
        self.failed.borrow().clone().map_or(Ok(()), Err)
    }

    /// The files in the directory, or the one at `path`
    fn entries(&self, path: Option<&str>) -> Result<Vec<Entry>, RevisionError> {
        let path = path.map(|p| format!("./{p}"));
        let mut args = vec!["ls-tree", "-z", "-l", self.commit.as_str()];
        if let Some(path) = &path {
            args.extend(["--", path.as_str()]);
        }
        let out = git(self.dir, &args)?;
        if !out.status.success() {
            return Err(refusal(&out));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        Ok(text.split('\0').filter_map(Entry::parse).collect())
    }

    fn load(&self, path: &str) -> Result<Option<Vec<u8>>, RevisionError> {
        let entries = self.entries(Some(path))?;
        let Some(entry) = entries.first() else {
            return Ok(None);
        };
        let refused = |why: String| {
            let revision = self.revision;
            Err(RevisionError::Git(format!("{path} in {revision} {why}")))
        };
        if entry.symlink {
            return refused("is a symbolic link, which is not followed".to_owned());
        }
        if entry.size_bytes > REVISION_FILE_SIZE_BYTES_MAX {
            return refused(format!(
                "has {} bytes, at most {REVISION_FILE_SIZE_BYTES_MAX} are read",
                entry.size_bytes
            ));
        }
        // Not `git show`: it converts a file by the repository's `diff` attributes
        let out = git(self.dir, &["cat-file", "blob", &entry.object])?;
        if out.status.success() {
            Ok(Some(out.stdout))
        } else {
            Err(refusal(&out))
        }
    }

    /// Keeps the first failure for [`GitFiles::failure`]
    fn kept<T: Default>(&self, result: Result<T, RevisionError>) -> T {
        result.unwrap_or_else(|error| {
            self.failed.borrow_mut().get_or_insert(error);
            T::default()
        })
    }
}

impl Entry {
    /// A record of `git ls-tree -l`: `mode type object size<TAB>path`; `None` for a directory or a submodule
    fn parse(record: &str) -> Option<Entry> {
        let (head, path) = record.split_once('\t')?;
        let mut head = head.split_whitespace();
        let (mode, kind, object, size) = (head.next()?, head.next()?, head.next()?, head.next()?);
        (kind == "blob").then_some(())?;
        Some(Entry {
            path: path.to_owned(),
            symlink: mode == "120000",
            object: object.to_owned(),
            size_bytes: size.parse().ok()?,
        })
    }
}

impl Files for GitFiles<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if let Some(known) = self.read.borrow().get(path) {
            return known.clone();
        }
        let contents = self.kept(self.load(path));
        self.read
            .borrow_mut()
            .insert(path.to_owned(), contents.clone());
        contents
    }

    fn list(&self) -> Vec<String> {
        let entries = self.kept(self.entries(None));
        let files = entries.into_iter().filter(|e| !e.symlink);
        let mut out: Vec<String> = files.map(|e| e.path).collect();
        out.sort();
        out
    }
}

/// Runs git in `dir`, on the repository `dir` is in. It asks nothing and fetches nothing: a partial clone could
/// start a program its configuration names.
fn git(dir: &Path, args: &[&str]) -> Result<std::process::Output, RevisionError> {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| RevisionError::Git(format!("cannot be started in {}: {e}", dir.display())))
}

/// What git said when it failed
fn refusal(out: &std::process::Output) -> RevisionError {
    let text = String::from_utf8_lossy(&out.stderr);
    let text = text.trim();
    RevisionError::Git(if text.is_empty() {
        format!("failed without a message ({})", out.status)
    } else {
        text.strip_prefix("fatal: ").unwrap_or(text).to_owned()
    })
}
