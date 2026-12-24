//! The agent skills in `.agents/skills`: each `SKILL.md` and reference is a few hand-written sentences around blocks
//! that come from the code and the book. A block starts with `<!-- berc:from KIND ARGUMENTS -->` and ends with
//! `<!-- berc:from-end -->`:
//!
//! | Kind | What it writes |
//! |---|---|
//! | `command check` | a berc command from its definition: usage, options, exit codes, examples |
//! | `section waivers.md#waive-a-finding` | a section of the book |
//! | `page ci.md` | a whole page of the book, without its title |
//! | `needs` | the data a check can lack and how to provide it |
//! | `checks DRAW WIRE` | the checks of these categories that berc runs, with their titles |
//! | `settings drawing.` | the shared settings under this prefix, with their defaults |
//! | `guidance` | how an agent is to take the findings, as `berc check` says it |
//! | `recipes` | the recipes of the justfile |
//! | `features RPT-6 RPT-9` | what these features do |
//!
//! A line `<!-- berc:covers TOOL-4 TOOL-5 -->` names features that the skill explains without a list of them.
//!
//! Links lead to the published book, as a skill is read far from this repository. Every berc command and every finished
//! feature of [`AREAS`] must be in some skill, or be left out here with a reason.

use crate::page::default;
use erc_checks::ctx::shared_prefix;
use erc_checks::meta::{Need, Param, registered};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

const BLOCK: &str = "<!-- berc:from ";
const BLOCK_END: &str = "<!-- berc:from-end -->";
const BOOK: &str = "https://berc.vhrd.tech/";
const REPOSITORY: &str = "https://github.com/romixlab/better_erc/blob/main/";

/// The areas of `features/` whose finished features an agent can use through berc
const AREAS: &[&str] = &["CFG", "IMP", "RPT", "TOOL"];

/// Commands no skill covers, with the reason
const COMMANDS_LEFT_OUT: &[(&str, &str)] =
    &[("usage", "a record for the person, of no use to a design")];

/// Finished features no skill covers, with the reason
const FEATURES_LEFT_OUT: &[(&str, &str)] = &[
    ("CFG-12", "how berc and the app write the project file"),
    ("IMP-2", "how the tests make netlists"),
    ("IMP-6", "how values are read, behind every check"),
    ("IMP-7", "opens designs in the app"),
    ("IMP-15", "for programs that use the library"),
    ("IMP-17", "behind footprint review"),
    ("IMP-18", "behind footprint review"),
    ("IMP-20", "behind `berc fp model`"),
    ("IMP-21", "behind `berc fp model`"),
    ("RPT-26", "behind the PAS and RATE checks"),
    ("TOOL-21", "for programs that use the library"),
];

/// Where the blocks come from
struct Skills<'a> {
    root: &'a Path,
    docs: &'a Path,
    features: BTreeMap<String, Feature>,
    command: clap::Command,
    commands_used: BTreeSet<String>,
    features_used: BTreeSet<String>,
}

struct Feature {
    done: bool,
    title: String,
    summary: String,
}

/// Every file of the skills with its blocks filled
pub fn files(
    root: &Path,
    docs: &Path,
    features: &[String],
) -> Result<BTreeMap<PathBuf, String>, String> {
    let mut command = berc::cli::command();
    command.build();
    let mut skills = Skills {
        root,
        docs,
        features: features.iter().filter_map(|t| feature(t)).collect(),
        command,
        commands_used: BTreeSet::new(),
        features_used: BTreeSet::new(),
    };
    let mut out = BTreeMap::new();
    for path in markdown_files(&root.join(".agents/skills"))? {
        let text = crate::read(&path)?;
        let filled = skills
            .covers(&text)
            .and_then(|()| skills.fill(&text))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        out.insert(path, filled);
    }
    let missing = skills.missing();
    if missing.is_empty() {
        Ok(out)
    } else {
        Err(format!(
            "no skill in .agents/skills covers these; name each in a `berc:from command` block or a `berc:covers` line, or leave it out in erc_book/src/skills.rs with a reason:\n  {}",
            missing.join("\n  ")
        ))
    }
}

