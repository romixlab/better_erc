//! From files to logical lines: comments, continuations and includes.

use crate::limits::*;
use std::fmt;
use std::rc::Rc;

/// Something that was not understood, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub file: String,
    /// From 1; 0 for the file as a whole.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

/// Why a netlist cannot be read at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The main file does not read; the reason is the caller's.
    File { file: String, reason: String },
    /// A limit of [`crate::limits`].
    Limit(String),
    /// The circuits break a rule of the model.
    Model(circuit_model::ModelError),
    /// There is no circuit in it.
    Empty,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::File { file, reason } => write!(f, "{file}: {reason}"),
            Error::Limit(what) => write!(f, "{what}"),
            Error::Model(e) => write!(f, "{e}"),
            Error::Empty => write!(f, "no subcircuit and no element found"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Model(e) => Some(e),
            _ => None,
        }
    }
}

/// Reads a file below the caller's folder: its path with `/`, and the most bytes to give.
pub(crate) type ReadFile<'a> = &'a dyn Fn(&str, usize) -> Result<Vec<u8>, String>;

/// Where a line starts.
#[derive(Clone, Debug)]
pub(crate) struct Place {
    pub file: Rc<str>,
    pub line: usize,
}

/// A line with its continuations, without comments.
#[derive(Clone, Debug)]
pub(crate) struct Line {
    pub place: Place,
    pub text: String,
    /// The comment lines right above it, each with a `#`.
    pub remark: String,
}

/// Collects notes up to the limit.
#[derive(Default)]
pub(crate) struct Notes {
    notes: Vec<Note>,
    more: usize,
}

impl Notes {
    pub(crate) fn add(&mut self, place: &Place, message: impl Into<String>) {
        if self.notes.len() < NOTES_MAX {
            self.notes.push(Note {
                file: place.file.to_string(),
                line: place.line,
                message: message.into(),
            });
        } else {
            self.more += 1;
        }
    }

    pub(crate) fn finish(mut self, main: &str) -> Vec<Note> {
        if self.more > 0 {
            self.notes.push(Note {
                file: main.to_owned(),
                line: 0,
                message: format!("{} more notes", self.more),
            });
        }
        self.notes
    }
}

