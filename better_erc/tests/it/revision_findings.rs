//! The findings of two revisions of a design compared (RPT-30).

use crate::revision::{dir, git, schematic};
use better_erc::diff::revision::{BoardChange, Revision, RevisionError, compare_boards};
use better_erc::diff::revision_findings::{FindingsChange, compare_findings};
use better_erc::{CheckOptions, Finding, OpenOptions, Project, Report};
use std::path::{Path, PathBuf};

/// `RAIL-1` of an amplifier whose rail nothing supplies
const FINDING: &str = "RAIL-1:net +3V3_OPA|part U4";

const WAIVER: &str = r#"
[[waiver]]
fingerprint = "RAIL-1:net +3V3_OPA|part U4"
who = "Jane Doe"
date = 2026-11-01
reason = "U4 is fitted only with its supply"
"#;

/// The check of [`FINDING`] turned off
const OFF: &str = "[checks]\ndisabled = [\"RAIL-1\"]\n";

fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "-A", "."]);
    git(dir, &["commit", "--quiet", "--allow-empty", "-m", message]);
}

/// A repository with `rail-1_unpowered_pins` in `hw/` and `committed` as its project file; the working tree has
/// `open` in its place. Gives the main file.
fn repository(test: &str, committed: &str, open: &str) -> PathBuf {
    let root = dir(test);
    let hw = root.join("hw");
    std::fs::create_dir(&hw).unwrap();
    let main = hw.join("board.kicad_sch");
    std::fs::write(&main, schematic("rail-1_unpowered_pins")).unwrap();
    std::fs::write(hw.join("board.berc.toml"), committed).unwrap();
    git(&root, &["init", "--quiet"]);
    commit(&root, "first");
    std::fs::write(hw.join("board.berc.toml"), open).unwrap();
    main
}

fn report(main: &Path) -> Report {
    let project = Project::open(main).unwrap();
    project.check(&CheckOptions::default()).unwrap().report
}

fn against_head(main: &Path) -> Result<FindingsChange, RevisionError> {
    let old = Revision::Git("HEAD".to_owned());
    compare_findings(&report(main), main, &old, &OpenOptions::default())
}

fn fingerprints(findings: &[Finding]) -> Vec<&str> {
    findings.iter().map(|f| f.fingerprint.as_str()).collect()
}

#[test]
fn the_same_design_has_the_same_findings() {
    let main = repository("findings-same", "", "");
    let change = against_head(&main).unwrap();
    assert!(change.is_empty(), "{change:?}");
    assert_eq!(change.same, report(&main).findings.len());
    assert!(change.same > 0);
}

/// The older side is checked with the parts and project file of its commit, not with those on disk
#[test]
fn a_part_that_is_gone_takes_its_findings_along() {
    let main = repository("findings-part", "", "");
    let text = std::fs::read_to_string(&main).unwrap();
    assert!(text.contains("\"U4\""));
    std::fs::write(&main, text.replace("\"U4\"", "\"U14\"")).unwrap();
    let change = against_head(&main).unwrap();
    assert!(fingerprints(&change.gone).contains(&FINDING), "{change:?}");
    let renamed = FINDING.replace("U4", "U14");
    assert!(
        fingerprints(&change.added).contains(&renamed.as_str()),
        "{change:?}"
    );
    assert!(
        !change
            .gone
            .iter()
            .chain(&change.added)
            .any(FindingsChange::waiver_only)
    );
}

#[test]
fn a_waiver_that_came_or_went_says_so() {
    let main = repository("findings-waived", "", WAIVER);
    let change = against_head(&main).unwrap();
    assert_eq!(fingerprints(&change.gone), [FINDING]);
    assert!(FindingsChange::waiver_only(&change.gone[0]));
    assert_eq!(fingerprints(&change.added), [""; 0]);

    let main = repository("findings-unwaived", WAIVER, "");
    let change = against_head(&main).unwrap();
    assert_eq!(fingerprints(&change.gone), [""; 0]);
    assert_eq!(fingerprints(&change.added), [FINDING]);
    assert!(FindingsChange::waiver_only(&change.added[0]));

    let main = repository("findings-both-waived", WAIVER, WAIVER);
    let change = against_head(&main).unwrap();
    assert!(change.is_empty(), "{change:?}");
    assert_eq!(change.same, report(&main).findings.len() - 1);
}

