//! A schematic or netlist joined with a board file of any tool: the layout that `berc check DESIGN --board FILE` adds to
//! the design

use crate::project::{CheckError, ImportRequest, OpenOptions};
use erc_import::Registry;
use erc_model::{
    Board, DirFiles, ImportError, ImportNote, ImportOptions, Imported, NoteKind, Source,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Gives the design the layout in `path`, in place of one it has: footprints go to parts by designator (a KiCad board's by
/// their link to the symbol first), pads to nets by name. What does not match is a note.
///
/// # Errors
///
/// The file cannot be read, holds no board, or holds the board of another design: none of its designators is a part's.
pub(crate) fn join(
    design: &mut Imported,
    path: &Path,
    registry: &Registry,
    import: &ImportOptions,
    opts: &OpenOptions,
) -> Result<(), CheckError> {
    let fail = |error: ImportError| CheckError::Import {
        file: path.to_path_buf(),
        error,
    };
    if !path.is_file() {
        return Err(CheckError::NotFound(path.to_path_buf()));
    }
    let main = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| CheckError::NotFound(path.to_path_buf()))?;
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let files = DirFiles(dir.clone());
    let source = Source::new(main, &files);
    let (importer, _) = registry
        .pick(&source)
        .ok_or_else(|| fail(ImportError::Unsupported(main.to_owned())))?;
    let request = ImportRequest {
        dir: &dir,
        main,
        files: &files,
        importer,
        options: import,
    };
    let read = request.from(opts.boards.as_deref()).map_err(fail)?;
    let invalid = |message: &str| {
        fail(ImportError::Invalid {
            file: main.to_owned(),
            message: message.to_owned(),
        })
    };
    let layout = read
        .design
        .boards
        .into_iter()
        .find_map(|b| b.layout)
        .ok_or_else(|| invalid("no board in it, only a schematic or a netlist"))?;
    let [board] = design.design.boards.as_mut_slice() else {
        return Err(invalid(
            "the design has several boards, and a file is one of them",
        ));
    };
    if let Some(old) = board.layout.take() {
        board.source.files.retain(|f| *f != old.file);
    }
    board.source.files.push(layout.file.clone());
    board.layout = Some(layout);
    board.finish();
    let footprints = board.layout.iter().flat_map(|l| &l.footprints);
    let (placed, strange): (Vec<_>, Vec<_>) = footprints.partition(|f| f.part.is_some());
    if placed.is_empty() && !strange.is_empty() {
        return Err(invalid(
            "the board of another design: none of its designators is a part of the schematic",
        ));
    }
    design.notes.extend(read.notes);
    design.notes.extend(unmatched(board));
    Ok(())
}

/// The nets of the board that the schematic does not name. A tool may write names in another way in each of its files, and
/// the checks that follow nets cannot use such copper. Parts that only one of the two has are `LAY-1`'s to report.
fn unmatched(board: &Board) -> Option<ImportNote> {
    let layout = board.layout.as_ref()?;
    let names: BTreeSet<&str> = layout
        .pads
        .iter()
        .filter(|p| p.net.is_none() && layout.footprint(p.footprint).part.is_some())
        .filter_map(|p| p.net_name.as_deref())
        .filter(|n| !n.is_empty())
        .collect();
    let names: Vec<&str> = names.into_iter().collect();
    (!names.is_empty()).then(|| ImportNote {
        file: layout.file.clone(),
        at: String::new(),
        kind: NoteKind::Conflict,
        message: format!(
            "the schematic has no net of this name, so checks that follow nets leave its copper out: {}",
            names.join(", ")
        ),
    })
}
