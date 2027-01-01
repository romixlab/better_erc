//! ODB++: the whole board as a directory of text files (`matrix/matrix`, `steps/.../layers/.../features`), on its own
//! or in one archive, as Altium, Allegro, Xpedition and KiCad write it. Versions 7 and 8 are read.
//!
//! The formats are published: [version 8.1](https://odbplusplus.com/wp-content/uploads/sites/2/2024/08/odb_spec_user.pdf)
//! and [version 7](https://odbplusplus.com/wp-content/uploads/sites/2/2020/03/ODB_Format_Description_v7.pdf). A job is
//! read file by file, by names that its matrix gives: its layers and their roles ([`matrix`]), which step is the board
//! ([`step`]), the nets and what belongs to them ([`eda`]), the parts ([`components`]), and the features of each layer
//! ([`features`]) with the symbols they are drawn with ([`symbols`]). [`board`] puts them together to an
//! [`erc_model::Layout`], and [`crate::board_parts::board`] makes the parts, pins and nets from it.
//! `erc_import/tests/odb.rs` compares the result with the same board read from KiCad.

mod board;
mod components;
mod eda;
mod features;
mod gapped;
mod geometry;
mod job;
mod lzw;
mod matrix;
mod pads;
mod paint;
mod stackup;
mod step;
mod symbols;
mod text;

use crate::archive::{self, Kind};
use erc_model::{Confidence, ImportError, ImportOptions, Imported, Importer, MemFiles, Source};

/// The ODB++ importer
pub struct OdbImporter;

/// The first bytes, enough for the mark of a tar archive
const HEAD_BYTES_MAX: usize = 512;

/// The file every job has: its layers and steps
pub(crate) const MATRIX: &str = "matrix/matrix";

/// The directory of the job by the path of its matrix, empty or with `/` at its end: KiCad packs what is in the
/// directory, the others the directory itself
fn root(path: &str) -> Option<&str> {
    let root = path.strip_suffix(MATRIX)?;
    (root.is_empty() || root.ends_with('/')).then_some(root)
}

/// The directory of a job that is not in an archive, by its matrix as the main file; `None` for another file. A project
/// opens the directory of its main file, which is then the one below the job's.
fn folder(main: &str) -> Option<&str> {
    match main {
        "matrix" => Some("../"),
        path => root(path),
    }
}

/// Whether the first bytes of a file are those of a matrix: an array of steps or layers
fn is_matrix(head: &[u8]) -> bool {
    let head = String::from_utf8_lossy(head);
    let mut lines = head
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("UNITS="));
    let first = lines.next().unwrap_or_default();
    let (array, has_brace) = match first.strip_suffix('{') {
        Some(array) => (array.trim(), true),
        None => (first, lines.next() == Some("{")),
    };
    matches!(array, "STEP" | "LAYER") && has_brace
}

impl Importer for OdbImporter {
    fn name(&self) -> &'static str {
        "odb"
    }

    fn sniff(&self, src: &Source) -> Confidence {
        let Some(head) = src.files.head(&src.main, HEAD_BYTES_MAX) else {
            return Confidence::No;
        };
        if folder(&src.main).is_some() && is_matrix(&head) {
            return Confidence::Yes;
        }
        let lower = src.main.to_ascii_lowercase();
        let named = [".zip", ".tgz", ".tar.gz", ".tar"]
            .iter()
            .any(|e| lower.ends_with(e));
        if !named || Kind::of(&head).is_none() {
            return Confidence::No;
        }
        let bytes = src
            .files
            .read_at_most(&src.main, archive::ARCHIVE_BYTES_MAX);
        let Ok(bytes) = bytes else {
            return Confidence::No;
        };
        let is_job = |path: &str, _: &[u8]| root(&path.to_lowercase()).is_some();
        let matrix = archive::find(&src.main, &bytes, 0, is_job);
        if matches!(matrix, Ok(Some(_))) {
            Confidence::Yes
        } else {
            Confidence::No
        }
    }

    fn is_board_only(&self) -> bool {
        true
    }

    fn import(&self, src: &Source, _opts: &ImportOptions) -> Result<Imported, ImportError> {
        let invalid = |message: String| ImportError::Invalid {
            file: src.main.clone(),
            message,
        };
        if let Some(root) = folder(&src.main) {
            return board::read(src.files, root, &src.main);
        }
        let bytes = src
            .files
            .read_at_most(&src.main, archive::ARCHIVE_BYTES_MAX);
        let bytes = bytes.map_err(|e| invalid(e.to_string()))?;
        let files = archive::unpack(&src.main, &bytes).map_err(|e| invalid(e.to_string()))?;
        drop(bytes);
        // The names in a job are in small letters, whatever the archive made of them
        let members = files.0.into_iter();
        let files = MemFiles(members.map(|(k, v)| (k.to_lowercase(), v)).collect());
        // Of two jobs in one archive the first
        let Some(root) = files.0.keys().find_map(|path| root(path)) else {
            return Err(invalid(format!(
                "no {MATRIX} in the archive, so no ODB++ job"
            )));
        };
        board::read(&files, root, &src.main)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_matrix_is_told_by_its_first_words() {
        for matrix in ["STEP {\n COL=1", "UNITS=MM\n\n# x\nLAYER\n{\n", "STEP{\n"] {
            assert!(is_matrix(matrix.as_bytes()), "{matrix}");
        }
        for other in ["a matrix of pins", "STEP\nLAYER {", ""] {
            assert!(!is_matrix(other.as_bytes()), "{other}");
        }
        assert_eq!(folder("matrix"), Some("../"));
        assert_eq!(folder("job/matrix/matrix"), Some("job/"));
        assert_eq!(folder("job/mymatrix/matrix"), None);
        assert_eq!(folder("board.zip"), None);
    }
}
