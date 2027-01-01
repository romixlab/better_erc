//! One trait for every importer: KiCad (schematic, board, project), the KiCad netlist, Altium, OrCAD. An importer
//! reads a [`Source`] (a set of files behind [`Files`], so the same code runs on a directory, in memory and in a
//! wasm GUI) and returns a [`Design`] with [`ImportNote`]s for everything it did not understand: nothing is
//! silently dropped and nothing panics.

use crate::design::Design;
use std::collections::BTreeMap;
use std::fmt;

/// The files an importer may read, by path relative to the project directory (`/` separated)
pub trait Files {
    /// The contents of a file, `None` when it does not exist
    fn read(&self, path: &str) -> Option<Vec<u8>>;

    /// The contents of a regular file no larger than `bytes_max`: for a path that a file of the project names, which
    /// is not to be trusted (`/dev/zero`)
    fn read_at_most(&self, path: &str, bytes_max: usize) -> Result<Vec<u8>, ReadError> {
        let bytes = self.read(path).ok_or(ReadError::Missing)?;
        match bytes.len() > bytes_max {
            true => Err(ReadError::TooLarge(bytes_max)),
            false => Ok(bytes),
        }
    }

    /// The first bytes of a file, `bytes_max` at most, to tell what it is
    fn head(&self, path: &str, bytes_max: usize) -> Option<Vec<u8>> {
        let mut bytes = self.read(path)?;
        bytes.truncate(bytes_max);
        Some(bytes)
    }

    /// All file paths, sorted
    fn list(&self) -> Vec<String>;
}

/// Why [`Files::read_at_most`] gives no contents
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// There is none, or it cannot be opened
    Missing,
    /// A directory or a device
    NotAFile,
    /// Larger than the limit, in bytes
    TooLarge(usize),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::Missing => write!(f, "no such file"),
            ReadError::NotAFile => write!(f, "it is not a regular file"),
            ReadError::TooLarge(max) => write!(f, "it is larger than {} MB", max >> 20),
        }
    }
}

impl std::error::Error for ReadError {}

/// Files held in memory (tests, a GUI that got them dropped in, wasm)
#[derive(Clone, Debug, Default)]
pub struct MemFiles(pub BTreeMap<String, Vec<u8>>);

impl MemFiles {
    pub fn with(mut self, path: impl Into<String>, contents: impl Into<Vec<u8>>) -> MemFiles {
        self.0.insert(path.into(), contents.into());
        self
    }
}

impl Files for MemFiles {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }

    fn list(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
}

/// The files of a directory on disk; [`Files::list`] lists its top level
#[cfg(feature = "fs")]
#[derive(Clone, Debug)]
pub struct DirFiles(pub std::path::PathBuf);

#[cfg(feature = "fs")]
impl Files for DirFiles {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(self.0.join(path)).ok()
    }

    fn read_at_most(&self, path: &str, bytes_max: usize) -> Result<Vec<u8>, ReadError> {
        use std::io::Read;
        let path = self.0.join(path);
        // Asked before it is opened: opening a pipe would wait for its other end
        let about = std::fs::metadata(&path).ok().ok_or(ReadError::Missing)?;
        if !about.is_file() {
            return Err(ReadError::NotAFile);
        }
        if about.len() > bytes_max as u64 {
            return Err(ReadError::TooLarge(bytes_max));
        }
        let file = std::fs::File::open(&path).ok().ok_or(ReadError::Missing)?;
        let mut bytes = Vec::new();
        file.take(bytes_max as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()
            .ok_or(ReadError::Missing)?;
        match bytes.len() > bytes_max {
            true => Err(ReadError::TooLarge(bytes_max)),
            false => Ok(bytes),
        }
    }

    fn head(&self, path: &str, bytes_max: usize) -> Option<Vec<u8>> {
        use std::io::Read;
        let path = self.0.join(path);
        // Asked before it is opened: opening a pipe would wait for its other end
        if !std::fs::metadata(&path).ok()?.is_file() {
            return None;
        }
        let file = std::fs::File::open(&path).ok()?;
        let mut bytes = Vec::new();
        file.take(bytes_max as u64).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    fn list(&self) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(&self.0)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|e| e.file_name().to_str().map(String::from))
            .collect();
        out.sort();
        out
    }
}

/// What to import: the main file (a `.kicad_pro`, `.kicad_sch`, `.net`) among the files
pub struct Source<'a> {
    pub main: String,
    pub files: &'a dyn Files,
}