impl Skills<'_> {
    /// `text` with the body of each block written again. A marker in a fenced block is an example, not a block.
    fn fill(&mut self, text: &str) -> Result<String, String> {
        let mut out = String::new();
        let mut open: Option<&str> = None;
        for (_, line, fenced) in lines(text) {
            let marker = line.trim_end();
            let starts = marker
                .strip_prefix(BLOCK)
                .and_then(|l| l.strip_suffix(" -->"))
                .filter(|_| !fenced);
            match (open, starts) {
                (Some(what), Some(_)) => return Err(unclosed(what)),
                (None, Some(what)) => {
                    let body = self
                        .block(what)
                        .map_err(|e| format!("block `{what}`: {e}"))?;
                    write!(out, "{marker}\n\n{}\n\n", body.trim()).unwrap();
                    open = Some(what);
                }
                (Some(_), None) if marker == BLOCK_END && !fenced => {
                    out.push_str(line);
                    open = None;
                }
                (Some(_), None) => {}
                (None, None) => out.push_str(line),
            }
        }
        open.map_or(Ok(out), |what| Err(unclosed(what)))
    }

    fn block(&mut self, what: &str) -> Result<String, String> {
        let (kind, arguments) = what.split_once(' ').unwrap_or((what, ""));
        match kind {
            "command" => self.command(arguments),
            "section" => {
                let (page, anchor) = arguments
                    .split_once('#')
                    .ok_or("a section is PAGE.md#ANCHOR")?;
                let text = crate::read(&self.docs.join(page))?;
                let section = section(&text, anchor)
                    .ok_or_else(|| format!("docs/{page} has no heading `#{anchor}`"))?;
                Ok(prose(section, page))
            }
            "page" => {
                let text = crate::read(&self.docs.join(arguments))?;
                let body = text.split_once('\n').map_or("", |(_, body)| body);
                Ok(prose(body, arguments))
            }
            "needs" => Ok(needs()),
            "checks" => checks(arguments),
            "settings" => settings(arguments),
            "guidance" => Ok(berc::cli::GUIDANCE.to_owned()),
            "recipes" => Ok(recipes(&crate::read(&self.root.join("justfile"))?)),
            "features" => self.features(arguments),
            _ => Err(format!("no kind `{kind}`")),
        }
    }

    /// A command as its definition tells it: what it does, how it is called, each option, exit codes and examples
    fn command(&mut self, path: &str) -> Result<String, String> {
        let mut command = &self.command;
        for name in path.split(' ') {
            command = command
                .find_subcommand(name)
                .ok_or_else(|| format!("berc has no command `{path}`"))?;
        }
        if command.has_subcommands() {
            return Err(format!(
                "`berc {path}` is a group: name one of its commands"
            ));
        }
        self.commands_used.insert(path.to_owned());
        let mut out = String::new();
        if let Some(about) = command.get_long_about().or(command.get_about()) {
            writeln!(out, "{}\n", help_text(&about.to_string())).unwrap();
        }
        let usage = command.clone().render_usage().to_string();
        let usage = usage.trim_start_matches("Usage:").trim();
        writeln!(out, "```sh\n{usage}\n```\n").unwrap();
        for a in command.get_arguments() {
            if a.is_hide_set() || ["help", "version"].contains(&a.get_id().as_str()) {
                continue;
            }
            write!(out, "- `{a}`").unwrap();
            if let Some(help) = a.get_help() {
                write!(out, ": {help}").unwrap();
            }
            let takes_value = a.get_action().takes_values();
            let words: Vec<String> = a
                .get_possible_values()
                .iter()
                .filter(|v| takes_value && !v.is_hide_set())
                .map(|v| format!("`{}`", v.get_name()))
                .collect();
            if !words.is_empty() && words.len() <= WORDS_MAX {
                write!(out, " ({})", words.join(", ")).unwrap();
            }
            let defaults: Vec<_> = a
                .get_default_values()
                .iter()
                .map(|v| v.to_string_lossy())
                .collect();
            if takes_value && !defaults.is_empty() {
                write!(out, "; default `{}`", defaults.join(" ")).unwrap();
            }
            out.push('\n');
        }
        if let Some(after) = command.get_after_help() {
            for part in after.to_string().split("\n\n") {
                match part.trim().strip_prefix("Examples:\n") {
                    Some(lines) => {
                        let lines: Vec<&str> = lines.lines().map(str::trim).collect();
                        write!(out, "\n```sh\n{}\n```\n", lines.join("\n")).unwrap();
                    }
                    None => write!(out, "\n{}\n", part.trim()).unwrap(),
                }
            }
        }
        Ok(out)
    }

    fn features(&mut self, ids: &str) -> Result<String, String> {
        let mut out = String::new();
        for id in ids.split_whitespace() {
            let f = self
                .features
                .get(id)
                .ok_or_else(|| format!("no feature {id}"))?;
            if !f.done {
                return Err(format!("{id} is not done"));
            }
            writeln!(out, "- {}", links(&f.summary, "../FEATURES.md")).unwrap();
            self.features_used.insert(id.to_owned());
        }
        Ok(out)
    }

    /// Notes the features a `berc:covers` line names
    fn covers(&mut self, text: &str) -> Result<(), String> {
        for (_, line, fenced) in lines(text) {
            let ids = line
                .trim()
                .strip_prefix("<!-- berc:covers ")
                .and_then(|l| l.strip_suffix(" -->"));
            if let Some(ids) = ids.filter(|_| !fenced) {
                self.features(ids)
                    .map_err(|e| format!("line `berc:covers {ids}`: {e}"))?;
            }
        }
        Ok(())
    }

    /// The commands and finished features that are in no skill
    fn missing(&self) -> Vec<String> {
        let left_out = |list: &[(&str, &str)], name: &str| list.iter().any(|(n, _)| *n == name);
        let mut commands = Vec::new();
        leaves(&self.command, "", &mut commands);
        let commands = commands
            .into_iter()
            .filter(|c| !self.commands_used.contains(c) && !left_out(COMMANDS_LEFT_OUT, c))
            .map(|c| format!("berc {c}"));
        let features = self.features.iter().filter_map(|(id, f)| {
            let area = id.split_once('-')?.0;
            let wanted = f.done
                && AREAS.contains(&area)
                && !self.features_used.contains(id)
                && !left_out(FEATURES_LEFT_OUT, id);
            wanted.then(|| format!("{id} {}", f.title))
        });
        commands.chain(features).collect()
    }
}

