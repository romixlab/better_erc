//! Compares the edges and findings of two builds (TEST-8).
//!
//! `compare_builds dump cases` prints those of the test schematics, `compare_builds dump DIR` those of every KiCad
//! project below a folder. `compare_builds changes BEFORE AFTER [REASONS]` prints what changed and fails when a line
//! is lost that no reason names.

use erc_cases::compare::{Lines, changes, lines_of_case, lines_of_project, read, reasons, write};
use erc_cases::{cases, sources};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;

/// The deepest a project lies below the folder
const DEPTH_MAX: usize = 8;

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

/// The lines of each item, worked out on a few threads; what does not read is told and has none
fn all<T: Sync>(
    items: &[(String, T)],
    lines: impl Fn(&T) -> Result<std::collections::BTreeSet<String>, Box<dyn Error>> + Sync,
) -> Lines {
    let threads = std::env::var("CARGO_BUILD_JOBS").ok();
    let threads = threads.and_then(|n| n.parse().ok()).unwrap_or(4).max(1);
    let out = Mutex::new(Lines::new());
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((name, item)) =
                    items.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    match lines(item) {
                        Ok(found) => {
                            let mut out = out.lock().expect("no thread panics with the lock");
                            out.insert(name.clone(), found);
                        }
                        Err(e) => eprintln!("{name}: not compared: {e}"),
                    }
                }
            });
        }
    });
    out.into_inner().expect("every thread has ended")
}

fn dump_cases() -> Result<ExitCode, Box<dyn Error>> {
    let cases = cases(&sources())?.into_iter().map(|c| (c.name.clone(), c));
    let cases: Vec<_> = cases.collect();
    print!("{}", write(&all(&cases, lines_of_case)));
    Ok(ExitCode::SUCCESS)
}

fn dump_projects(dir: &Path) -> Result<ExitCode, Box<dyn Error>> {
    let mut found = Vec::new();
    projects(dir, 0, &mut found)?;
    found.sort();
    let named = found.into_iter().map(|path| {
        let name = path.strip_prefix(dir).unwrap_or(&path);
        (name.display().to_string(), path)
    });
    let named: Vec<(String, PathBuf)> = named.collect();
    print!("{}", write(&all(&named, |path| lines_of_project(path))));
    Ok(ExitCode::SUCCESS)
}

/// The KiCad projects of a folder and below it; links are not followed
fn projects(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if depth < DEPTH_MAX && !entry.file_name().to_string_lossy().starts_with('.') {
                projects(&path, depth + 1, out)?;
            }
        } else if path.extension().is_some_and(|e| e == "kicad_pro") {
            out.push(path);
        }
    }
    Ok(())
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
