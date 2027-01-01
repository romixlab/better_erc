//! The atlas: every check of the catalogue with its severity and status, and the words of its page in the book, cut to
//! what its fixed panel holds.

use crate::demo::Demo;
use crate::{Error, VERSION, read};
use erc_checks::catalogue::{Catalogue, Entry};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

/// The most characters of each text in the panel. The panel has room for them at every width, so a text is cut here
/// and never there.
const WHAT_MAX: usize = 190;
const FINDING_MAX: usize = 210;
const FIX_MAX: usize = 130;

/// How far a check is, as `docs/checks.md` marks it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Planned,
    InProgress,
    Done,
}

/// A check in the atlas
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plate {
    pub entry: Entry,
    pub status: Status,
    /// What it catches
    pub what: String,
    /// A finding of its test schematic as the book shows it, and the fix
    pub finding: Option<(String, String)>,
    /// How to fix it, from the page, where no finding says it
    pub fix: String,
}

/// The atlas and its counts
#[derive(Clone, Debug, Default)]
pub struct Atlas {
    pub catalogue: Catalogue,
    pub plates: Vec<Plate>,
}

impl Atlas {
    /// Reads the catalogue of the book in `docs`. `hints` picks a finding for a check: the first one that has the text.
    ///
    /// # Errors
    /// A page is missing, a check has no status, or no finding has its hint.
    pub fn read(docs: &Path, hints: &BTreeMap<String, String>) -> Result<Atlas, Error> {
        let text = read(&docs.join("checks.md"))?;
        let catalogue = Catalogue::parse(&text);
        let mut plates = Vec::new();
        for entry in &catalogue.entries {
            let wrong = |why: &str| Error::demo(&entry.id, why);
            let status = status(&text, entry).ok_or_else(|| wrong("no status in checks.md"))?;
            let page = docs
                .join("checks")
                .join(&entry.page)
                .join(format!("{}.md", entry.anchor));
            let page = read(&page)?;
            let hint = hints.get(&entry.id);
            let finding = finding(&page, &entry.id, hint.map_or("", String::as_str));
            if hint.is_some() && finding.is_none() {
                return Err(wrong("no finding on its page has the text of its hint"));
            }
            plates.push(Plate {
                entry: entry.clone(),
                status,
                what: cut(&paragraph(&page, "What it catches"), WHAT_MAX),
                finding: finding.map(|(f, fix)| (cut(&f, FINDING_MAX), cut(&fix, FIX_MAX))),
                fix: cut(&paragraph(&page, "Fix"), FIX_MAX),
            });
        }
        if let Some(id) = hints.keys().find(|id| catalogue.entry(id).is_none()) {
            return Err(Error::demo(id, "a hint for a check that is not there"));
        }
        Ok(Atlas { catalogue, plates })
    }

    /// How many checks have this status
    pub fn count(&self, status: Status) -> usize {
        self.plates.iter().filter(|p| p.status == status).count()
    }

    /// The script `catalogue.js`: the categories, and each check as a list
    /// `[id, severity, status, title, what it catches, finding, fix, demo]`
    pub fn script(&self, demos: &[&Demo]) -> String {
        let cats: Vec<_> = self
            .catalogue
            .categories
            .iter()
            .map(|c| json!([c.id, c.title]))
            .collect();
        let checks: Vec<_> = self
            .plates
            .iter()
            .map(|p| {
                let id = &p.entry.id;
                let (finding, fix) = p.finding.clone().unwrap_or_default();
                let fix = if fix.is_empty() { p.fix.clone() } else { fix };
                let demo = demos.iter().find(|d| d.checks.contains(id));
                json!([
                    id,
                    p.entry.severity.name(),
                    p.status as u8,
                    p.entry.title,
                    p.what,
                    finding,
                    fix,
                    demo.map(|d| d.address()).unwrap_or_default()
                ])
            })
            .collect();
        let data = json!({"cats": cats, "checks": checks});
        format!(
            "/* Written by erc_site from docs/checks of better_erc {VERSION} */\nwindow.CATALOGUE={data};\n"
        )
    }
}

fn status(catalogue: &str, entry: &Entry) -> Option<Status> {
    let anchor = format!("<a id=\"{}\" class=\"berc-", entry.anchor);
    let line = catalogue.lines().find(|l| l.contains(&anchor))?;
    let class = line.split_once(&anchor)?.1;
    Some(match class.split('"').next()? {
        "done" => Status::Done,
        "in-progress" => Status::InProgress,
        "planned" => Status::Planned,
        _ => return None,
    })
}

/// The text of the paragraph that starts with `**NAME.**`, without its Markdown
fn paragraph(page: &str, name: &str) -> String {
    let start = format!("**{name}.** ");
    page.lines()
        .find_map(|l| l.strip_prefix(&start))
        .map(erc_checks::catalogue::plain)
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default()
}

/// A finding in the blocks that `berc check` printed on the page: its message and its fix
fn finding(page: &str, id: &str, hint: &str) -> Option<(String, String)> {
    let mut found: Option<String> = None;
    for line in page.lines() {
        let text = line.trim_start();
        if let Some(message) = &found
            && let Some(fix) = text.strip_prefix("fix: ")
        {
            return Some((message.clone(), fix.to_owned()));
        }
        let mut words = text.splitn(3, char::is_whitespace);
        let head = (words.next(), words.next(), words.next());
        if let (Some("error" | "warning" | "suggestion" | "info"), Some(_), Some(_)) = head
            && let Some((_, rest)) = text.split_once(&format!("{id} #"))
        {
            if found.is_some() {
                // The one before has no fix
                return found.map(|m| (m, String::new()));
            }
            let message = rest.split_once(' ').map_or("", |(_, m)| m.trim());
            if message.contains(hint) {
                found = Some(message.to_owned());
            }
        }
    }
    found.map(|m| (m, String::new()))
}

/// At most `max` characters of a text, cut after a sentence or a part of one where there is one
pub fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let end = text
        .char_indices()
        .nth(max - 2)
        .map_or(text.len(), |(i, _)| i);
    let head = &text[..end];
    let at = |marks: &[&str]| marks.iter().filter_map(|m| head.rfind(m)).max();
    if let Some(i) = at(&[". "]).filter(|i| *i > max / 3) {
        return head[..=i].to_owned();
    }
    let i = at(&["; ", ": ", ", ", " ("])
        .filter(|i| *i > max / 2)
        .or_else(|| head.rfind(' '))
        .unwrap_or(end);
    format!("{} …", head[..i].trim_end_matches([',', ';', ':', ' ']))
}

#[cfg(test)]
mod tests {
    use super::{cut, finding};

    #[test]
    fn a_long_text_ends_at_a_sentence_or_says_that_it_goes_on() {
        assert_eq!(cut("short", 20), "short");
        assert_eq!(cut("One sentence. And a second one", 20), "One sentence.");
        assert_eq!(
            cut("no end, just more and more words", 20),
            "no end, just more …"
        );
        assert!(cut(&"ß".repeat(50), 20).chars().count() <= 20);
    }

    #[test]
    fn the_finding_with_the_hint_and_its_own_fix() {
        let page = "  error      I2C-1 #ab1     first\n      fix: one\n  error      I2C-1 #ab2     second R2\n      fix: two\n";
        let found = |hint| finding(page, "I2C-1", hint);
        assert_eq!(found(""), Some(("first".into(), "one".into())));
        assert_eq!(found("R2"), Some(("second R2".into(), "two".into())));
        assert_eq!(found("R3"), None);
    }
}
