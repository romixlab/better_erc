//! The file each board of a load is read from, one path per design: what a UI opens to show a linked board by itself.

use erc_checks::link::{LinkedDef, LinkedKind};
use erc_checks::project::{design_of, pick_main};
use erc_import::Registry;
use erc_model::Design;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// KiCad's files that a design goes by, the one that stands for it first
const KICAD: [&str; 3] = ["kicad_pro", "kicad_sch", "kicad_pcb"];

/// The one file that stands for the design [`Workspace::open`](super::Workspace::open) reads at `path`, whichever of
/// its files `path` is: a KiCad project's `.kicad_pro` where there is one, else its root `.kicad_sch`. Absolute, with
/// links and `..` resolved; `None` when there is no such design. It reads the disk.
pub fn design_file(path: &Path) -> Option<PathBuf> {
    let design = design_of(path);
    let file = match design.is_dir() {
        true => design.join(pick_main(&Registry::default(), &design).ok()?),
        false => design,
    };
    let is_kicad = file
        .extension()
        .is_some_and(|e| KICAD.iter().any(|k| e == *k));
    let mut of_project = KICAD.iter().map(|k| file.with_extension(k));
    let first = of_project.find(|f| is_kicad && f.is_file());
    first.unwrap_or(file).canonicalize().ok()
}

/// [`design_file`] of each board of `design`: the first `own_boards` are read from `main` in `dir`, and the others by the
/// entry of `linked` that their instance names (`dut@A` by `dut`)
pub(super) fn of_boards(
    (dir, main): (&Path, &str),
    own_boards: usize,
    design: &Design,
    linked: &BTreeMap<String, LinkedDef>,
) -> Vec<Option<PathBuf>> {
    let own = design_file(&dir.join(main));
    let files: BTreeMap<&str, Option<PathBuf>> = linked
        .iter()
        // One that was not read is no board
        .filter(|(_, def)| def.board.is_some())
        .map(|(name, def)| (name.as_str(), linked_file(dir, def)))
        .collect();
    let boards = design.boards.iter().enumerate();
    boards
        .map(|(at, board)| {
            if at < own_boards {
                return own.clone();
            }
            let name = board.name.split_once('@').map_or(&*board.name, |(n, _)| n);
            files.get(name).cloned().flatten()
        })
        .collect()
}

fn linked_file(dir: &Path, def: &LinkedDef) -> Option<PathBuf> {
    let path = dir.join(&def.path);
    match def.kind {
        LinkedKind::Project if !path.is_dir() => None,
        LinkedKind::Project | LinkedKind::Schematic => design_file(&path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_design_has_one_file_whichever_of_its_files_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let sheet = root.join("board.kicad_sch");
        std::fs::write(&sheet, "").unwrap();
        std::fs::write(root.join("board.kicad_pcb"), "").unwrap();
        std::fs::create_dir(root.join("other")).unwrap();
        for name in [
            "board.kicad_sch",
            "board.kicad_pcb",
            "other/../board.kicad_sch",
        ] {
            let file = design_file(&root.join(name));
            assert_eq!(file.as_ref(), Some(&sheet), "{name}");
        }

        let project = root.join("board.kicad_pro");
        std::fs::write(&project, "{}").unwrap();
        for name in ["", "board.kicad_pro", "board.kicad_sch", "board.berc.toml"] {
            let file = design_file(&root.join(name));
            assert_eq!(file.as_ref(), Some(&project), "{name}");
        }
        assert_eq!(design_file(&root.join("gone.kicad_sch")), None);
        assert_eq!(design_file(&root.join("other")), None, "no design in it");
    }

    #[test]
    fn a_file_of_another_tool_stands_for_itself() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        for name in ["board.net", "board.kicad_pro"] {
            std::fs::write(root.join(name), "").unwrap();
        }
        let netlist = root.join("board.net");
        assert_eq!(design_file(&netlist), Some(netlist));
    }
}
