//! What changed between two revisions in one report (RPT-16, RPT-17, RPT-18).

use crate::revision::{dir, git, schematic};
use better_erc::OpenOptions;
use better_erc::diff::revision::{Revision, RevisionError};
use better_erc::diff::revision_report::{BoardState, PartLineChange, RevisionReport, Sections};
use std::path::{Path, PathBuf};

const BOARDS: Sections = Sections {
    findings: false,
    ..Sections::ALL
};

fn commit(root: &Path, message: &str) {
    git(root, &["add", "-A", "."]);
    git(root, &["commit", "--quiet", "-m", message]);
}

fn write(main: &Path, name: &str, edits: &[(&str, &str)]) {
    let mut text = schematic(name);
    for (from, to) in edits {
        assert!(text.contains(from), "{from}");
        text = text.replace(from, to);
    }
    std::fs::write(main, text).unwrap();
}

/// A repository with the test schematic `name` tagged `v1`, then with `edits` tagged `v2`
fn repository(test: &str, name: &str, edits: &[(&str, &str)]) -> PathBuf {
    let root = dir(test);
    git(&root, &["init", "--quiet"]);
    let main = root.join("board.kicad_sch");
    for (tag, edits) in [("v1", &[][..]), ("v2", edits)] {
        write(&main, name, edits);
        std::fs::write(root.join("notes.txt"), tag).unwrap();
        commit(&root, tag);
        git(&root, &["tag", tag]);
    }
    main
}

fn tag(name: &str) -> Revision {
    Revision::Git(name.to_owned())
}

fn compare(
    main: &Path,
    old: &Revision,
    new: &Revision,
    sections: Sections,
) -> Result<RevisionReport, RevisionError> {
    RevisionReport::compare(main, (old, new), sections, &OpenOptions::default())
}

#[test]
fn the_same_design_has_an_empty_report() {
    let main = repository("report-same", "rail-1_unpowered_pins", &[]);
    let report = compare(&main, &tag("v1"), &tag("v2"), Sections::ALL).unwrap();
    assert!(report.is_empty(), "{report:?}");
    assert!(report.is_complete());
    assert!(report.findings.as_ref().unwrap().same > 0);
    let text = report.to_text();
    assert!(text.contains("Nets: no change\n"), "{text}");
    assert!(!text.contains("  new "), "{text}");
}

/// The files on disk are not looked at when two commits are compared, and a directory names its design
#[test]
fn two_commits_compare_without_the_files_on_disk() {
    let main = repository(
        "report-commits",
        "bom-14_mpn",
        &[("\"10k\" (at 30.75 41 0)", "\"22k\" (at 30.75 41 0)")],
    );
    write(&main, "rail-1_unpowered_pins", &[]);
    for design in [main.as_path(), main.parent().unwrap()] {
        let report = compare(design, &tag("v1"), &tag("v2"), BOARDS).unwrap();
        let text = report.to_text();
        assert!(text.contains("changed R1: Value 10k -> 22k"), "{text}");
        assert!(text.contains("Parts: 1 changed\n"), "{text}");
        assert!(text.contains("BOM lines: 1 new, 1 gone\n"), "{text}");
    }
    std::fs::remove_file(&main).unwrap();
    let report = compare(&main, &tag("v1"), &tag("v2"), BOARDS).unwrap();
    assert!(!report.is_empty());
}