/// The path of `name` as a file at `from` includes it; `None` when it leaves the folder.
fn below(from: &str, name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    if name.is_empty() || name.starts_with(['/', '~']) || name.contains([':', '\0']) {
        return None;
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// The line without the comment at its end: `;`, ` $ ` and ` //`.
fn uncommented(line: &str) -> &str {
    let mut before = ' ';
    for (i, c) in line.char_indices() {
        let rest = line.get(i..).unwrap_or("");
        let starts = c == ';'
            || (before.is_whitespace() && rest.starts_with("//"))
            || (c == '$'
                && before.is_whitespace()
                && rest.chars().nth(1).is_none_or(char::is_whitespace));
        if starts {
            return line.get(..i).unwrap_or("");
        }
        before = c;
    }
    line
}

pub(crate) struct Reader<'a> {
    pub read: ReadFile<'a>,
    pub notes: &'a mut Notes,
    pub lines: Vec<Line>,
    bytes: usize,
    files: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(read: ReadFile<'a>, notes: &'a mut Notes) -> Reader<'a> {
        Reader {
            read,
            notes,
            lines: Vec::new(),
            bytes: 0,
            files: 0,
        }
    }

    /// Reads a file and everything it includes; with a `section`, only what stands between `.lib section` and `.endl`.
    pub(crate) fn file(
        &mut self,
        path: &str,
        section: Option<&str>,
        depth: usize,
    ) -> Result<(), Error> {
        let file = |reason: String| Error::File {
            file: path.to_owned(),
            reason,
        };
        let bytes = (self.read)(path, FILE_BYTES_MAX).map_err(file)?;
        self.bytes += bytes.len();
        self.files += 1;
        if bytes.len() > FILE_BYTES_MAX || self.bytes > TOTAL_BYTES_MAX {
            return Err(Error::Limit(format!(
                "{path}: more than {} MB to read",
                TOTAL_BYTES_MAX >> 20
            )));
        }
        if self.files > INCLUDES_MAX + 1 {
            return Err(Error::Limit(format!(
                "{path}: more than {INCLUDES_MAX} files included"
            )));
        }
        // Old models have a degree sign or a name in Latin-1, always in a comment
        let text = String::from_utf8_lossy(&bytes);
        let mut inside = section.is_none();
        for line in self.logical(path, &text)? {
            let mut words = line.text.split_whitespace();
            let first = words.next().unwrap_or("").to_ascii_lowercase();
            let names: Vec<&str> = words.map(|w| w.trim_matches(['"', '\''])).collect();
            match (first.as_str(), names.as_slice()) {
                (".lib", [name]) => {
                    if section.is_some_and(|s| s.eq_ignore_ascii_case(name)) {
                        inside = true;
                    } else if section.is_none() {
                        // A section of a file that is read whole, or an include without a section
                        if (self.read)(&below(path, name).unwrap_or_default(), FILE_BYTES_MAX)
                            .is_ok()
                        {
                            self.include(path, &line, name, None, depth)?;
                        }
                    }
                }
                (".endl", _) => inside = section.is_none(),
                _ if !inside => {}
                (".lib", [name, section, ..]) => {
                    self.include(path, &line, name, Some(section), depth)?
                }
                (".include" | ".inc", _) => {
                    // The name may have spaces when it is quoted
                    let name = line
                        .text
                        .split_once(char::is_whitespace)
                        .map_or("", |(_, n)| n.trim());
                    self.include(path, &line, name.trim_matches(['"', '\'']), None, depth)?;
                }
                _ => self.lines.push(line),
            }
        }
        Ok(())
    }

    fn include(
        &mut self,
        from: &str,
        line: &Line,
        name: &str,
        section: Option<&str>,
        depth: usize,
    ) -> Result<(), Error> {
        let Some(path) = below(from, name) else {
            self.notes.add(
                &line.place,
                format!("{name:?} is outside of the folder and is not read"),
            );
            return Ok(());
        };
        if depth >= INCLUDE_DEPTH_MAX {
            return Err(Error::Limit(format!(
                "{from}:{}: files include each other deeper than {INCLUDE_DEPTH_MAX} levels",
                line.place.line
            )));
        }
        match self.file(&path, section, depth + 1) {
            Err(Error::File { file, reason }) if file == path => {
                self.notes
                    .add(&line.place, format!("{path} is not read: {reason}"));
                Ok(())
            }
            r => r,
        }
    }

    fn logical(&mut self, path: &str, text: &str) -> Result<Vec<Line>, Error> {
        let file: Rc<str> = path.into();
        let mut out: Vec<Line> = Vec::new();
        let mut remark = String::new();
        for (i, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if let Some(comment) = line.strip_prefix('*') {
                if !remark.is_empty() {
                    remark.push('\n');
                }
                remark.push_str(format!("# {}", comment.trim()).trim_end());
                continue;
            }
            let line = uncommented(line).trim();
            if line.is_empty() {
                remark.clear();
                continue;
            }
            let place = Place {
                file: file.clone(),
                line: i + 1,
            };
            if let Some(more) = line.strip_prefix('+') {
                match out.last_mut() {
                    Some(l) => {
                        l.text.push(' ');
                        l.text.push_str(more);
                        if l.text.len() > LINE_BYTES_MAX {
                            let what = format!(
                                "{path}:{}: a line of more than {} MB",
                                l.place.line,
                                LINE_BYTES_MAX >> 20
                            );
                            return Err(Error::Limit(what));
                        }
                    }
                    None => self
                        .notes
                        .add(&place, "a continuation without a line before it"),
                }
                continue;
            }
            out.push(Line {
                place,
                text: line.to_owned(),
                remark: std::mem::take(&mut remark),
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{below, uncommented};

    #[test]
    fn an_include_stays_below_the_folder() {
        assert_eq!(below("top.lib", "sub/a.lib").as_deref(), Some("sub/a.lib"));
        assert_eq!(below("sub/a.lib", "../b.lib").as_deref(), Some("b.lib"));
        assert_eq!(
            below("sub/a.lib", "x\\y.lib").as_deref(),
            Some("sub/x/y.lib")
        );
        for out in ["../b.lib", "/etc/passwd", "a/../../b", "~/b", "C:\\b", ""] {
            assert_eq!(below("top.lib", out), None, "{out}");
        }
    }

    #[test]
    fn comments_end_a_line() {
        assert_eq!(uncommented("R1 a b 1k ; pull"), "R1 a b 1k ");
        assert_eq!(uncommented("R1 a b 1k $ pull"), "R1 a b 1k ");
        assert_eq!(uncommented("R1 a$b b 1k"), "R1 a$b b 1k");
        assert_eq!(uncommented("B1 a b V=V(a)/2 // half"), "B1 a b V=V(a)/2 ");
    }
}