#[test]
fn the_older_side_has_its_own_project_file() {
    let main = repository("findings-project-file", OFF, "");
    let change = against_head(&main).unwrap();
    assert!(fingerprints(&change.added).contains(&FINDING), "{change:?}");
    assert!(
        change.added.iter().all(|f| f.check == "RAIL-1"),
        "{change:?}"
    );
    assert_eq!(fingerprints(&change.gone), [""; 0]);
}

/// A finding of a check the open side did not run is unknown, not gone
#[test]
fn a_check_that_did_not_run_has_nothing_gone() {
    let main = repository("findings-only", "", "");
    let project = Project::open(&main).unwrap();
    let mut options = CheckOptions::default();
    options.run.only = vec!["RAIL-1".to_owned()];
    let all = report(&main);
    assert!(all.findings.iter().any(|f| f.check != "RAIL-1"));
    let some = project.check(&options).unwrap().report;
    let change = FindingsChange::between(&all, &some);
    assert_eq!(fingerprints(&change.gone), [""; 0]);
}

#[test]
fn a_project_file_that_does_not_read_names_the_revision() {
    let main = repository("findings-broken-file", "[nets", "");
    let Err(RevisionError::Open(why)) = against_head(&main) else {
        panic!("the older project file is broken");
    };
    assert!(why.starts_with("revision HEAD: board.berc.toml"), "{why}");
}

/// Copies a directory with what is in it
fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copy(&from, &to);
        } else {
            std::fs::copy(from, to).unwrap();
        }
    }
}

/// The design with its linked boards, as a session shows it
fn applied(main: &Path) -> better_erc::Design {
    let project = Project::open(main).unwrap();
    let config = project.config(&better_erc::Config::default());
    let design = &project.imported.design;
    better_erc::checks::engine::applied(design, &config, None)
        .0
        .into_owned()
}

#[test]
fn linked_boards_are_compared_by_name() {
    let name = "i2c-1_pull_ups_on_linked_board";
    let root = dir("findings-linked");
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    copy(&sources.join(name), &root);
    git(&root, &["init", "--quiet"]);
    commit(&root, "first");
    let main = root.join(format!("{name}.kicad_sch"));
    let new = applied(&main);
    assert!(new.boards.len() > 1);
    let head = Revision::Git("HEAD".to_owned());
    let boards = compare_boards(&new, &main, &head).unwrap();
    assert_eq!(boards.len(), new.boards.len());
    for board in &boards {
        let BoardChange::Compared(diff) = &board.change else {
            panic!("{board:?}");
        };
        assert!(diff.nets.is_empty() && diff.parts.is_empty(), "{board:?}");
    }

    // A commit without the project file has no link
    git(
        &root,
        &["rm", "--quiet", "--cached", &format!("{name}.berc.toml")],
    );
    git(
        &root,
        &["commit", "--quiet", "-m", "without the project file"],
    );
    let boards = compare_boards(&new, &main, &head).unwrap();
    assert!(matches!(boards[0].change, BoardChange::Compared(_)));
    assert!(boards[1..].iter().all(|b| b.change == BoardChange::Added));

    // One whose project file does not read knows no link: the linked board is not new
    let file = root.join(format!("{name}.berc.toml"));
    let text = std::fs::read(&file).unwrap();
    std::fs::write(&file, "[nets").unwrap();
    commit(&root, "broken");
    std::fs::write(&file, text).unwrap();
    let boards = compare_boards(&new, &main, &head).unwrap();
    assert!(matches!(boards[0].change, BoardChange::Compared(_)));
    assert!(
        boards[1..]
            .iter()
            .all(|b| matches!(b.change, BoardChange::Failed(_)))
    );
}
