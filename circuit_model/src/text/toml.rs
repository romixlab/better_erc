//! The part of TOML that the text form needs: a tree with lines, and a writer whose layout never varies.

use super::TextError;
use crate::limits::TEXT_BYTES_MAX;
use std::fmt::Write as _;
use toml_edit::{Document, Item, TableLike};

/// The longest line that a list or a table is written on.
const LINE_MAX: usize = 120;
/// Where the comment behind a heading starts.
const ASIDE_COLUMN: usize = 34;

/// A value of the tree.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Tree {
    Text(String),
    Number(f64),
    Integer(i64),
    Flag(bool),
    List(Vec<Tree>),
    Table(Vec<(String, Tree)>),
}

/// A table with a heading of its own.
#[derive(Clone, Debug, Default)]
pub(super) struct Section {
    /// The names of the heading; empty for the top of the file.
    pub path: Vec<String>,
    /// `[[...]]`, not `[...]`.
    pub repeated: bool,
    pub remark: String,
    pub aside: String,
    pub line: usize,
    pub entries: Vec<(String, Tree)>,
}

/// A number the way the text form writes it: thousands and small ones with an exponent that is a multiple of three.
pub(crate) fn number(n: f64) -> String {
    let size = n.abs();
    if !n.is_finite() || size == 0.0 || (1e-3..1e4).contains(&size) {
        return format!("{n:?}");
    }
    let shortest = format!("{n:e}");
    let (sign, unsigned) = shortest
        .strip_prefix('-')
        .map_or(("", shortest.as_str()), |s| ("-", s));
    let (mantissa, exponent) = unsigned.split_once('e').unwrap_or((unsigned, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let shift = exponent.rem_euclid(3) as usize;
    let mut digits = mantissa.replace('.', "");
    while digits.len() < shift + 1 {
        digits.push('0');
    }
    let (whole, fraction) = digits.split_at(shift + 1);
    let point = if fraction.is_empty() { "" } else { "." };
    format!("{sign}{whole}{point}{fraction}e{}", exponent - shift as i32)
}

fn key(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    if bare { name.to_owned() } else { quoted(name) }
}

fn quoted(text: &str) -> String {
    let lines = text.contains('\n');
    let mut out = String::from(if lines { "\"\"\"\n" } else { "\"" });
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            // Over several lines only quotes in a row and one at the end need it
            '"' if lines && chars.peek().is_some_and(|n| *n != '"') => out.push('"'),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push('\n'),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push_str(if lines { "\"\"\"" } else { "\"" });
    out
}

impl Tree {
    pub(super) fn inline(&self) -> String {
        match self {
            Tree::Text(t) => quoted(t),
            Tree::Number(n) => number(*n),
            Tree::Integer(n) => n.to_string(),
            Tree::Flag(b) => b.to_string(),
            Tree::List(l) => format!(
                "[{}]",
                l.iter().map(Tree::inline).collect::<Vec<_>>().join(", ")
            ),
            Tree::Table(t) if t.is_empty() => "{}".into(),
            Tree::Table(t) => {
                let entries: Vec<String> = t
                    .iter()
                    .map(|(k, v)| format!("{} = {}", key(k), v.inline()))
                    .collect();
                format!("{{ {} }}", entries.join(", "))
            }
        }
    }
}

/// `name = [...]` over as many lines as it takes, each as full as it can be.
fn wrapped(name: &str, list: &[Tree], out: &mut String) {
    let mut line = format!("{} = [", key(name));
    for (i, v) in list.iter().enumerate() {
        let last = i + 1 == list.len();
        let text = format!("{}{}", v.inline(), if last { "]" } else { "," });
        let start = line.ends_with('[') || line == "  ";
        if !start && line.len() + 1 + text.len() > LINE_MAX {
            out.push_str(&line);
            out.push('\n');
            line = "  ".into();
        } else if !start {
            line.push(' ');
        }
        line.push_str(&text);
    }
    out.push_str(&line);
    out.push('\n');
}

fn comment(text: &str, out: &mut String) {
    for line in text.lines() {
        if !line.is_empty() && !line.starts_with('#') {
            out.push_str("# ");
        }
        // A control character would end the comment for another reader of TOML
        out.extend(line.chars().filter(|c| !c.is_control() || *c == '\t'));
        out.push('\n');
    }
}

/// Writes the sections one after the other, a blank line before each one of the top level.
pub(super) fn write(sections: &[Section]) -> String {
    let mut out = String::new();
    for s in sections {
        if s.path.len() == 1 && !out.is_empty() {
            out.push('\n');
        }
        comment(&s.remark, &mut out);
        let path = s.path.iter().map(|p| key(p)).collect::<Vec<_>>().join(".");
        let heading = if s.repeated {
            format!("[[{path}]]")
        } else {
            format!("[{path}]")
        };
        out.push_str(&heading);
        if !s.aside.is_empty() {
            let gap = ASIDE_COLUMN.saturating_sub(heading.len()).max(1);
            out.extend(std::iter::repeat_n(' ', gap));
            comment(&s.aside.replace('\n', " "), &mut out);
        } else {
            out.push('\n');
        }
        let mut below = Vec::new();
        for (name, v) in &s.entries {
            let line = format!("{} = {}", key(name), v.inline());
            match v {
                Tree::Table(t) if line.len() > LINE_MAX => below.push((name, t)),
                Tree::List(l) if line.len() > LINE_MAX => wrapped(name, l, &mut out),
                _ => {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
        }
        for (name, entries) in below {
            let _ = writeln!(out, "[{path}.{}]", key(name));
            for (k, v) in entries {
                match v {
                    Tree::List(l) if v.inline().len() + key(k).len() + 3 > LINE_MAX => {
                        wrapped(k, l, &mut out)
                    }
                    _ => {
                        let _ = writeln!(out, "{} = {}", key(k), v.inline());
                    }
                }
            }
        }
    }
    out
}

struct Lines<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn of(text: &'a str) -> Lines<'a> {
        Lines {
            text,
            starts: std::iter::once(0)
                .chain(text.match_indices('\n').map(|(i, _)| i + 1))
                .collect(),
        }
    }
    fn line(&self, at: usize) -> usize {
        self.starts.partition_point(|s| *s <= at)
    }
    /// The comment behind the heading that starts at `at`, and the one lines above it.
    fn comments(&self, at: usize) -> (String, String) {
        let row = self.line(at).saturating_sub(1);
        let line = |r: usize| -> &'a str {
            let from = self.starts.get(r).copied().unwrap_or(0);
            let to = self.starts.get(r + 1).copied().unwrap_or(self.text.len());
            self.text.get(from..to).unwrap_or("").trim_end()
        };
        // The heading itself has no `#` outside of quotes
        let mut quote = false;
        let aside = line(row)
            .char_indices()
            .find(|(_, c)| {
                quote ^= *c == '"';
                *c == '#' && !quote
            })
            .and_then(|(i, _)| line(row).get(i..))
            .unwrap_or("");
        let above = (0..row).rev().take_while(|r| {
            let l = line(*r).trim_start();
            l.is_empty() || l.starts_with('#')
        });
        let mut above: Vec<&str> = above.map(|r| line(r).trim_start()).collect();
        above.reverse();
        let remark = above.join("\n");
        (remark.trim_matches('\n').to_owned(), aside.to_owned())
    }
}

/// Reads a text as its sections, in the order they are written.
///
/// The second value counts the comments that stand elsewhere than at a heading.
pub(super) fn read(text: &str) -> Result<(Vec<Section>, usize), TextError> {
    if text.len() > TEXT_BYTES_MAX {
        return Err(TextError::new(
            0,
            format!("the text is longer than {TEXT_BYTES_MAX} bytes"),
        ));
    }
    let lines = Lines::of(text);
    let doc = Document::parse(text).map_err(|e| {
        let line = e.span().map_or(0, |s| lines.line(s.start));
        TextError::new(line, e.message().to_owned())
    })?;
    let mut out = Vec::new();
    collect(doc.as_table(), &[], false, 0, &lines, &mut out)?;
    out.sort_by_key(|s: &Section| s.line);
    // Every comment line belongs to a heading, or is counted
    let kept: usize = out
        .iter()
        .map(|s| comment_lines(&s.remark) + usize::from(!s.aside.is_empty()))
        .sum();
    let all = text
        .lines()
        .filter(|l| l.trim_start().starts_with('#'))
        .count()
        + out.iter().filter(|s| !s.aside.is_empty()).count();
    Ok((out, all.saturating_sub(kept)))
}

fn comment_lines(text: &str) -> usize {
    text.lines().filter(|l| l.starts_with('#')).count()
}

fn collect(
    table: &dyn TableLike,
    path: &[String],
    repeated: bool,
    at: usize,
    lines: &Lines,
    out: &mut Vec<Section>,
) -> Result<(), TextError> {
    let (remark, aside) = if path.is_empty() {
        Default::default()
    } else {
        lines.comments(at)
    };
    let mut section = Section {
        path: path.to_vec(),
        repeated,
        remark,
        aside,
        line: if path.is_empty() { 0 } else { lines.line(at) },
        entries: Vec::new(),
    };
    let below =
        |name: &str| -> Vec<String> { path.iter().cloned().chain([name.to_owned()]).collect() };
    for (name, item) in table.iter() {
        match item {
            Item::None => {}
            Item::Value(v) => section.entries.push((name.to_owned(), value(v, lines)?)),
            Item::Table(t) => {
                let from = out.len();
                collect(
                    t,
                    &below(name),
                    false,
                    t.span().map_or(at, |s| s.start),
                    lines,
                    out,
                )?;
                // `[a.b]` alone makes `a` too, which has no heading
                if t.is_implicit() {
                    let path = below(name);
                    let own = out
                        .iter()
                        .skip(from)
                        .position(|s| s.path == path && !s.repeated);
                    own.map(|i| out.remove(from + i));
                }
            }
            Item::ArrayOfTables(a) => {
                for t in a.iter() {
                    collect(
                        t,
                        &below(name),
                        true,
                        t.span().map_or(at, |s| s.start),
                        lines,
                        out,
                    )?;
                }
            }
        }
    }
    out.push(section);
    Ok(())
}

fn value(v: &toml_edit::Value, lines: &Lines) -> Result<Tree, TextError> {
    use toml_edit::Value;
    Ok(match v {
        Value::String(s) => Tree::Text(s.value().clone()),
        Value::Integer(n) => Tree::Integer(*n.value()),
        Value::Float(n) => Tree::Number(*n.value()),
        Value::Boolean(b) => Tree::Flag(*b.value()),
        Value::Datetime(_) => {
            let line = v.span().map_or(0, |s| lines.line(s.start));
            return Err(TextError::new(line, "a date is no value of a circuit"));
        }
        Value::Array(a) => Tree::List(
            a.iter()
                .map(|v| value(v, lines))
                .collect::<Result<_, _>>()?,
        ),
        Value::InlineTable(t) => Tree::Table(
            t.iter()
                .map(|(k, v)| Ok((k.to_owned(), value(v, lines)?)))
                .collect::<Result<_, TextError>>()?,
        ),
    })
}