impl<'a> Source<'a> {
    pub fn new(main: impl Into<String>, files: &'a dyn Files) -> Source<'a> {
        Source {
            main: main.into(),
            files,
        }
    }

    /// A file as text (lossy UTF-8 is an error: KiCad files are UTF-8)
    pub fn text(&self, path: &str) -> Result<String, ImportError> {
        let bytes = self
            .files
            .read(path)
            .ok_or_else(|| ImportError::Missing(path.to_string()))?;
        String::from_utf8(bytes).map_err(|_| ImportError::Invalid {
            file: path.to_string(),
            message: "not UTF-8".into(),
        })
    }
}

/// How sure an importer is that it can read a source
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    No,
    /// By the file extension only
    Maybe,
    /// The contents say so
    Yes,
}

/// Options for an import
#[derive(Clone, Debug, Default)]
pub struct ImportOptions {
    /// Skip the board file even when there is one
    pub no_layout: bool,
    /// Read the design as this KiCad major version would (8, 9, 10): connectivity rules changed between
    /// versions. `None`: the version that wrote the newest file of the project.
    pub kicad_version: Option<u32>,
    /// The font family KiCad draws a text in that names none: eeschema's `appearance.default_font`. `None` or
    /// `KiCad Font`: KiCad's stroke font.
    pub default_font: Option<String>,
    /// Directories whose font files are looked in before the system's, for a text's face or the default font
    pub font_dirs: Vec<std::path::PathBuf>,
    /// The values of KiCad's path variables (`KICAD_USER_TEMPLATE_DIR`), for the drawing sheet template a project
    /// names through one. `KIPRJMOD` is the project's directory without being here.
    pub path_vars: std::collections::BTreeMap<String, String>,
}

/// What an import produced
#[derive(Clone, Debug, Default)]
pub struct Imported {
    pub design: Design,
    pub notes: Vec<ImportNote>,
}

/// Something the importer read past: an unknown s-expression, a pin without a type, an override of a field that
/// does not exist
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImportNote {
    pub file: String,
    /// Where in the file, as the importer can say it (`symbol R1`, `line 12`)
    pub at: String,
    pub kind: NoteKind,
    pub message: String,
}

/// The kind of an import note
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteKind {
    /// An element this importer does not know (a newer file format)
    Unknown,
    /// Something expected that is not there
    Missing,
    /// Present but not readable
    Invalid,
    /// Known, read, and not kept in the model
    Ignored,
    /// Two links or sources of the same fact disagree (a footprint's schematic path and its designator)
    Conflict,
}

impl fmt::Display for ImportNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.kind {
            NoteKind::Unknown => "unknown",
            NoteKind::Missing => "missing",
            NoteKind::Invalid => "invalid",
            NoteKind::Ignored => "ignored",
            NoteKind::Conflict => "conflict",
        };
        write!(f, "{}: {}: {kind}: {}", self.file, self.at, self.message)
    }
}

/// Why an import failed as a whole
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// A file the source names is not there
    Missing(String),
    /// A file is there but cannot be read as this format
    Invalid { file: String, message: String },
    /// No importer reads this source
    Unsupported(String),
    /// The file is of a format whose importer is planned and not written yet
    NotBuilt {
        file: String,
        format: &'static str,
        /// The feature that builds it (`IMP-23`)
        feature: &'static str,
    },
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::Missing(p) => write!(f, "{p}: no such file"),
            ImportError::Invalid { file, message } => write!(f, "{file}: {message}"),
            ImportError::Unsupported(p) => write!(f, "{p}: no importer reads this"),
            ImportError::NotBuilt {
                file,
                format,
                feature,
            } => write!(
                f,
                "{file}: a {format} file; its importer is not built yet ({feature})"
            ),
        }
    }
}

impl std::error::Error for ImportError {}

/// An importer of one tool's files
pub trait Importer {
    /// A short name (`kicad`, `kicad-netlist`)
    fn name(&self) -> &'static str;

    /// Whether this importer reads `src`
    fn sniff(&self, src: &Source) -> Confidence;

    /// Whether its files hold a board without a schematic. Beside a schematic or a netlist such a file is an export
    /// of the design and not the design.
    fn is_board_only(&self) -> bool {
        false
    }

    /// Reads `src` into a design
    fn import(&self, src: &Source, opts: &ImportOptions) -> Result<Imported, ImportError>;
}
