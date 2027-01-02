//! The website of better_erc: the front page, the atlas of checks, and the interactive pages where a changed value,
//! switch or part changes what the checker says. Everything a page shows of better_erc comes from here: the catalogue
//! with its counts, and the findings of each setting of a demo, recorded by running the checker as a library.
//!
//! The sources are in `website/`: pages and demos. [`pages::build`] writes the site around the book.

pub mod atlas;
pub mod demo;
pub mod moved;
pub mod pages;
pub mod preview;
pub mod record;
pub mod sheet;

use std::fmt;
use std::path::{Path, PathBuf};

/// The version the findings are recorded with
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Why the site could not be written
#[derive(Debug)]
pub enum Error {
    Io(PathBuf, std::io::Error),
    /// What is wrong with a demo, a page or the catalogue, and where
    Source {
        at: String,
        why: String,
    },
}

impl Error {
    fn io(path: &Path, e: std::io::Error) -> Error {
        Error::Io(path.to_owned(), e)
    }

    fn demo(at: impl fmt::Display, why: impl fmt::Display) -> Error {
        Error::Source {
            at: at.to_string(),
            why: why.to_string(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(path, e) => write!(f, "{}: {e}", path.display()),
            Error::Source { at, why } => write!(f, "{at}: {why}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(_, e) => Some(e),
            Error::Source { .. } => None,
        }
    }
}

fn read(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|e| Error::io(path, e))
}

fn write(path: &Path, text: &str) -> Result<(), Error> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    std::fs::write(path, text).map_err(|e| Error::io(path, e))
}

/// Every file below a folder, sorted
fn files_below(dir: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut out = Vec::new();
    let mut left = vec![dir.to_owned()];
    while let Some(dir) = left.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))? {
            let path = entry.map_err(|e| Error::io(&dir, e))?.path();
            match path.is_dir() {
                true => left.push(path),
                false => out.push(path),
            }
        }
    }
    out.sort();
    Ok(out)
}