/// A help text as Markdown: its indented lines, which are commands and file contents, in a fenced block
fn help_text(text: &str) -> String {
    let mut out = String::new();
    let mut fenced = false;
    for line in text.lines() {
        let indented = line.starts_with("  ");
        if indented != fenced {
            out.push_str(if indented { "\n```text\n" } else { "```\n\n" });
            fenced = indented;
        }
        out.push_str(line.strip_prefix("  ").unwrap_or(line));
        out.push('\n');
    }
    if fenced {
        out.push_str("```\n");
    }
    // The first line is the short text, which clap wants without its full stop
    let (first, rest) = out
        .trim_end()
        .split_once('\n')
        .unwrap_or((out.trim_end(), ""));
    let stop = if first.ends_with(['.', ':']) { "" } else { "." };
    format!("{first}{stop}\n{rest}").trim_end().to_owned()
}

fn unclosed(what: &str) -> String {
    format!("the block `{what}` has no `{BLOCK_END}` of its own")
}

/// The most words of an option that are listed; `berc CMD --help` has the longer lists
const WORDS_MAX: usize = 12;

/// The commands without subcommands, as they are typed after `berc`
fn leaves(command: &clap::Command, path: &str, out: &mut Vec<String>) {
    for sub in command.get_subcommands() {
        if sub.is_hide_set() || sub.get_name() == "help" {
            continue;
        }
        let path = format!("{path} {}", sub.get_name());
        if sub.has_subcommands() {
            leaves(sub, &path, out);
        } else {
            out.push(path.trim().to_owned());
        }
    }
}

