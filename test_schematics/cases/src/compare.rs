//! What the conduction graph and the checks say of a design as sorted lines, to compare two builds (TEST-8): a
//! circuit in a part file replaces a guess from pin names, and nothing that the guess found may get lost unseen.

use erc_checks::ctx::{Config, Ctx};
use erc_checks::engine::{Analysed, analyse, run_analysed};
use erc_checks::project::{OpenOptions, Project};
use erc_checks::{Report, RunOptions};
use erc_model::Imported;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::Case;

/// The lines of each design by its name
pub type Lines = BTreeMap<String, BTreeSet<String>>;

/// The edges and findings of an imported design
///
/// # Errors
/// When the run cannot start.
pub fn lines_of(
    imported: &Imported,
    opts: &RunOptions,
) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let (report, mut lines) = run_analysed(imported, opts, edges)?;
    lines.extend(findings(&report));
    Ok(lines)
}

/// The edges and findings of a test schematic
///
/// # Errors
/// When a file of the case cannot be read, or the run cannot start.
pub fn lines_of_case(case: &Case) -> Result<BTreeSet<String>, Box<dyn Error>> {
    lines_of(&case.import()?, &case.options()?)
}

/// The edges of a test schematic alone: its findings are in its `.expect.toml`
///
/// # Errors
/// When a file of the case cannot be read, or its options do not read.
pub fn edges_of_case(case: &Case) -> Result<BTreeSet<String>, Box<dyn Error>> {
    Ok(analyse(&case.import()?.design, &case.options()?, edges))
}

/// The edges and findings of a KiCad project with its project file
///
/// # Errors
/// When the project cannot be read, or the run cannot start.
pub fn lines_of_project(path: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let project = Project::open_with(path, &OpenOptions::default(), &mut |_| {})?;
    let mut config = project.config(&Config::default());
    config.read_paths(&project.dir)?;
    let opts = RunOptions {
        config,
        parts: project.parts.clone(),
        ..RunOptions::default()
    };
    lines_of(&project.imported, &opts)
}

fn edges(analysed: &Analysed) -> BTreeSet<String> {
    let system = analysed.system.iter().map(|(_, cx)| cx);
    analysed
        .boards
        .iter()
        .chain(system)
        .flat_map(edges_of)
        .collect()
}

/// The edges of the parts that a circuit could describe: passives and transistors read the same with and without one
fn edges_of(cx: &Ctx) -> Vec<String> {
    let b = cx.board();
    let is_chip = |part| {
        let class = cx.classes().get(part);
        class.is_ic() || class == erc_model::PartClass::Unknown
    };
    cx.conduction()
        .edges
        .iter()
        .filter(|e| is_chip(e.part))
        .map(|e| {
            let element = format!("{:?}", e.element);
            let element = element.split(['(', ' ']).next().unwrap_or_default();
            let mut ends = [&b.net(e.a).name, &b.net(e.b).name];
            ends.sort();
            let part = &b.part(e.part).designator;
            format!("edge {part} {} ~ {} {element}", ends[0], ends[1])
        })
        .collect()
}

fn findings(report: &Report) -> impl Iterator<Item = String> + '_ {
    let all = report.findings.iter().chain(&report.candidates);
    all.map(|f| format!("finding {}", f.fingerprint_names()))
}

/// The text of a snapshot: a line `# NAME` for each design, then its lines
pub fn write(all: &Lines) -> String {
    let mut out = String::new();
    for (name, lines) in all {
        out.push_str(&format!("# {name}\n"));
        for line in lines {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The lines of each item, worked out on up to `CARGO_BUILD_JOBS` threads, else 4; then what could not be read, and why
pub fn each<T: Sync>(
    items: &[(String, T)],
    lines: impl Fn(&T) -> Result<BTreeSet<String>, Box<dyn Error>> + Sync,
) -> (Lines, Vec<String>) {
    let threads = std::env::var("CARGO_BUILD_JOBS").ok();
    let threads = threads.and_then(|n| n.parse().ok()).unwrap_or(4).max(1);
    let out = Mutex::new((Lines::new(), Vec::new()));
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((name, item)) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let found = lines(item).map_err(|e| format!("{name}: {e}"));
                    let mut out = out.lock().expect("no thread panics with the lock");
                    match found {
                        Ok(found) => drop(out.0.insert(name.clone(), found)),
                        Err(e) => out.1.push(e),
                    }
                }
            });
        }
    });
    out.into_inner().expect("every thread has ended")
}

