//! A revision report as text for a terminal and as Markdown for a release or a pull request: both draw the same
//! sections.

use super::{BoardState, PartLineChange, Placed, RevisionReport};
use crate::Finding;
use crate::diff::net_changes::{NetChange, NetChanges, NetEdit};
use crate::diff::revision::{BomChange, FieldChange};
use crate::diff::revision_findings::FindingsChange;
use anstyle::{AnsiColor, Style};
use erc_checks::Severity;
use std::fmt::Write;

/// A part of a line
enum Piece {
    /// The report's own words
    Words(String),
    /// A name of the design, code in Markdown
    Name(String),
    /// Text about the design that may hold any character
    Prose(String),
}

type Line = Vec<Piece>;

fn words(text: impl Into<String>) -> Piece {
    Piece::Words(text.into())
}

fn name(text: impl Into<String>) -> Piece {
    Piece::Name(text.into())
}

/// `names` with commas between them
fn list(names: &[String]) -> Line {
    let mut out = Line::new();
    for text in names {
        if !out.is_empty() {
            out.push(words(", "));
        }
        out.push(name(text));
    }
    out
}

/// The lines of one kind of change
struct Group {
    /// `new`, `gone`
    word: &'static str,
    color: AnsiColor,
    lines: Vec<Line>,
    /// How many things changed: a line can stand for several boards
    count: usize,
}

const NEW: (&str, AnsiColor) = ("new", AnsiColor::Green);
const GONE: (&str, AnsiColor) = ("gone", AnsiColor::Red);
const CHANGED: (&str, AnsiColor) = ("changed", AnsiColor::Yellow);
const RENAMED: (&str, AnsiColor) = ("renamed", AnsiColor::Yellow);
const MOVED: (&str, AnsiColor) = ("moved", AnsiColor::Yellow);
/// A finding that is waived in the newer revision only
const WAIVED: (&str, AnsiColor) = ("waived", AnsiColor::Red);
/// A finding that was waived in the older revision only
const UNWAIVED: (&str, AnsiColor) = ("not waived any more", AnsiColor::Green);
const NOT_COMPARED: (&str, AnsiColor) = ("not compared", AnsiColor::Red);

struct Section {
    title: &'static str,
    /// The board it is about, when there are several
    board: Option<String>,
    groups: Vec<Group>,
    note: Option<String>,
}

