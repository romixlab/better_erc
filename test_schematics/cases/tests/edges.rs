//! No edge of the conduction graph gets lost unseen (TEST-8). `edges/known.txt` has the edges of the chips on every test
//! schematic. An edge that is there and not found any more fails the test, unless `edges/lost.txt` lists it with a
//! reason; so does a new one that is not there, since nothing would guard it. `BLESS=1` writes the new ones in, and
//! takes out only what has a reason. The findings of the test schematics are guarded by `schematics.rs`.
//!
//! `BERC_HW_BEFORE` names a file that `compare_builds dump DIR` wrote with an earlier build, for the KiCad projects
//! below `BERC_HW_DIR` or `~/git/hw`: their edges and findings are compared too, with the reasons in the file
//! `BERC_HW_LOST` names. Neither file belongs in this repository.

use erc_cases::compare::{
    Changes, Lines, Reason, changes, each, edges_of_case, lines_of_project, projects, read,
    reasons, write,
};
use erc_cases::{cases, sources};
use std::path::{Path, PathBuf};

fn edges_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("edges")
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn listed(lines: &[(String, String)]) -> String {
    let lines: Vec<String> = lines.iter().map(|(d, l)| format!("  {d} | {l}")).collect();
    lines.join("\n")
}

fn assert_none_lost(found: &Changes, known: &[Reason]) {
    let lost: Vec<_> = found.unexplained(known).cloned().collect();
    assert!(lost.is_empty(), "lost without a reason:\n{}", listed(&lost));
}

#[test]
fn no_edge_of_a_test_schematic_is_lost() {
    let file = edges_dir().join("known.txt");
    let known = reasons(&text(&edges_dir().join("lost.txt"))).unwrap();
    let all: Vec<_> = cases(&sources())
        .unwrap()
        .into_iter()
        .map(|c| (c.name.clone(), c))
        .collect();
    let (mut now, failed) = each(&all, edges_of_case);
    assert!(failed.is_empty(), "{failed:#?}");
    now.retain(|_, lines| !lines.is_empty());
    let found = changes(&read(&text(&file)), &now);
    assert_none_lost(&found, &known);
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&file, write(&now)).unwrap();
        return;
    }
    assert!(
        found.new.is_empty(),
        "not in edges/known.txt, which BLESS=1 adds them to:\n{}",
        listed(&found.new)
    );
}

#[test]
fn nothing_of_the_private_boards_is_lost() {
    let Some(before) = std::env::var_os("BERC_HW_BEFORE").map(PathBuf::from) else {
        eprintln!("skipped: BERC_HW_BEFORE names no earlier dump: private boards not compared");
        return;
    };
    let home = || std::env::var_os("HOME").map(|h| Path::new(&h).join("git/hw"));
    let dir = std::env::var_os("BERC_HW_DIR")
        .map(PathBuf::from)
        .or_else(home);
    let Some(dir) = dir.filter(|d| d.is_dir()) else {
        eprintln!("skipped: no hw checkout (~/git/hw or BERC_HW_DIR): private boards not compared");
        return;
    };
    let known = std::env::var_os("BERC_HW_LOST").map(|p| text(Path::new(&p)));
    let known = reasons(&known.unwrap_or_default()).unwrap();
    let before: Lines = read(&text(&before));
    let mut all = projects(&dir).unwrap();
    // A project that came later has nothing to lose
    all.retain(|(name, _)| before.contains_key(name));
    let (now, failed) = each(&all, |path| lines_of_project(path));
    assert!(failed.is_empty(), "{failed:#?}");
    assert_none_lost(&changes(&before, &now), &known);
}
