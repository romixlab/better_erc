//! Compares the edges and findings of two builds (TEST-8).
//!
//! `compare_builds dump cases` prints those of the test schematics, `compare_builds dump DIR` those of every KiCad
//! project below a folder. `compare_builds changes BEFORE AFTER [REASONS]` prints what changed and fails when a line
//! is lost that no reason names.

use erc_cases::compare::{
    changes, each, lines_of_case, lines_of_project, projects, read, reasons, write,
};
use erc_cases::{cases, sources};
use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["dump", "cases"] => dump_cases(),
        ["dump", dir] => dump_projects(Path::new(dir)),
        ["changes", before, after] => compare(before, after, None),
        ["changes", before, after, known] => compare(before, after, Some(known)),
        _ => Err("usage: compare_builds dump cases|DIR, or changes BEFORE AFTER [REASONS]".into()),
    };
    match done {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

/// Prints the lines of each item; what does not read is told and has none
fn dump<T: Sync>(
    items: &[(String, T)],
    lines: impl Fn(&T) -> Result<BTreeSet<String>, Box<dyn Error>> + Sync,
) {
    let (found, failed) = each(items, lines);
    for e in failed {
        eprintln!("not compared: {e}");
    }
    print!("{}", write(&found));
}

fn dump_cases() -> Result<ExitCode, Box<dyn Error>> {
    let cases = cases(&sources())?.into_iter().map(|c| (c.name.clone(), c));
    dump(&cases.collect::<Vec<_>>(), lines_of_case);
    Ok(ExitCode::SUCCESS)
}

fn dump_projects(dir: &Path) -> Result<ExitCode, Box<dyn Error>> {
    dump(&projects(dir)?, |path| lines_of_project(path));
    Ok(ExitCode::SUCCESS)
}

fn compare(before: &str, after: &str, known: Option<&str>) -> Result<ExitCode, Box<dyn Error>> {
    let text = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    let known = known.map(text).transpose()?.unwrap_or_default();
    let known = reasons(&known)?;
    let found = changes(&read(&text(before)?), &read(&text(after)?));
    for (design, line) in &found.new {
        println!("new   {design} | {line}");
    }
    for (design, line) in &found.lost {
        let reason = known
            .iter()
            .find(|r| r.design == *design && r.line == *line);
        match reason {
            Some(r) => println!("known {design} | {line} | {}", r.reason),
            None => println!("LOST  {design} | {line}"),
        }
    }
    let lost = found.unexplained(&known).count();
    println!(
        "{} new, {} lost, {lost} of them without a reason",
        found.new.len(),
        found.lost.len()
    );
    Ok(if lost == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