impl Section {
    /// The section with each line under its word, in the order the words first come
    fn new(title: &'static str, lines: Vec<((&'static str, AnsiColor), Line)>) -> Section {
        let lines = lines.into_iter().map(|(word, line)| (word, 1, line));
        Section::counted(title, lines)
    }

    /// [`Section::new`] with how many things each line stands for
    fn counted(
        title: &'static str,
        lines: impl Iterator<Item = ((&'static str, AnsiColor), usize, Line)>,
    ) -> Section {
        let mut groups: Vec<Group> = Vec::new();
        for ((word, color), count, line) in lines {
            match groups.iter_mut().find(|group| group.word == word) {
                Some(group) => {
                    group.lines.push(line);
                    group.count += count;
                }
                None => groups.push(Group {
                    word,
                    color,
                    lines: vec![line],
                    count,
                }),
            }
        }
        Section {
            title,
            board: None,
            groups,
            note: None,
        }
    }

    /// What changed by each word, `2 new, 1 gone`; the words in the order of the section
    fn count(&self) -> String {
        let groups = self.groups.iter();
        let counts: Vec<String> = groups
            .map(|group| format!("{} {}", group.count, group.word))
            .collect();
        match counts.is_empty() {
            true => "no change".to_owned(),
            false => counts.join(", "),
        }
    }
}

impl RevisionReport {
    /// The report as text: the two revisions, each change on a line, and the counts at the end
    pub fn to_text(&self) -> String {
        self.text(false)
    }

    /// [`RevisionReport::to_text`] with ANSI colours; a writer like `anstream` strips them again on a pipe
    pub fn to_text_color(&self) -> String {
        self.text(true)
    }

    fn text(&self, color: bool) -> String {
        let style = |style: Style| if color { style } else { Style::new() };
        let bold = style(Style::new().bold());
        let mut out = String::new();
        // Writing to a String does not fail
        let _ = writeln!(
            out,
            "{bold}{} -> {}{bold:#}",
            plain(&self.old),
            plain(&self.new)
        );
        let sections = self.sections();
        for section in &sections {
            if section.groups.is_empty() && section.note.is_none() {
                continue;
            }
            let board = section.board.as_ref();
            let of = board.map_or(String::new(), |board| format!(" of {}", plain(board)));
            let _ = writeln!(out, "\n{bold}{}{of}{bold:#}", section.title);
            for group in &section.groups {
                let mark = style(group.color.on_default().bold());
                for line in &group.lines {
                    let gap = " ".repeat(8_usize.saturating_sub(group.word.len() + 1));
                    let _ = write!(out, "  {mark}{}{mark:#} {gap}", group.word);
                    for piece in line {
                        let (Piece::Words(text) | Piece::Name(text) | Piece::Prose(text)) = piece;
                        out.push_str(&plain(text));
                    }
                    out.push('\n');
                }
            }
            if let Some(note) = &section.note {
                let _ = writeln!(out, "  {note}");
            }
        }
        out.push('\n');
        for line in self.summary(&sections) {
            let _ = writeln!(out, "{line}");
        }
        out
    }

    /// The report as GitHub-flavoured Markdown: the counts first, then each change once
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "## Changes from {} to {}\n",
            code(&self.old),
            code(&self.new)
        );
        let sections = self.sections();
        for line in self.summary(&sections) {
            let _ = writeln!(out, "- {}", escaped(&line));
        }
        for section in &sections {
            if section.groups.is_empty() && section.note.is_none() {
                continue;
            }
            let board = section.board.as_ref();
            let of = board.map_or(String::new(), |board| format!(" of {}", code(board)));
            let _ = writeln!(out, "\n### {}{of}", section.title);
            for group in &section.groups {
                let mut word = group.word.to_owned();
                if let Some(first) = word.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                let _ = writeln!(out, "\n**{word}**\n");
                for line in &group.lines {
                    out.push_str("- ");
                    for piece in line {
                        match piece {
                            Piece::Words(text) => out.push_str(text),
                            Piece::Name(text) => out.push_str(&code(text)),
                            Piece::Prose(text) => out.push_str(&escaped(text)),
                        }
                    }
                    out.push('\n');
                }
            }
            if let Some(note) = &section.note {
                let _ = writeln!(out, "\n{note}");
            }
        }
        out
    }

    /// A line of counts for the findings and for each section
    fn summary(&self, sections: &[Section]) -> Vec<String> {
        let lines = sections.iter().map(|section| {
            let mut line = section.title.to_owned();
            if let Some(board) = &section.board {
                let _ = write!(line, " of {}", plain(board));
            }
            let _ = write!(line, ": {}", section.count());
            if let (FINDINGS, Some(change)) = (section.title, &self.findings) {
                let _ = write!(line, "{}, {} the same", severities(change), change.same);
            }
            line
        });
        lines.collect()
    }

    fn sections(&self) -> Vec<Section> {
        let mut out = Vec::new();
        out.extend(self.findings.as_ref().map(findings));
        let linked = self.boards.iter().filter_map(|board| {
            let (word, why) = match &board.state {
                BoardState::Added => (NEW, None),
                BoardState::Removed => (GONE, None),
                BoardState::NotCompared { why } => (NOT_COMPARED, Some(why)),
                BoardState::Compared(_) => return None,
            };
            let mut line = match board.boards.is_empty() {
                true => vec![words("the linked boards")],
                false => list(&board.boards),
            };
            if let Some(why) = why {
                line.push(Piece::Prose(format!(": {why}")));
            }
            Some((word, board.boards.len().max(1), line))
        });
        let linked: Vec<_> = linked.collect();
        if !linked.is_empty() {
            out.push(Section::counted("Linked boards", linked.into_iter()));
        }
        for board in &self.boards {
            let BoardState::Compared(changes) = &board.state else {
                continue;
            };
            let sections = [
                changes.nets.as_ref().map(nets),
                changes.parts.as_deref().map(|parts| {
                    let lines = parts.iter().map(|p| part(&p.designator, &p.change));
                    Section::new("Parts", new_first(lines.collect()))
                }),
                changes.bom.as_deref().map(|lines| {
                    // The parts say which came and went, where they are listed
                    let has_parts = changes.parts.is_some();
                    let lines = lines.iter().map(|l| bom(l, !has_parts));
                    Section::new("BOM lines", new_first(lines.collect()))
                }),
            ];
            out.extend(sections.into_iter().flatten().map(|section| Section {
                board: (self.boards.len() > 1).then(|| board.boards.join(", ")),
                ..section
            }));
        }
        out
    }
}

