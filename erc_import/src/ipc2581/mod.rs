//! IPC-2581 (DPMX): the whole board in one XML file, as Altium, Allegro, Xpedition and KiCad write it, on its own or in
//! a zip archive.
//!
//! The file is recognised here; reading it is IMP-23. What the reader has to fill is a [`erc_model::Layout`] with the
//! [`erc_model::layout::BoardData`] the file states, and [`crate::board_parts::board`] makes the parts, pins and nets
//! from it. `erc_import/tests/exchange.rs` compares the result with the same board read from KiCad.

use crate::archive::{self, Kind};
use erc_model::{Confidence, ImportError, ImportOptions, Imported, Importer, Source};

/// The IPC-2581 importer
pub struct Ipc2581Importer;

/// The feature that builds the reader
const FEATURE: &str = "IMP-23";

/// The root element stands in the first bytes, after the XML declaration and comments
const HEAD_BYTES_MAX: usize = 4_096;

/// The mark of the root element
const ROOT: &[u8] = b"<IPC-2581";

/// Whether a file begins as an IPC-2581 document
fn is_document(head: &[u8]) -> bool {
    let head = &head[..head.len().min(HEAD_BYTES_MAX)];
    head.windows(ROOT.len()).any(|w| w == ROOT)
}

/// Whether the source is such a document, or an archive of one
fn is_ipc2581(src: &Source) -> bool {
    let Some(head) = src.files.head(&src.main, HEAD_BYTES_MAX) else {
        return false;
    };
    if Kind::of(&head) != Some(Kind::Zip) {
        return is_document(&head);
    }
    let Ok(bytes) = src
        .files
        .read_at_most(&src.main, archive::ARCHIVE_BYTES_MAX)
    else {
        return false;
    };
    let found = archive::find(&src.main, &bytes, HEAD_BYTES_MAX as u64, |_, head| {
        is_document(head)
    });
    matches!(found, Ok(Some(_)))
}

impl Importer for Ipc2581Importer {
    fn name(&self) -> &'static str {
        "ipc2581"
    }

    fn sniff(&self, src: &Source) -> Confidence {
        let lower = src.main.to_ascii_lowercase();
        let named = [".xml", ".cvg", ".ipc", ".zip"]
            .iter()
            .any(|e| lower.ends_with(e));
        if named && is_ipc2581(src) {
            Confidence::Yes
        } else {
            Confidence::No
        }
    }

    fn is_board_only(&self) -> bool {
        true
    }

    fn import(&self, src: &Source, _opts: &ImportOptions) -> Result<Imported, ImportError> {
        Err(ImportError::NotBuilt {
            file: src.main.clone(),
            format: "IPC-2581",
            feature: FEATURE,
        })
    }
}
