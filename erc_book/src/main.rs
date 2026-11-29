//! Writes the book's check pages, `docs/checks/<category>/<id>.md`, with the test schematics' pictures cropped into
//! `docs/assets/schematics`, and the checks' part of the nav in `zensical.toml`. Every test schematic is run once
//! through the checks, as the spec test runs it, so each page shows what better_erc reports today.
//!
//! Usage: `erc_book DOCS [--only ID,ID...]`; without `--only`, every check with a test schematic it fires on.

mod crop;
mod page;

use erc_cases::{Case, cases, sources};
use erc_checks::catalogue::catalogue;
use erc_checks::{Finding, Report};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The lines of `zensical.toml` between which the checks' nav is written
const NAV_START: &str = "    # berc:checks-nav";
const NAV_END: &str = "    # berc:checks-nav-end";

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: erc_book DOCS [--only ID,ID...]";
    let docs = PathBuf::from(args.next().ok_or(usage)?);
    let only: Option<BTreeSet<String>> = match (args.next().as_deref(), args.next()) {
        (None, _) => None,
        (Some("--only"), Some(ids)) => Some(ids.split(',').map(str::to_owned).collect()),
        _ => return Err(usage.to_owned()),
    };
    let runs = run_cases()?;
    let ids = page_ids(&runs, only.as_ref())?;
    let pictures = docs.join("assets/schematics");
    clear_generated(&docs.join("checks"))?;
    if pictures.exists() {
        std::fs::remove_dir_all(&pictures).map_err(|e| format!("{}: {e}", pictures.display()))?;
    }
    std::fs::create_dir_all(&pictures).map_err(|e| format!("{}: {e}", pictures.display()))?;
    for id in &ids {
        write_page(&docs, &pictures, id, &runs)?;
    }
    let config = docs
        .parent()
        .unwrap_or(Path::new("."))
        .join("zensical.toml");
    write_nav(&config, &ids)?;
    println!(
        "{} check pages in {}",
        ids.len(),
        docs.join("checks").display()
    );
    Ok(())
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

/// Removes the category directories under `docs/checks`: everything in them is generated
fn clear_generated(checks: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(checks).map_err(|e| format!("{}: {e}", checks.display()))?;
    for e in entries.filter_map(Result::ok) {
        if e.path().is_dir() {
            std::fs::remove_dir_all(e.path())
                .map_err(|err| format!("{}: {err}", e.path().display()))?;
        }
    }
    Ok(())
}

/// One check's page and the pictures of the test schematics named for it; DRAW findings count on the `draw-*`
/// schematics only, as in the spec test.
fn write_page(
    docs: &Path,
    pictures: &Path,
    id: &str,
    runs: &[(Case, Report)],
) -> Result<(), String> {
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
            picture: own && copy_picture(pictures, &case.name)?,
            findings: hits,
        });
    }
    let dir = docs.join("checks").join(&entry.page);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{}.md", id.to_lowercase()));
    std::fs::write(&path, page::render(entry, &shown))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The schematic's picture from `test_schematics/generated_pictures`, cropped; `false` when `just netlists` has
/// not drawn it yet
fn copy_picture(pictures: &Path, case: &str) -> Result<bool, String> {
    let from = sources().join(format!("../generated_pictures/{case}.svg"));
    let Ok(svg) = std::fs::read_to_string(&from) else {
        return Ok(false);
    };
    let to = pictures.join(format!("{case}.svg"));
    std::fs::write(&to, crop::crop(&svg)).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(true)
}

/// The checks' nav between the markers of `zensical.toml`: the catalogue, then each category's page with the
/// pages of its checks under it
fn write_nav(config: &Path, ids: &[String]) -> Result<(), String> {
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
    let out = format!("{}{nav}{}", &text[..start], &text[end..]);
    std::fs::write(config, out).map_err(|e| format!("{}: {e}", config.display()))
}