const FINDINGS: &str = "Findings";

fn findings(change: &FindingsChange) -> Section {
    let all = || change.added.iter().chain(&change.gone);
    let own = all().next().map(|finding| &finding.board);
    let has_boards = all().any(|finding| Some(&finding.board) != own);
    let line = |finding: &Finding| {
        let mut line = vec![
            words(format!("{} ", finding.severity)),
            name(&finding.check),
        ];
        if has_boards {
            line.extend([words(" on "), name(&finding.board)]);
        }
        line.push(Piece::Prose(format!(": {}", finding.message)));
        let subjects: Vec<String> = finding.subjects.iter().map(ToString::to_string).collect();
        if !subjects.is_empty() {
            line.push(words(" ("));
            line.extend(list(&subjects));
            line.push(words(")"));
        }
        line
    };
    let word = |finding: &Finding, waiver, plain| match FindingsChange::waiver_only(finding) {
        true => waiver,
        false => plain,
    };
    let mut lines: Vec<_> = change
        .added
        .iter()
        .map(|f| (word(f, UNWAIVED, NEW), line(f)))
        .chain(change.gone.iter().map(|f| (word(f, WAIVED, GONE), line(f))))
        .collect();
    let order = [NEW, UNWAIVED, GONE, WAIVED];
    lines.sort_by_key(|(word, _)| order.iter().position(|w| w == word));
    Section::new(FINDINGS, lines)
}

/// How bad the new findings are: ` (new: 1 error, 2 warnings)`
fn severities(change: &FindingsChange) -> String {
    let all = [
        Severity::Error,
        Severity::Warning,
        Severity::Suggestion,
        Severity::Info,
    ];
    let new = |severity| {
        let added = change.added.iter();
        added
            .filter(|f| f.severity == severity && !FindingsChange::waiver_only(f))
            .count()
    };
    let counts: Vec<String> = all
        .into_iter()
        .map(|severity| (new(severity), severity))
        .filter(|(count, _)| *count > 0)
        .map(|(count, severity)| counted(count, severity.name()))
        .collect();
    match counts.is_empty() {
        true => String::new(),
        false => format!(" (new: {})", counts.join(", ")),
    }
}

