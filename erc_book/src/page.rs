//! One check's page: its catalogue line and explanation, its data needs and settings, and the test schematics it
//! fires on with what better_erc reports there.

use erc_checks::catalogue::{Entry, detail, needs_text};
use erc_checks::meta::{COLOUR, PATHS, Param, TEXT};
use erc_checks::{Finding, meta};
use std::fmt::Write;

/// A test schematic the check fires on: its name and the findings of this check there
pub struct Shown<'a> {
    pub case: &'a str,
    /// Whether the schematic is named for this check (`i2c-7_segments` for `I2C-7`); the others are only listed
    pub own: bool,
    /// Whether the picture exists in `docs/assets/schematics`
    pub picture: bool,
    pub findings: Vec<&'a Finding>,
}

/// The page's Markdown
pub fn render(entry: &Entry, shown: &[Shown]) -> String {
    let id = entry.id.as_str();
    let mut out = format!("# `{id}` {}\n\n", entry.title);
    facts(&mut out, entry);
    if let Some(body) = detail(id).map(|d| explanation(d, &entry.page)) {
        out.push_str(&body);
        out.push_str("\n\n");
    }
    if let Some(check) = meta::check(id) {
        settings(&mut out, id, check.meta().params);
    }
    schematics(&mut out, id, shown);
    out
}

/// The table under the title: severity, status, what the check needs, what it folds in
fn facts(out: &mut String, entry: &Entry) {
    let check = meta::check(&entry.id);
    let status = if check.is_some() {
        "runs in better_erc"
    } else {
        "planned"
    };
    out.push_str("| | |\n|---|---|\n");
    writeln!(out, "| Severity | {} |", entry.severity.name()).unwrap();
    writeln!(out, "| Status | {status} |").unwrap();
    if let Some(needs) = needs_text(&entry.id) {
        writeln!(out, "| Looks at | {needs} |").unwrap();
    }
    if let Some(c) = check {
        let m = c.meta();
        let needs: Vec<String> = m.needs.iter().map(|n| n.name()).collect();
        writeln!(out, "| Data it needs | {} |", needs.join(", ")).unwrap();
        if !m.overlaps.is_empty() {
            let folds: Vec<String> = m.overlaps.iter().map(|o| format!("`{o}`")).collect();
            writeln!(out, "| Folds in | {} |", folds.join(", ")).unwrap();
        }
    }
    let depends = if entry.depends.is_empty() {
        String::new()
    } else {
        format!(", depends on {}", entry.depends)
    };
    writeln!(out, "| Implementation | {}{depends} |\n", entry.tier.name()).unwrap();
}

/// The detail page's section without its heading, its severity line and its `Impl.` line (the table above holds
/// them), with links made relative to `checks/<category>/` instead of `checks/`
fn explanation(section: &str, category_page: &str) -> String {
    let body: Vec<&str> = section
        .lines()
        .skip(1)
        .filter(|l| !l.contains(" · needs: ") && !l.starts_with("**Impl.**"))
        .collect();
    relink(body.join("\n").trim(), category_page)
}

/// `](../x)` and `](x.md)` one directory deeper, `](#a)` to the category page's anchor
fn relink(text: &str, category_page: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("](") {
        out.push_str(&rest[..i + 2]);
        rest = &rest[i + 2..];
        if rest.starts_with('#') {
            write!(out, "../{category_page}.md").unwrap();
        } else if !rest.starts_with("http://") && !rest.starts_with("https://") {
            out.push_str("../");
        }
    }
    out.push_str(rest);
    out
}

/// The check's thresholds, as `--set` and the project file name them
fn settings(out: &mut String, id: &str, params: &[Param]) {
    if params.is_empty() {
        return;
    }
    out.push_str("## Settings\n\n");
    writeln!(
        out,
        "Set them in the project file under `[checks.\"{id}\"]`, or for one run with `--set {id}.NAME=VALUE`."
    )
    .unwrap();
    if params.iter().any(|p| p.name.starts_with("drawing.")) {
        out.push_str(
            "A name that starts with `drawing.` is shared by several checks and is set under that name alone.\n",
        );
    }
    out.push('\n');
    out.push_str("| Setting | Default | Meaning |\n|---|---|---|\n");
    for p in params {
        let name = if p.name.starts_with("drawing.") {
            p.name.to_owned()
        } else {
            format!("{id}.{}", p.name)
        };
        writeln!(out, "| `{name}` | {} | {} |", default(p), p.doc).unwrap();
    }
    out.push('\n');
}

/// A setting's default as a reader writes it
fn default(p: &Param) -> String {
    if !p.choices.is_empty() {
        // A word setting holds the index of its word
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a word setting's default is a small whole index"
        )]
        let i = p.default as usize;
        return p
            .choices
            .get(i)
            .map_or_else(|| p.default.to_string(), |w| format!("`{w}`"));
    }
    match p.unit {
        PATHS | TEXT | COLOUR => "unset".to_owned(),
        "" => p.default.to_string(),
        unit => format!("{} {unit}", p.default),
    }
}

/// Each test schematic named for the check with its picture and the findings as `berc check` prints them, then
/// the names of the others it fires on
fn schematics(out: &mut String, id: &str, shown: &[Shown]) {
    let (own, others): (Vec<&Shown>, Vec<&Shown>) = shown.iter().partition(|s| s.own);
    if !own.is_empty() {
        out.push_str("## Test schematics\n\n");
        writeln!(
            out,
            "Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only {id}` reports on it.\n"
        )
        .unwrap();
    }
    for s in own {
        writeln!(out, "### `{}`\n", s.case).unwrap();
        if s.picture {
            writeln!(
                out,
                "<div class=\"berc-sheet\" markdown>\n![The test schematic {}](../../assets/schematics/{}.svg)\n</div>\n",
                s.case, s.case
            )
            .unwrap();
        }
        out.push_str("```text\n");
        for f in &s.findings {
            out.push_str(&f.to_text());
        }
        out.push_str("```\n\n");
    }
    if !others.is_empty() {
        let names: Vec<String> = others.iter().map(|s| format!("`{}`", s.case)).collect();
        writeln!(
            out,
            "{id} also fires on the test schematics of other checks: {}.\n",
            names.join(", ")
        )
        .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relinks_one_directory_deeper() {
        assert_eq!(
            relink(
                "see [a](../checks.md#i2c-1), [b](usb.md#usb-1), [c](#i2c-8), [d](https://x.org)",
                "i2c"
            ),
            "see [a](../../checks.md#i2c-1), [b](../usb.md#usb-1), [c](../i2c.md#i2c-8), [d](https://x.org)"
        );
    }
}
