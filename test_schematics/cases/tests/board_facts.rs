//! Every test schematic with facts about its board (CFG-15): no finding goes away, and one that can mean damage keeps
//! its severity.

use erc_cases::{Case, cases, sources};
use erc_checks::project_file::ProjectFile;
use erc_checks::{Check, Damage, Finding, Report, Severity, check, registered, run_imported};
use std::collections::BTreeSet;

/// Every fact that lowers something, with a generous and with a tight supply
const FACTS: [&str; 2] = [
    "[intent]\nstage = \"study\"\nhost_board = true\npower = [\"mains\"]\nmounting = \"smd_tht_connectors\"\n",
    "[intent]\nstage = \"study\"\nhost_board = true\npower = [\"battery\"]\nleakage = \"very_low\"\nmounting = \"smd\"\n",
];

/// The schematics take minutes on one thread
const THREADS: usize = 4;

/// The checks that follow a fact, and those whose findings they take in or go into: facts change no other check
fn followers() -> Vec<String> {
    let checks = registered();
    let follows = checks.iter().filter(|c| !c.fact_rules().follows.is_empty());
    let mut ids: BTreeSet<&str> = follows.map(|c| c.meta().id).collect();
    for check in &checks {
        let meta = check.meta();
        if meta.overlaps.iter().any(|o| ids.contains(o)) {
            ids.insert(meta.id);
        }
    }
    let taken_in = |c: &&&dyn Check| ids.contains(c.meta().id);
    let taken: Vec<&str> = checks
        .iter()
        .filter(taken_in)
        .flat_map(|c| c.meta().overlaps)
        .copied()
        .collect();
    ids.extend(taken);
    ids.into_iter().map(str::to_owned).collect()
}

fn all(report: &Report) -> impl Iterator<Item = &Finding> {
    report.findings.iter().chain(&report.candidates)
}

/// What is wrong with `after`, the same design with facts
fn problems(before: &Report, after: &Report) -> Vec<String> {
    let mut out = Vec::new();
    for was in all(before) {
        let is_it = |f: &&Finding| {
            (&f.check, &f.board, &f.fingerprint) == (&was.check, &was.board, &was.fingerprint)
        };
        let what = format!("{} on {}", was.fingerprint, was.board);
        let Some(is) = all(after).find(is_it) else {
            // A tighter budget can bring the finding of another check that takes this one in
            if !all(after).any(|f| f.also.contains(&was.check)) {
                out.push(format!("{what} is gone"));
            }
            continue;
        };
        // What a finding leads to can raise it
        let own = |f: &Finding| f.own_severity.unwrap_or(f.severity);
        if own(is) <= own(was) {
            continue;
        }
        let rules = check(&was.check).expect("a check").fact_rules();
        if is.toned_down.is_none() {
            out.push(format!("{what} is lower and names no fact"));
        }
        if own(was) == Severity::Error || rules.damage == Damage::Possible {
            out.push(format!("{what} can mean damage and is lower"));
        }
    }
    out
}

/// What is wrong with the case under each set of facts, and how many findings they lower
fn check_case(case: &Case, only: &[String]) -> (Vec<String>, usize) {
    let imported = case.import().unwrap();
    let mut opts = case.options().unwrap();
    opts.only = only.to_vec();
    let before = run_imported(&imported, &opts).unwrap();
    let mut wrong = Vec::new();
    let mut toned = 0;
    for text in FACTS {
        let mut opts = opts.clone();
        let file = ProjectFile::parse("facts.berc.toml", text).unwrap();
        opts.config.overlay(&file.config);
        let after = run_imported(&imported, &opts).unwrap();
        toned += after.summary.toned_down.values().sum::<usize>();
        let found = problems(&before, &after).into_iter();
        wrong.extend(found.map(|p| format!("{}: {p}", case.name)));
    }
    (wrong, toned)
}

#[test]
fn no_fact_removes_a_finding_or_lowers_one_of_damage() {
    let cases = cases(&sources()).unwrap();
    let only = followers();
    let share = cases.len().div_ceil(THREADS);
    let work = |part: &[Case]| -> Vec<(Vec<String>, usize)> {
        part.iter().map(|c| check_case(c, &only)).collect()
    };
    let done: Vec<(Vec<String>, usize)> = std::thread::scope(|scope| {
        let work = &work;
        let start = |part| scope.spawn(move || work(part));
        let parts: Vec<_> = cases.chunks(share).map(start).collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap())
            .collect()
    });
    let wrong: Vec<&str> = done
        .iter()
        .flat_map(|(w, _)| w)
        .map(String::as_str)
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(
        done.iter().any(|(_, toned)| *toned > 0),
        "the facts lower nothing"
    );
}
