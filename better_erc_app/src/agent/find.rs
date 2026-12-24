//! Where a program lies on this PC.

use std::fmt;
use std::path::{Path, PathBuf};

/// A program that is in none of the folders searched
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NotFound {
    pub(crate) program: String,
    /// The folders searched, in order
    pub(crate) searched: Vec<PathBuf>,
}

impl fmt::Display for NotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let program = &self.program;
        if self.searched.is_empty() {
            return write!(f, "{program} is not found: there is no folder to search");
        }
        let folders: Vec<_> = self
            .searched
            .iter()
            .map(|d| d.display().to_string())
            .collect();
        write!(
            f,
            "{program} is in none of the folders searched: {}",
            folders.join(", ")
        )
    }
}

impl std::error::Error for NotFound {}

/// The first file that runs `program` in the folders of `path`, a value of `PATH`, then in `installers`. A relative
/// folder is not searched: it would run a file that came with somebody's design.
pub(crate) fn find(
    program: &str,
    path: Option<&str>,
    installers: &[PathBuf],
) -> Result<PathBuf, NotFound> {
    let on_path = path.map(std::env::split_paths).into_iter().flatten();
    let mut searched: Vec<PathBuf> = Vec::new();
    for folder in on_path.chain(installers.iter().cloned()) {
        if folder.is_absolute() && !searched.contains(&folder) {
            searched.push(folder);
        }
    }
    let files = searched
        .iter()
        .flat_map(|folder| names(program).into_iter().map(|name| folder.join(name)));
    let found = files.into_iter().find(|file| may_run(file));
    found.ok_or_else(|| NotFound {
        program: program.to_owned(),
        searched,
    })
}

/// Where the agents' installers, Homebrew and npm put programs
pub(crate) fn installers() -> Vec<PathBuf> {
    let own = std::env::home_dir().into_iter().flat_map(|home| {
        [".local/bin", ".claude/local", ".npm-global/bin"].map(|at| home.join(at))
    });
    let shared = [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/home/linuxbrew/.linuxbrew/bin",
    ];
    own.chain(shared.map(PathBuf::from)).collect()
}

/// The names a file of `program` may have
fn names(program: &str) -> Vec<String> {
    if cfg!(windows) {
        [".exe", ".cmd"].map(|end| format!("{program}{end}")).into()
    } else {
        vec![program.to_owned()]
    }
}

#[cfg(unix)]
pub(crate) fn may_run(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let about = file.metadata();
    about.is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
pub(crate) fn may_run(file: &Path) -> bool {
    file.is_file()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_first_file_that_may_be_run_is_found() {
        let scratch = tempfile::tempdir().unwrap();
        let [folder, text, good, later] =
            ["folder", "text", "good", "later"].map(|name| scratch.path().join(name));
        std::fs::create_dir_all(folder.join("claude")).unwrap();
        for (place, mode) in [(&text, 0o644), (&good, 0o755), (&later, 0o755)] {
            std::fs::create_dir_all(place).unwrap();
            std::fs::write(place.join("claude"), "").unwrap();
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(place.join("claude"), mode).unwrap();
        }
        let path = std::env::join_paths([&folder, &text]).unwrap();
        let path = path.to_str().unwrap();
        let found = find("claude", Some(path), &[good.clone(), later]);
        assert_eq!(found, Ok(good.join("claude")));
        let missing = find("claude", Some(path), std::slice::from_ref(&text)).unwrap_err();
        assert_eq!(missing.searched, [folder, text], "each folder once");
        assert!(missing.to_string().contains("claude is in none"));
    }

    #[test]
    fn a_relative_folder_is_not_searched() {
        let missing = find("sh", Some(":node_modules/.bin:."), &[]).unwrap_err();
        assert_eq!(missing.searched, Vec::<PathBuf>::new());
    }
}
