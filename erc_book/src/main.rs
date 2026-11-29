//! Writes the book's check pages, `docs/checks/<category>/<id>.md`, and the checks' part of the nav in
//! `zensical.toml`. The pictures of the test schematics in `docs/assets/schematics` come from `just netlists`.
//! Every test schematic is run once through the checks, as the spec test runs it, so each page shows what
//! better_erc reports today.
//!
//! Usage: `erc_book DOCS [--only ID,ID...] [--check]`; without `--only`, every check with a test schematic it
//! fires on. `--check` writes nothing and fails when a written file would change.

mod page;

use erc_cases::{Case, cases, sources};
use erc_checks::catalogue::catalogue;
use erc_checks::{Finding, Report};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The lines of `zensical.toml` between which the checks' nav is written
const NAV_START: &str = "    # berc:checks-nav";
const NAV_END: &str = "    # berc:checks-nav-end";

const USAGE: &str = "usage: erc_book DOCS [--only ID,ID...] [--check]";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erc_book: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut docs = None;
    let mut only: Option<BTreeSet<String>> = None;
    let mut check = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--check" => check = true,
            "--only" => {
                let ids = args.next().ok_or(USAGE)?;
                only = Some(ids.split(',').map(str::to_owned).collect());
            }
            _ if docs.is_none() && !a.starts_with('-') => docs = Some(PathBuf::from(a)),
            _ => return Err(USAGE.to_owned()),
        }
    }
    let docs = docs.ok_or(USAGE)?;
    let runs = run_cases()?;
    let ids = page_ids(&runs, only.as_ref())?;
    let pictures = docs.join("assets/schematics");
    let mut files = BTreeMap::new();
    for id in &ids {
        let (path, text) = page(&docs, &pictures, id, &runs)?;
        files.insert(path, text);
    }
    let config = docs
        .parent()
        .unwrap_or(Path::new("."))
        .join("zensical.toml");
    files.insert(config.clone(), nav(&config, &ids)?);
    let generated = generated_dirs(&docs.join("checks"))?;
    if check {
        let stale = stale(&files, &generated);
        if !stale.is_empty() {
            return Err(format!(
                "the book's check pages are stale, `just book` writes them again:\n  {}",
                stale.join("\n  ")
            ));
        }
        println!("{} check pages are current", ids.len());
        return Ok(());
    }
    for dir in &generated {
        std::fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    for (path, text) in &files {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!(
        "{} check pages in {}",
        ids.len(),
        docs.join("checks").display()
    );
    Ok(())
}

/// The category directories under `docs/checks`: everything in them is generated
fn generated_dirs(checks: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(checks).map_err(|e| format!("{}: {e}", checks.display()))?;
    Ok(entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect())
}

/// The files that differ from what would be written, and the files in generated directories that would go
fn stale(files: &BTreeMap<PathBuf, String>, generated: &[PathBuf]) -> Vec<String> {
    let mut out: Vec<String> = files
        .iter()
        .filter(|(p, text)| std::fs::read_to_string(p).ok().as_ref() != Some(*text))
        .map(|(p, _)| p.display().to_string())
        .collect();
    for dir in generated {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for e in entries.filter_map(Result::ok) {
            if !files.contains_key(&e.path()) {
                out.push(format!("{} (would be removed)", e.path().display()));
            }
        }
    }
    out
}

/// Every test schematic with what all checks find on it
fn run_cases() -> Result<Vec<(Case, Report)>, String> {
    let all = cases(&sources()).map_err(|e| e.to_string())?;
    all.into_iter()
        .map(|c| {
            let report = c.run().map_err(|e| format!("{}: {e}", c.name))?;
            Ok((c, report))
        })
        .collect()
}

/// The checks that get a page, in catalogue order: those asked for, else every check some test schematic shows
/// firing
fn page_ids(
    runs: &[(Case, Report)],
    only: Option<&BTreeSet<String>>,
) -> Result<Vec<String>, String> {
    let cat = catalogue();
    if let Some(unknown) = only
        .into_iter()
        .flatten()
        .find(|id| cat.entry(id).is_none())
    {
        return Err(format!("{unknown}: no such check in the catalogue"));
    }
    let fired: BTreeSet<&str> = runs
        .iter()
        .flat_map(|(_, r)| findings(r))
        .map(|f| f.check.as_str())
        .collect();
    Ok(cat
        .entries
        .iter()
        .map(|e| e.id.clone())
        .filter(|id| only.map_or(fired.contains(id.as_str()), |o| o.contains(id)))
        .collect())
}

fn findings(report: &Report) -> impl Iterator<Item = &Finding> {
    report.findings.iter().chain(&report.candidates)
}

/// One check's page, its path and text; DRAW findings count on the `draw-*` schematics only, as in the spec test.
fn page(
    docs: &Path,
    pictures: &Path,
    id: &str,
    runs: &[(Case, Report)],
) -> Result<(PathBuf, String), String> {
    let entry = catalogue()
        .entry(id)
        .ok_or_else(|| format!("{id}: no such check in the catalogue"))?;
    let mut shown: Vec<page::Shown> = Vec::new();
    for (case, report) in runs {
        if id.starts_with("DRAW-") && !case.name.starts_with("draw-") {
            continue;
        }
        let hits: Vec<&Finding> = findings(report).filter(|f| f.check == id).collect();
        if hits.is_empty() {
            continue;
        }
        let own = case.id() == id;
        shown.push(page::Shown {
            case: &case.name,
            own,
            picture: own && pictures.join(format!("{}.svg", case.name)).is_file(),
            findings: hits,
        });
    }
    let path = docs
        .join("checks")
        .join(&entry.page)
        .join(format!("{}.md", id.to_lowercase()));
    Ok((path, page::render(entry, &shown)))
}

/// `zensical.toml` with the checks' nav between its markers: the catalogue, then each category's page with the
/// pages of its checks under it
fn nav(config: &Path, ids: &[String]) -> Result<String, String> {
    let text = std::fs::read_to_string(config).map_err(|e| format!("{}: {e}", config.display()))?;
    let (Some(start), Some(end)) = (text.find(NAV_START), text.find(NAV_END)) else {
        return Err(format!(
            "{}: no `{NAV_START}` and `{NAV_END}` lines",
            config.display()
        ));
    };
    let cat = catalogue();
    let mut nav = format!(
        "{NAV_START} (written by `just book`, do not edit by hand)\n    {{ \"Checks\" = [\n        {{ \"Catalogue\" = \"checks.md\" }},\n"
    );
    for c in &cat.categories {
        let page = c.id.to_lowercase();
        let pages: Vec<&String> = ids
            .iter()
            .filter(|id| id.split('-').next() == Some(c.id.as_str()))
            .collect();
        if pages.is_empty() {
            writeln!(nav, "        {{ \"{}\" = \"checks/{page}.md\" }},", c.title).unwrap();
            continue;
        }
        writeln!(
            nav,
            "        {{ \"{}\" = [\n            \"checks/{page}.md\",",
            c.title
        )
        .unwrap();
        for id in pages {
            let title = cat.entry(id).map_or("", |e| e.title.as_str());
            writeln!(
                nav,
                "            {{ {:?} = \"checks/{page}/{}.md\" }},",
                format!("{id} {title}"),
                id.to_lowercase()
            )
            .unwrap();
        }
        nav.push_str("        ] },\n");
    }
    nav.push_str("    ] },\n");
    Ok(format!("{}{nav}{}", &text[..start], &text[end..]))
}