/// The deepest a project lies below its folder
const DEPTH_MAX: usize = 8;

/// The KiCad projects of a folder and below it, by their path in it; links are not followed
///
/// # Errors
/// A folder that cannot be read.
pub fn projects(dir: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                if depth < DEPTH_MAX && !entry.file_name().to_string_lossy().starts_with('.') {
                    walk(&path, depth + 1, out)?;
                }
            } else if path.extension().is_some_and(|e| e == "kicad_pro") {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    walk(dir, 0, &mut found)?;
    found.sort();
    let named = found.into_iter().map(|path| {
        let name = path.strip_prefix(dir).unwrap_or(&path);
        (name.display().to_string(), path)
    });
    Ok(named.collect())
}

/// Reads what [`write`] gives
pub fn read(text: &str) -> Lines {
    let mut out = Lines::new();
    let mut name = "";
    for line in text.lines() {
        match line.strip_prefix("# ") {
            Some(next) => {
                name = next;
                out.entry(name.to_owned()).or_default();
            }
            None => {
                let lines = out.entry(name.to_owned()).or_default();
                lines.insert(line.to_owned());
            }
        }
    }
    out
}

/// What changed between two builds
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    /// Design and line, in the first and not in the second
    pub lost: Vec<(String, String)>,
    /// In the second and not in the first
    pub new: Vec<(String, String)>,
}

/// The changes from `before` to `after`. A design that is only in one of them counts whole.
pub fn changes(before: &Lines, after: &Lines) -> Changes {
    let missing = |from: &Lines, to: &Lines| -> Vec<(String, String)> {
        from.iter()
            .flat_map(|(name, lines)| lines.iter().map(move |line| (name, line)))
            .filter(|(name, line)| to.get(*name).is_none_or(|l| !l.contains(*line)))
            .map(|(name, line)| (name.clone(), line.clone()))
            .collect()
    };
    Changes {
        lost: missing(before, after),
        new: missing(after, before),
    }
}

/// A lost line that is right to lose
#[derive(Clone, Debug, PartialEq)]
pub struct Reason {
    pub design: String,
    pub line: String,
    pub reason: String,
}

/// Reads the listed reasons: `DESIGN | LINE | REASON`, comments start with `#`
///
/// # Errors
/// A line without a reason.
pub fn reasons(text: &str) -> Result<Vec<Reason>, String> {
    let lines = text.lines().map(str::trim).enumerate();
    lines
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(i, line)| {
            // A net's name may hold the separator, a reason may not
            let parts = line.split_once(" | ").and_then(|(design, rest)| {
                let (line, reason) = rest.rsplit_once(" | ")?;
                Some((design, line, reason.trim()))
            });
            match parts {
                Some((design, line, reason)) if !reason.is_empty() => Ok(Reason {
                    design: design.to_owned(),
                    line: line.to_owned(),
                    reason: reason.to_owned(),
                }),
                _ => Err(format!("line {}: not DESIGN | LINE | REASON", i + 1)),
            }
        })
        .collect()
}

impl Changes {
    /// The lost lines that no reason names
    pub fn unexplained<'c>(
        &'c self,
        reasons: &'c [Reason],
    ) -> impl Iterator<Item = &'c (String, String)> {
        self.lost.iter().filter(|(design, line)| {
            !reasons
                .iter()
                .any(|r| r.design == *design && r.line == *line)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_line_needs_a_reason() {
        let before =
            read("# a\nedge U1 X ~ Y PassGate\nfinding BKF-4:part U1\n# b\nfinding I2C-1\n");
        let after =
            read("# a\nedge U1 X ~ Y PassGate\nfinding USB-7:part U1\n# b\nfinding I2C-1\n");
        assert_eq!(read(&write(&before)), before);
        let found = changes(&before, &after);
        let line = |text: &str| ("a".to_owned(), text.to_owned());
        assert_eq!(found.lost, [line("finding BKF-4:part U1")]);
        assert_eq!(found.new, [line("finding USB-7:part U1")]);
        assert_eq!(found.unexplained(&[]).count(), 1);
        let known = reasons("# why\na | finding BKF-4:part U1 | the switch blocks").unwrap();
        assert_eq!(found.unexplained(&known).count(), 0);
        assert!(reasons("a | finding BKF-4:part U1").is_err());
    }
}