/// The new lines first, then the gone and the changed ones, each kind in its order
fn new_first(
    mut lines: Vec<((&'static str, AnsiColor), Line)>,
) -> Vec<((&'static str, AnsiColor), Line)> {
    let order = [NEW, GONE, CHANGED];
    lines.sort_by_key(|(word, _)| order.iter().position(|w| w == word));
    lines
}

fn counted(count: usize, what: &str) -> String {
    format!("{count} {what}{}", if count == 1 { "" } else { "s" })
}

fn nets(nets: &NetChanges) -> Section {
    let lines = nets.changes.iter().map(net).collect();
    let by_parts = (nets.by_parts > 0).then(|| {
        format!(
            "{} changed only by the pins of new or gone parts, listed with the parts.",
            counted(nets.by_parts, "net")
        )
    });
    Section {
        note: by_parts,
        ..Section::new("Nets", lines)
    }
}

fn net(change: &NetChange) -> ((&'static str, AnsiColor), Line) {
    // The pins of a net that only one revision has, and how many the moves list
    let one_sided = |net: &str, pins: &[String], moved: usize| {
        let mut line = vec![name(net), words(": ")];
        line.extend(list(pins));
        if moved > 0 {
            let and = if pins.is_empty() { "" } else { ", and " };
            line.push(words(format!("{and}{} moved", counted(moved, "pin"))));
        }
        line
    };
    match change {
        NetChange::Renamed { was, now, with } => {
            let mut line = vec![name(was), words(" -> "), name(now)];
            line.extend(edit(with));
            (RENAMED, line)
        }
        NetChange::Moved {
            pins,
            from,
            to,
            from_is_gone,
            to_is_new,
        } => {
            let mut line = list(pins);
            line.extend([words(" from "), name(from)]);
            if *from_is_gone {
                line.push(words(", which is gone,"));
            }
            line.extend([words(" to "), name(to)]);
            if *to_is_new {
                line.push(words(", which is new"));
            }
            (MOVED, line)
        }
        NetChange::Added { net, pins, moved } => (NEW, one_sided(net, pins, *moved)),
        NetChange::Removed { net, pins, moved } => (GONE, one_sided(net, pins, *moved)),
        NetChange::Changed { net, with } => {
            let mut line = vec![name(net)];
            line.extend(edit(with));
            (CHANGED, line)
        }
    }
}

fn edit(with: &NetEdit) -> Line {
    let mut out = Line::new();
    for (pins, what) in [(&with.pins_gone, "without "), (&with.pins_new, "with ")] {
        if !pins.is_empty() {
            out.push(words(format!(", now {what}")));
            out.extend(list(pins));
        }
    }
    if let Some((was, now)) = &with.class {
        out.extend([words(", net class "), name(was), words(" -> "), name(now)]);
    }
    out
}

fn part(designator: &str, change: &PartLineChange) -> ((&'static str, AnsiColor), Line) {
    let mut line = vec![name(designator)];
    let word = match change {
        PartLineChange::Added(placed) => {
            line.extend(placed_line(placed));
            NEW
        }
        PartLineChange::Removed(placed) => {
            line.extend(placed_line(placed));
            GONE
        }
        PartLineChange::Changed { fields } => {
            for (i, change) in fields.iter().enumerate() {
                line.push(words(if i == 0 { ": " } else { "; " }));
                line.extend(field(change));
            }
            CHANGED
        }
    };
    (word, line)
}

fn placed_line(placed: &Placed) -> Line {
    let mut out = Line::new();
    if let Some(what) = &placed.what {
        out.extend([words(": "), name(what)]);
    }
    for (i, pin) in placed.pins.iter().enumerate() {
        let before = if i == 0 { "; pin " } else { ", " };
        out.extend([words(before), name(&pin.pin), words(" on "), name(&pin.net)]);
    }
    if placed.alone > 0 {
        let more = if placed.pins.is_empty() { "" } else { "more " };
        out.push(words(format!(
            "; {} {more}{} alone on a net",
            placed.alone,
            if placed.alone == 1 { "pin" } else { "pins" }
        )));
    }
    out
}

fn field(change: &FieldChange) -> Line {
    let mut out = vec![Piece::Prose(change.field.clone()), words(" ")];
    let value = |text: &Option<String>| match text.as_deref() {
        Some(text) if !text.is_empty() => name(text),
        _ => words("(empty)"),
    };
    out.extend([value(&change.was), words(" -> "), value(&change.now)]);
    out
}

/// A BOM line with its numbers of parts, and with the parts that came and went when `has_parts`
fn bom(change: &BomChange, has_parts: bool) -> ((&'static str, AnsiColor), Line) {
    let (was, now) = (change.was.len(), change.now.len());
    let (word, count) = match (was, now) {
        (0, _) => (NEW, counted(now, "part")),
        (_, 0) => (GONE, counted(was, "part")),
        _ => (CHANGED, format!("{was} -> {}", counted(now, "part"))),
    };
    let mut line = vec![name(&change.line), words(format!(": {count}"))];
    if has_parts {
        let not_in = |of: &[String], other: &[String]| -> Vec<String> {
            let left = of.iter().filter(|designator| !other.contains(designator));
            left.cloned().collect()
        };
        let sides = [
            (not_in(&change.now, &change.was), "new"),
            (not_in(&change.was, &change.now), "gone"),
        ];
        for (designators, what) in sides {
            if !designators.is_empty() {
                line.push(words(format!("; {what} ")));
                line.extend(list(&designators));
            }
        }
    }
    (word, line)
}

/// Text on one line without the control characters that a terminal acts on
fn plain(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// A name as inline code. Its fence is longer than any run of backticks in it.
fn code(text: &str) -> String {
    if text.is_empty() {
        return "(empty)".to_owned();
    }
    let text = plain(text);
    let runs = text.split(|c| c != '`').map(str::len);
    let fence = "`".repeat(runs.max().unwrap_or(0) + 1);
    match text.starts_with('`') || text.ends_with('`') {
        true => format!("{fence} {text} {fence}"),
        false => format!("{fence}{text}{fence}"),
    }
}

/// Parts a word so that GitHub makes no mention, issue or link of it; Markdown does not show it
const PARTED: &str = "<!-- -->";

/// Text that Markdown shows as it is, on one line. An underscore inside a word needs no escape.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        let after = rest.peek().copied().unwrap_or(' ');
        match c {
            c if c.is_control() => out.push(' '),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '_' if before.is_alphanumeric() && after.is_alphanumeric() => out.push(c),
            '\\' | '`' | '*' | '_' | '[' | ']' | '~' | '|' => out.extend(['\\', c]),
            '@' if after.is_alphanumeric() => out.extend(["@", PARTED]),
            '#' if after.is_ascii_digit() => out.extend(["#", PARTED]),
            ':' if after == '/' => out.extend([":", PARTED]),
            '.' if out.to_ascii_lowercase().ends_with("www") => out.extend([PARTED, "."]),
            _ => out.push(c),
        }
        before = c;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_from_a_design_is_no_markdown() {
        assert_eq!(code("Net-(R1-Pad2)"), "`Net-(R1-Pad2)`");
        assert_eq!(code("a`b"), "``a`b``");
        assert_eq!(code("`a"), "`` `a ``");
        assert_eq!(code("a\nb"), "`a b`");
        assert_eq!(
            escaped("SPI_CLK of <b>*U1*</b> [x](y)\n_z_"),
            r"SPI_CLK of &lt;b&gt;\*U1\*&lt;/b&gt; \[x\](y) \_z\_"
        );
    }

    #[test]
    fn text_from_a_design_mentions_and_links_nothing() {
        assert_eq!(
            escaped("@name #12 https://a.b www.a.b"),
            "@<!-- -->name #<!-- -->12 https:<!-- -->//a.b www<!-- -->.a.b"
        );
        let quiet = "5 V @ 2 A, #RESET: 10 kohm, row.";
        assert_eq!(escaped(quiet), quiet);
    }

    fn report(boards: Vec<super::super::BoardReport>) -> RevisionReport {
        RevisionReport {
            schema: super::super::REVISION_REPORT_SCHEMA,
            old: "v1".to_owned(),
            new: "v2".to_owned(),
            findings: None,
            boards,
        }
    }

    #[test]
    fn a_pin_number_is_no_markdown_and_no_command_of_a_terminal() {
        let placed = Placed {
            what: Some("10k".to_owned()),
            pins: vec![super::super::PinOnNet {
                pin: "*1*\u{1b}[2J\r".to_owned(),
                net: "A".to_owned(),
            }],
            alone: 0,
        };
        let changes = super::super::BoardChanges {
            nets: None,
            parts: Some(vec![super::super::PartLine {
                designator: "R1".to_owned(),
                change: PartLineChange::Added(placed),
            }]),
            bom: None,
        };
        let report = report(vec![super::super::BoardReport {
            boards: vec!["main".to_owned()],
            state: BoardState::Compared(changes),
        }]);
        let text = report.to_text();
        assert!(text.contains("pin *1* [2J  on A"), "{text}");
        let markdown = report.to_markdown();
        assert!(markdown.contains("pin `*1* [2J ` on `A`"), "{markdown}");
    }

    #[test]
    fn linked_boards_are_counted_and_not_their_lines() {
        let board = |boards: &[&str], state| super::super::BoardReport {
            boards: boards.iter().map(|b| (*b).to_owned()).collect(),
            state,
        };
        let why = "berc.toml: no".to_owned();
        let text = report(vec![
            board(&["io@A", "io@B"], BoardState::Added),
            board(&[], BoardState::NotCompared { why }),
        ])
        .to_text();
        assert!(
            text.contains("Linked boards: 2 new, 1 not compared"),
            "{text}"
        );
        assert!(text.contains("the linked boards: berc.toml: no"), "{text}");
    }
}
