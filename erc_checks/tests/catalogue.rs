//! The catalogue sync test: every registered check matches its line in `docs/checks.md` (id, category, severity,
//! tier), has its detail page section, declares overlaps the catalogue marks with `≈`, and `list` reports every
//! other catalogue id as planned.

use erc_checks::catalogue::{Catalogue, TITLE_MAX, catalogue, detail, needs_text};
use erc_checks::{CheckState, check, list, registered};
use std::collections::BTreeSet;

#[test]
fn registered_checks_match_the_catalogue() {
    let cat = catalogue();
    let mut ids = BTreeSet::new();
    let mut wrong = Vec::new();
    for c in registered() {
        let m = c.meta();
        assert!(ids.insert(m.id), "{} registered twice", m.id);
        let Some(e) = cat.entry(m.id) else {
            wrong.push(format!("{}: not in docs/checks.md", m.id));
            continue;
        };
        if m.category != e.category {
            wrong.push(format!(
                "{}: category {} in code, {} in the catalogue",
                m.id, m.category, e.category
            ));
        }
        if m.severity != e.severity {
            wrong.push(format!(
                "{}: severity {} in code, {} in the catalogue",
                m.id, m.severity, e.severity
            ));
        }
        if m.tier != e.tier {
            wrong.push(format!(
                "{}: tier {} in code, {} in the catalogue",
                m.id,
                m.tier.name(),
                e.tier.name()
            ));
        }
        if detail(m.id).is_none() || needs_text(m.id).is_none() {
            wrong.push(format!(
                "{}: no `**Looks at.**` paragraph on docs/checks/{}/{}.md",
                m.id, e.page, e.anchor
            ));
        }
        for o in m.overlaps {
            // Two checks that supersede each other fold both findings away
            if check(o).is_some_and(|c| c.meta().overlaps.contains(&m.id)) {
                wrong.push(format!("{}: overlaps {o}, which overlaps it too", m.id));
            }
            let marked = |a: &str, b: &str| {
                cat.entry(a)
                    .is_some_and(|x| x.similar.iter().any(|s| s == b))
            };
            if !(marked(m.id, o) || marked(o, m.id)) {
                wrong.push(format!(
                    "{}: overlaps {o}, but neither catalogue line marks it with ≈",
                    m.id
                ));
            }
        }
        let mut params = BTreeSet::new();
        for p in m.params {
            if !params.insert(p.name) {
                wrong.push(format!("{}: param {} twice", m.id, p.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The checks whose title is longer than [`TITLE_MAX`], each with its length and title
fn long_titles(cat: &Catalogue) -> Vec<String> {
    cat.entries
        .iter()
        .map(|e| (e, e.title.chars().count()))
        .filter(|(_, length)| *length > TITLE_MAX)
        .map(|(e, length)| format!("{}: {length} characters: {}", e.id, e.title))
        .collect()
}

#[test]
fn titles_are_short() {
    let long = long_titles(catalogue());
    assert!(
        long.is_empty(),
        "titles over {TITLE_MAX} characters in docs/checks.md; the rest belongs on the check's page:\n{}",
        long.join("\n")
    );
}

/// The limit counts characters, not bytes, without the `≈` marks, and names the check that breaks it
#[test]
fn a_long_title_is_named() {
    let line = |number: usize, title: &str| {
        format!(
            "- <a id=\"i2c-{number}\"></a>🛑 `I2C-{number}` {title} ≈ I2C-9 · impl: easy (NET-4) · [📖](checks/i2c/i2c-{number}.md)\n"
        )
    };
    let text = line(1, &"Ω".repeat(TITLE_MAX)) + &*line(2, &"Ω".repeat(TITLE_MAX + 1));
    let long = long_titles(&Catalogue::parse(&text));
    assert_eq!(long.len(), 1, "{long:?}");
    assert!(long[0].starts_with("I2C-2: 61 characters"), "{long:?}");
}

/// The heading of a check's page is its catalogue title
#[test]
fn page_headings_are_the_titles() {
    let wrong: Vec<String> = catalogue()
        .entries
        .iter()
        .filter_map(|e| {
            let page = detail(&e.id).unwrap_or_default();
            let heading = page.lines().next().unwrap_or_default();
            let title = format!("# `{}` {}", e.id, e.title);
            (heading != title)
                .then(|| format!("{heading:?} on the page, {title:?} in the catalogue"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn list_reports_the_rest_as_planned() {
    let all = list();
    assert_eq!(all.len(), catalogue().entries.len());
    let implemented: BTreeSet<&str> = all
        .iter()
        .filter(|c| c.state == CheckState::Implemented)
        .map(|c| c.id.as_str())
        .collect();
    let registered: BTreeSet<&str> = registered().iter().map(|c| c.meta().id).collect();
    assert_eq!(implemented, registered);
    let planned = all
        .iter()
        .filter(|c| c.state == CheckState::Planned)
        .count();
    assert_eq!(planned, all.len() - registered.len());
    let i2c3 = all.iter().find(|c| c.id == "I2C-3").unwrap();
    assert_eq!(i2c3.needs, ["graph", "part classes"]);
    assert_eq!(i2c3.link, "docs/checks/i2c/i2c-3.md");
    let e = erc_checks::explain("I2C-3").unwrap();
    assert!(e.implemented && e.text.contains("**What it catches.**"));
    assert!(!erc_checks::explain("SEQ-1").unwrap().implemented);
}

/// Every index line of `docs/checks.md` parses, whatever its severity (an info line too)
#[test]
fn every_index_line_parses() {
    let text = include_str!("../../docs/checks.md");
    let lines = text.lines().filter(|l| l.starts_with("- <a id=\"")).count();
    assert_eq!(catalogue().entries.len(), lines);
    let info = catalogue()
        .entry("DRAW-12")
        .expect("DRAW-12 is an info line");
    assert_eq!(info.severity, erc_checks::Severity::Info);
}
