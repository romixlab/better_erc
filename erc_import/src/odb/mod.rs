//! ODB++: the whole board as a directory of text files (`matrix/matrix`, `steps/.../layers/.../features`) in one
//! archive, as Altium, Allegro, Xpedition and KiCad write it.
//!
//! The archive is recognised and unpacked in memory here; reading it is IMP-24. What the reader has to fill is a
//! [`erc_model::Layout`] with the [`erc_model::layout::BoardData`] the files state, and
//! [`crate::board_parts::board`] makes the parts, pins and nets from it. `erc_import/tests/exchange.rs` compares the
//! result with the same board read from KiCad.

use crate::archive::{self, Kind};
use erc_model::{Confidence, ImportError, ImportOptions, Imported, Importer, Source};

/// The ODB++ importer
pub struct OdbImporter;

/// The feature that builds the reader
const FEATURE: &str = "IMP-24";

/// The first bytes, enough for the mark of a tar archive
const HEAD_BYTES_MAX: usize = 512;

/// The file every job has: its layers and steps
const MATRIX: &str = "matrix/matrix";

/// The directory of the job by the path of its matrix, empty or with `/` at its end: KiCad packs what is in the
/// directory, the others the directory itself
fn root(path: &str) -> Option<&str> {
    let root = path.strip_suffix(MATRIX)?;
    (root.is_empty() || root.ends_with('/')).then_some(root)
}

impl Importer for OdbImporter {
    fn name(&self) -> &'static str {
        "odb"
    }

    fn sniff(&self, src: &Source) -> Confidence {
        let lower = src.main.to_ascii_lowercase();
        let named = [".zip", ".tgz", ".tar.gz", ".tar"]
            .iter()
            .any(|e| lower.ends_with(e));
        let head = src.files.head(&src.main, HEAD_BYTES_MAX);
        if !named || head.is_none_or(|h| Kind::of(&h).is_none()) {
            return Confidence::No;
        }
        let bytes = src
            .files
            .read_at_most(&src.main, archive::ARCHIVE_BYTES_MAX);
        let Ok(bytes) = bytes else {
            return Confidence::No;
        };
        let matrix = archive::find(&src.main, &bytes, 0, |path, _| root(path).is_some());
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
        let bytes = src
            .files
            .read_at_most(&src.main, archive::ARCHIVE_BYTES_MAX);
        let bytes = bytes.map_err(|e| invalid(e.to_string()))?;
        let files = archive::unpack(&src.main, &bytes).map_err(|e| invalid(e.to_string()))?;
        if !files.0.keys().any(|path| root(path).is_some()) {
            return Err(invalid(format!(
                "no {MATRIX} in the archive, so no ODB++ job"
            )));
        }
        Err(ImportError::NotBuilt {
            file: src.main.clone(),
            format: "ODB++",
            feature: FEATURE,
        })
    }
}