/// The Markdown files under a folder, in order of their paths
fn markdown_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for path in crate::entries(folder)? {
        if path.is_dir() {
            out.extend(markdown_files(&path)?);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
    Ok(out)
}

/// A feature file's id with what the skills need of it
fn feature(text: &str) -> Option<(String, Feature)> {
    let front = text.strip_prefix("---\n")?.split("\n---").next()?;
    let key = |name: &str| {
        let line = front.lines().find_map(|l| l.strip_prefix(name))?;
        let value = line.strip_prefix(':')?.trim();
        // A value YAML would misread is in double quotes
        Some(
            value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .map_or_else(|| value.to_owned(), |v| v.replace("\\\"", "\"")),
        )
    };
    let feature = Feature {
        done: key("status")? == "done",
        title: key("title")?,
        summary: key("summary")?,
    };
    Some((key("id")?, feature))
}

/// The lines of a Markdown text, each with whether it is in a fenced block or one of its fences
fn lines(text: &str) -> impl Iterator<Item = (usize, &str, bool)> {
    let mut at = 0;
    let mut fenced = false;
    text.split_inclusive('\n').map(move |line| {
        let start = at;
        at += line.len();
        let fence = line.trim_start().starts_with("```");
        let inside = fenced || fence;
        if fence {
            fenced = !fenced;
        }
        (start, line, inside)
    })
}

/// The depth and the text of a heading line
fn heading(line: &str) -> Option<(usize, &str)> {
    let depth = line.bytes().take_while(|b| *b == b'#').count();
    let text = line[depth..].strip_prefix(' ')?;
    (depth > 0).then(|| (depth, text.trim()))
}

/// The anchor the book gives a heading
fn anchor(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// What is under the heading of this anchor, up to the next one of its depth or higher
fn section<'t>(text: &'t str, name: &str) -> Option<&'t str> {
    let mut found: Option<(usize, usize)> = None;
    for (at, line, fenced) in lines(text) {
        let Some((depth, title)) = heading(line).filter(|_| !fenced) else {
            continue;
        };
        match found {
            Some((start, own)) if depth <= own => return Some(&text[start..at]),
            None if anchor(title) == name => found = Some((at + line.len(), depth)),
            _ => {}
        }
    }
    found.map(|(start, _)| &text[start..])
}

/// A text of the book as a skill holds it: without pictures and HTML, its links leading to the published book
fn prose(text: &str, page: &str) -> String {
    let mut out = String::new();
    let mut blank = false;
    for (_, line, fenced) in lines(text) {
        let trimmed = line.trim_start();
        if !fenced && (trimmed.starts_with("![") || trimmed.starts_with('<')) {
            continue;
        }
        let empty = trimmed.is_empty();
        if empty && blank && !fenced {
            continue;
        }
        blank = empty;
        if fenced {
            out.push_str(line);
        } else {
            out.push_str(&links(line, page));
        }
    }
    out
}