/// A designator that changed is a part gone and a part new: its nets have other pins, and only the parts say so
#[test]
fn a_new_part_tells_its_pins_and_the_nets_do_not() {
    let main = repository(
        "report-once",
        "rail-1_unpowered_pins",
        &[("\"U4\"", "\"U14\"")],
    );
    let report = compare(&main, &tag("v1"), &tag("v2"), BOARDS).unwrap();
    let BoardState::Compared(board) = &report.boards[0].state else {
        panic!("{report:?}");
    };
    let nets = board.nets.as_ref().unwrap();
    assert_eq!(nets.changes, []);
    assert!(nets.by_parts > 0);
    let parts = board.parts.as_ref().unwrap();
    let names: Vec<&str> = parts.iter().map(|p| p.designator.as_str()).collect();
    assert_eq!(names, ["U4", "U14"]);
    let (PartLineChange::Removed(old), PartLineChange::Added(new)) =
        (&parts[0].change, &parts[1].change)
    else {
        panic!("{parts:?}");
    };
    assert_eq!(old, new);
    assert!(new.what.is_some());
    assert!(!new.pins.is_empty() || new.alone > 0, "{new:?}");
    // As many parts are on its BOM line as before
    assert_eq!(board.bom.as_deref(), Some(&[][..]));

    // Nobody else tells the pins when only nets are compared
    let only = Sections {
        nets: true,
        parts: false,
        bom: false,
        findings: false,
    };
    let report = compare(&main, &tag("v1"), &tag("v2"), only).unwrap();
    let BoardState::Compared(board) = &report.boards[0].state else {
        panic!("{report:?}");
    };
    assert!(!board.nets.as_ref().unwrap().changes.is_empty());
    assert_eq!(board.parts, None);
}

#[test]
fn the_markdown_has_the_counts_and_then_the_findings_first() {
    let main = repository(
        "report-markdown",
        "rail-1_unpowered_pins",
        &[("\"U4\"", "\"U14\"")],
    );
    let report = compare(&main, &tag("v1"), &tag("v2"), Sections::ALL).unwrap();
    let text = report.to_markdown();
    let at = |what: &str| {
        text.find(what)
            .unwrap_or_else(|| panic!("no {what} in\n{text}"))
    };
    assert_eq!(at("## Changes from `v1` to `v2`"), 0);
    let order = [
        at("- Findings: "),
        at("- Parts: 1 new, 1 gone"),
        at("### Findings"),
        at("**New**"),
        at("`part U14`"),
        at("### Nets"),
        at("### Parts"),
        at("- `U14`: "),
    ];
    assert!(order.is_sorted(), "{order:?}\n{text}");
    assert!(!text.contains("### BOM lines"), "{text}");
}

#[test]
fn the_json_reads_back() {
    let main = repository(
        "report-json",
        "rail-1_unpowered_pins",
        &[("\"U4\"", "\"U14\""), ("\"+3V3_OPA\"", "\"+3V3_AMP\"")],
    );
    let report = compare(&main, &tag("v1"), &tag("v2"), Sections::ALL).unwrap();
    assert!(!report.is_empty());
    let read: RevisionReport = serde_json::from_str(&report.to_json()).unwrap();
    assert_eq!(read, report);
}

#[test]
fn an_unknown_revision_is_named() {
    let main = repository("report-unknown", "bom-14_mpn", &[]);
    for name in ["v3", "--all"] {
        let unknown = RevisionError::NoSuchRevision(name.to_owned());
        let error = compare(&main, &tag("v1"), &tag(name), BOARDS).unwrap_err();
        assert_eq!(error, unknown);
        let error = compare(&main, &tag(name), &tag("v2"), BOARDS).unwrap_err();
        assert_eq!(error, unknown);
    }
}

/// No side lacks a board that the other has, so that no board can say that the links are not known
#[test]
fn a_project_file_that_no_side_can_read_is_told() {
    let main = repository("report-broken-settings", "rail-1_unpowered_pins", &[]);
    let root = main.parent().unwrap();
    std::fs::write(root.join("berc.toml"), "[links").unwrap();
    commit(root, "broken settings");
    git(root, &["tag", "v3"]);
    let report = compare(&main, &tag("v3"), &tag("v3"), BOARDS).unwrap();
    assert!(!report.is_complete(), "{report:?}");
    let text = report.to_text();
    assert!(text.contains("the linked boards: "), "{text}");
    assert!(text.contains("berc.toml"), "{text}");
}
