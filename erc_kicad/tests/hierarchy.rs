//! Sheet files outside the project's directory (`IMP-13`)

use erc_model::{DirFiles, Files, ImportOptions, Imported, MemFiles, NoteKind};
use std::path::Path;

const DESIGN: &str = "wire-6_global_on_one_sheet";
const MAIN: &str = "board.kicad_sch";

/// The files of the test design by name: its root sheet and the sheets in it
fn files() -> (String, Vec<(String, String)>) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../test_schematics/sources")
        .join(DESIGN);
    let files = DirFiles(dir);
    let text = |name: &str| String::from_utf8(files.read(name).unwrap()).unwrap();
    let root = format!("{DESIGN}.kicad_sch");
    let names = files.list().into_iter();
    let sheets = names.filter(|n| n.ends_with(".kicad_sch") && *n != root);
    (text(&root), sheets.map(|n| (n.clone(), text(&n))).collect())
}

/// The design with its sheets in the directory `to`, `/` at its end, named so in the root sheet
fn with_sheets_in(to: &str) -> MemFiles {
    let (mut root, sheets) = files();
    assert!(!sheets.is_empty());
    let mut out = MemFiles::default();
    for (name, text) in sheets {
        let (was, now) = (format!("\"{name}\""), format!("\"{to}{name}\""));
        assert!(root.contains(&was), "{name}");
        root = root.replace(&was, &now);
        out = out.with(format!("{to}{name}"), text);
    }
    out.with(MAIN, root)
}

fn import(files: &dyn Files) -> Imported {
    erc_kicad::project::read(files, MAIN, &ImportOptions::default()).unwrap()
}

/// The nets with their pins
fn nets(imported: &Imported) -> Vec<(String, usize)> {
    let nets = &imported.design.boards[0].nets;
    nets.iter()
        .map(|n| (n.name.clone(), n.pins.len()))
        .collect()
}

#[test]
fn a_sheet_outside_the_project_directory_is_read() {
    let inside = import(&with_sheets_in(""));
    assert!(inside.design.boards[0].sheets.len() > 1);
    for to in ["../shared/", "../../lib/usb/", "/lib/"] {
        let outside = import(&with_sheets_in(to));
        assert_eq!(nets(&outside), nets(&inside), "{to}");
        let (a, b) = (&outside.design.boards[0], &inside.design.boards[0]);
        assert_eq!(a.parts.len(), b.parts.len(), "{to}");
        assert!(a.sheets[1].file.starts_with(to), "{}", a.sheets[1].file);
    }
}

#[test]
fn a_sheet_that_names_the_root_from_outside_ends() {
    let (root, sheets) = files();
    let name = format!("\"{}\"", sheets[0].0);
    let root = root.replace(&name, &format!("\"../hw/{MAIN}\""));
    // What the disk gives when the project's directory is `hw`
    let files = MemFiles::default()
        .with(MAIN, root.clone())
        .with(format!("../hw/{MAIN}"), root);
    let imported = import(&files);
    let itself = |n: &&erc_model::ImportNote| n.message.contains("contains itself");
    let notes: Vec<_> = imported.notes.iter().filter(itself).collect();
    assert!(!notes.is_empty());
    assert!(notes.iter().all(|n| n.kind == NoteKind::Invalid));
    assert!(imported.design.boards[0].sheets.len() <= sheets.len());
}
