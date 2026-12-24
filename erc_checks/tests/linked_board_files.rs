//! A linked board is read with the files beside it: its project file with its waivers, and its parts snapshot
//! (CFG-14)

use erc_checks::{CheckOptions, CheckRun, Finding, Project, RunOptions};
use std::path::{Path, PathBuf};

const CASE: &str = "rail-18_module_schematic";
const MODULE: &str = "sensor-board";

/// A copy of the case for one test, with `files` beside the linked board
fn copy(test: &str, files: &[(&str, &str)]) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../test_schematics/sources")
        .join(CASE);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("linked_board_files-{test}"));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the copy of an earlier run");
    }
    let modules = dir.join("modules");
    std::fs::create_dir_all(&modules).expect("a new directory");
    for file in [
        format!("{CASE}.kicad_sch"),
        format!("{CASE}.berc.toml"),
        format!("modules/{MODULE}.kicad_sch"),
    ] {
        std::fs::copy(from.join(&file), dir.join(&file)).expect("a file of the case");
    }
    for (name, text) in files {
        std::fs::write(modules.join(name), text).expect("a file beside the linked board");
    }
    dir
}

fn check(dir: &Path, only: &[&str]) -> CheckRun {
    let project = Project::open(&dir.join(format!("{CASE}.kicad_sch"))).expect("it opens");
    let options = CheckOptions {
        run: RunOptions {
            only: only.iter().map(|id| (*id).to_owned()).collect(),
            ..RunOptions::default()
        },
        ..CheckOptions::default()
    };
    project.check(&options).expect("it runs")
}

/// How many warnings the linked board has by itself
fn own_warnings(run: &CheckRun) -> usize {
    let mut boards = run.report.summary.boards.iter();
    boards
        .find(|b| b.name == MODULE)
        .expect("linked")
        .own
        .warnings
}

fn on_module<'r>(run: &'r CheckRun, check: &str) -> Option<&'r Finding> {
    let mut findings = run.report.findings.iter();
    findings.find(|f| f.board == MODULE && f.check == check && f.subjects[0].kind == "board")
}

#[test]
fn the_waivers_beside_a_linked_board_hold() {
    let plain = check(&copy("plain", &[]), &["BOM-14"]);
    let own = on_module(&plain, "BOM-14").expect("found");
    assert!(own.linked_own && own.waiver.is_none());

    let waiver = "[[waiver]]\nfingerprint = \"BOM-14:board sensor-board\"\nwho = \"test\"\ndate = 2026-12-01\nreason = \"a sketch\"\n";
    let file = format!("{MODULE}.berc.toml");
    let waived = check(&copy("waived", &[(&file, waiver)]), &["BOM-14"]);
    let own = on_module(&waived, "BOM-14").expect("still in the report");
    assert!(own.waiver.is_some());
    assert_eq!(own_warnings(&waived), own_warnings(&plain) - 1);
    // The host's own findings of the same check stay
    assert_eq!(
        waived.report.summary.warnings,
        plain.report.summary.warnings
    );
}

#[test]
fn the_nets_and_checks_beside_a_linked_board_hold() {
    let text = "[nets.\"+3V3\"]\nvoltage = 1.8\n\n[checks]\ndisabled = [\"BOM-14\"]\n";
    let file = format!("{MODULE}.berc.toml");
    let dir = copy("nets", &[(&file, text)]);
    let host = dir.join(format!("{CASE}.berc.toml"));
    let mut stated = std::fs::read_to_string(&host).expect("the host's file");
    stated.push_str("\n[nets.\"/3V3_SENSOR\"]\nvoltage = 3.3\n");
    std::fs::write(&host, stated).expect("the host's file");
    let run = check(&dir, &["BOM-14"]);
    assert!(on_module(&run, "BOM-14").is_none());
    let notes = run.report.notes.iter().filter(|n| n.kind == "link");
    let notes: Vec<&str> = notes.map(|n| n.message.as_str()).collect();
    let [note] = notes[..] else {
        panic!("one note: {notes:?}")
    };
    assert!(note.contains("modules/sensor-board.berc.toml"), "{note}");
}

#[test]
fn an_unreadable_file_beside_a_linked_board_is_an_error() {
    let file = format!("{MODULE}.berc.toml");
    let dir = copy("broken", &[(&file, "[nets\n")]);
    let Err(error) = Project::open(&dir.join(format!("{CASE}.kicad_sch"))) else {
        panic!("a broken file must not be skipped")
    };
    assert!(error.to_string().contains(&file), "{error}");
}