/// The links of a text with absolute targets; `page` is the page of `docs/` it is on
fn links(text: &str, page: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let (before, after) = rest.split_at(at + 2);
        out.push_str(before);
        let Some(end) = after.find(')') else {
            rest = after;
            break;
        };
        out.push_str(&target(&after[..end], page));
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn target(link: &str, page: &str) -> String {
    if link.contains("://") || link.starts_with("mailto:") {
        return link.to_owned();
    }
    let (file, anchor) = link
        .split_once('#')
        .map_or((link, String::new()), |(f, a)| (f, format!("#{a}")));
    // The path from the repository's root
    let mut path = vec!["docs"];
    path.extend(page.split('/'));
    if !file.is_empty() {
        path.pop();
    }
    for part in file.split('/').filter(|p| !p.is_empty() && *p != ".") {
        if part == ".." {
            path.pop();
        } else {
            path.push(part);
        }
    }
    // `docs/../FEATURES.md` as the page of a text at the root
    while let Some(up) = path.iter().position(|p| *p == "..") {
        path.drain(up.saturating_sub(1)..=up);
    }
    let path = path.join("/");
    match path
        .strip_prefix("docs/")
        .and_then(|p| p.strip_suffix(".md"))
    {
        Some("index") => format!("{BOOK}{anchor}"),
        Some(p) => {
            let p = p.strip_suffix("/index").unwrap_or(p);
            format!("{BOOK}{p}/{anchor}")
        }
        None => format!("{REPOSITORY}{path}{anchor}"),
    }
}

fn needs() -> String {
    let mut out = String::from("| Need | Data | What to do |\n|---|---|---|\n");
    for need in Need::FIXED {
        if let Some(give) = need.give() {
            writeln!(out, "| `{}` | {} | {give} |", need.slug(), need.about()).unwrap();
        }
    }
    writeln!(
        out,
        "| `project:KEY` | {} | `--set KEY=VALUE`, or the key in the project file |",
        Need::Project("").about()
    )
    .unwrap();
    out
}

fn checks(categories: &str) -> Result<String, String> {
    let catalogue = erc_checks::catalogue::catalogue();
    let mut out = String::new();
    for category in categories.split_whitespace() {
        if !catalogue.categories.iter().any(|c| c.id == category) {
            return Err(format!("no category {category}"));
        }
        for e in catalogue.entries.iter().filter(|e| e.category == category) {
            if erc_checks::meta::check(&e.id).is_some() {
                writeln!(out, "- `{}` {}", e.id, e.title).unwrap();
            }
        }
    }
    Ok(out)
}

fn settings(prefix: &str) -> Result<String, String> {
    let params: BTreeMap<&str, &Param> = registered()
        .iter()
        .flat_map(|c| c.meta().params)
        .filter(|p| shared_prefix(p.name).is_some() && p.name.starts_with(prefix))
        .map(|p| (p.name, p))
        .collect();
    if params.is_empty() {
        return Err(format!("no shared setting starts with `{prefix}`"));
    }
    let mut out = String::from("| Setting | Default | Meaning |\n|---|---|---|\n");
    for (name, p) in params {
        writeln!(out, "| `{name}` | {} | {} |", default(p), p.doc).unwrap();
    }
    Ok(out)
}

/// Each public recipe with the comment above it
fn recipes(justfile: &str) -> String {
    let mut out = String::from("| Recipe | What it does |\n|---|---|\n");
    let mut comment: Vec<&str> = Vec::new();
    for line in justfile.lines() {
        if let Some(c) = line.strip_prefix("# ") {
            comment.push(c);
            continue;
        }
        // An attribute such as `[linux]` is between the comment and its recipe
        if line.starts_with('[') {
            continue;
        }
        let said = std::mem::take(&mut comment).join(" ");
        let Some((head, _)) = line.split_once(':').filter(|_| !line.contains(":=")) else {
            continue;
        };
        let name = head.split(' ').next().unwrap_or_default();
        let is_recipe = name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if is_recipe && !said.is_empty() {
            let head = head.trim();
            writeln!(out, "| `just {head}` | {} |", said.replace('|', "\\|")).unwrap();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# T\n\nIntro\n\n## Name it: `a`\n\nText\n\n```sh\n# not a heading\n```\n\n### Deeper\n\nMore\n\n## Next\n\nEnd\n";

    #[test]
    fn a_section_ends_at_the_next_heading_of_its_depth() {
        assert_eq!(
            section(PAGE, "name-it-a"),
            Some("\nText\n\n```sh\n# not a heading\n```\n\n### Deeper\n\nMore\n\n")
        );
        assert_eq!(section(PAGE, "deeper"), Some("\nMore\n\n"));
        assert_eq!(section(PAGE, "next"), Some("\nEnd\n"));
        assert_eq!(section(PAGE, "not-a-heading"), None);
    }

    #[test]
    fn links_lead_to_the_published_book() {
        let on = |link: &str, page: &str| links(&format!("a [b]({link}) c"), page);
        assert_eq!(on("ci.md", "start.md"), format!("a [b]({BOOK}ci/) c"));
        assert_eq!(on("#x", "start.md"), format!("a [b]({BOOK}start/#x) c"));
        assert_eq!(
            on("../../parts.md#y", "checks/draw/index.md"),
            format!("a [b]({BOOK}parts/#y) c")
        );
        assert_eq!(
            on("checks/draw/index.md", "start.md"),
            format!("a [b]({BOOK}checks/draw/) c")
        );
        assert_eq!(
            on("docs/ci.md", "../FEATURES.md"),
            format!("a [b]({BOOK}ci/) c")
        );
        assert_eq!(
            on("../LICENSE", "start.md"),
            format!("a [b]({REPOSITORY}LICENSE) c")
        );
        assert_eq!(on("https://x.y/z", "start.md"), "a [b](https://x.y/z) c");
    }

    #[test]
    fn pictures_and_html_are_left_out_of_prose() {
        assert_eq!(
            prose("a\n\n<div>\n![p](q.svg)\n</div>\n\nb\n", "x.md"),
            "a\n\nb\n"
        );
        assert_eq!(
            prose("```html\n<div>\n```\n", "x.md"),
            "```html\n<div>\n```\n"
        );
    }

    #[test]
    fn indented_help_is_a_code_block() {
        assert_eq!(help_text("One line"), "One line.");
        assert_eq!(
            help_text("Set up:\n  a b\n    c"),
            "Set up:\n\n```text\na b\n  c\n```"
        );
    }

    #[test]
    fn a_feature_is_read_with_its_quotes() {
        let text = "---\nid: TOOL-1\ntitle: A thing\nstatus: done\nsummary: \"Reads \\\"x\\\": all.\"\n---\n\nstatus: wip\n";
        let (id, f) = feature(text).expect("a feature");
        assert_eq!(
            (id.as_str(), f.done, f.title.as_str(), f.summary.as_str()),
            ("TOOL-1", true, "A thing", "Reads \"x\": all.")
        );
    }

    #[test]
    fn recipes_have_the_comment_above_them() {
        let text = "x := \"1\"\n\n# Why.\n\n# Run it,\n# all\n[linux]\ntest *args:\n    cargo test\n\n_hidden:\n    true\n";
        assert_eq!(
            recipes(text),
            "| Recipe | What it does |\n|---|---|\n| `just test *args` | Run it, all |\n"
        );
    }

    #[test]
    fn an_open_block_is_refused() {
        let root = Path::new("");
        let mut s = Skills {
            root,
            docs: root,
            features: BTreeMap::new(),
            command: berc::cli::command(),
            commands_used: BTreeSet::new(),
            features_used: BTreeSet::new(),
        };
        let filled = s
            .fill("a\n<!-- berc:from needs -->\nstale\n<!-- berc:from-end -->\nb\n")
            .expect("fills");
        assert!(filled.starts_with("a\n<!-- berc:from needs -->\n\n| Need |"));
        assert!(filled.ends_with(" |\n\n<!-- berc:from-end -->\nb\n") && !filled.contains("stale"));
        assert_eq!(s.fill(&filled).as_ref(), Ok(&filled));
        let quoted = "```markdown\n<!-- berc:from needs -->\n```\n";
        assert_eq!(s.fill(quoted).as_deref(), Ok(quoted));
        assert!(s.covers("<!-- berc:covers TOOL-1 -->\n").is_err());
        assert!(s.fill("<!-- berc:from needs -->\n").is_err());
        assert!(
            s.fill("<!-- berc:from nothing -->\n<!-- berc:from-end -->")
                .is_err()
        );
    }
}
