//! The two kinds of text file an ODB++ job is made of: structured text (`NAME=value` and `LAYER { ... }`) and line
//! records (`P 1.5 2 0 P 0 0;0=1`), with their units and attributes.
//!
//! Every point and length leaves this module in nm and in the frame of the board model: x to the right, y down.
//! ODB++ has y up, so [`Units::point`] turns it over, once and for all files. What is clockwise to the eye stays so.

use erc_model::layout::Pt;
use std::collections::BTreeMap;

/// The farthest a board may reach from its origin, and the largest size, nm: 2 m, inside the 32 bits of a fill
const REACH_NM: f64 = 2e9;

/// The unit of a file. Places are in mm or inch, the sizes of symbols in µm or mil.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Units {
    Inch,
    Mm,
}

impl Units {
    /// `MM`, `INCH`, or the letter that some tools and version 7 write
    pub fn parse(word: &str) -> Option<Units> {
        match word.trim().to_ascii_uppercase().as_str() {
            "MM" | "M" => Some(Units::Mm),
            "INCH" | "IN" | "I" => Some(Units::Inch),
            _ => None,
        }
    }

    /// nm in one inch or mm
    fn place_nm(self) -> f64 {
        match self {
            Units::Inch => 25.4e6,
            Units::Mm => 1e6,
        }
    }

    /// A place or a length along one axis, nm; `None` for what is no number or off any board
    pub fn length(self, word: &str) -> Option<i64> {
        nm(word, self.place_nm())
    }

    /// The size of a symbol, nm
    pub fn size(self, word: &str) -> Option<i64> {
        nm(word, self.place_nm() / 1e3)
    }

    /// A point of the board, with y down
    pub fn point(self, x: &str, y: &str) -> Option<Pt> {
        Some(Pt::new(self.length(x)?, -self.length(y)?))
    }
}

fn nm(word: &str, unit: f64) -> Option<i64> {
    let value = word.parse::<f64>().ok()? * unit;
    (value.abs() <= REACH_NM).then(|| value.round() as i64)
}

/// A number as it stands, when it is finite
pub(super) fn number(word: &str) -> Option<f64> {
    word.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// The values of a structured text, or of one array in it. Names are compared without their case.
#[derive(Debug, Default)]
pub(super) struct Fields(Vec<(String, String)>);

impl Fields {
    /// The first value of this name, when it is not empty
    pub fn get(&self, name: &str) -> Option<&str> {
        let of_name = |(n, v): &&(String, String)| n.eq_ignore_ascii_case(name) && !v.is_empty();
        self.0.iter().find(of_name).map(|(_, v)| v.as_str())
    }

    pub fn units(&self) -> Option<Units> {
        self.get("UNITS").and_then(Units::parse)
    }

    fn add(&mut self, line: &str) {
        if let Some((name, value)) = line.split_once('=') {
            self.0
                .push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
}

/// A structured text: its own values, and its arrays by name
#[derive(Debug, Default)]
pub(super) struct Structured {
    pub fields: Fields,
    pub arrays: Vec<(String, Fields)>,
}

impl Structured {
    /// The brace of an array may stand on the line after its name
    pub fn parse(text: &str) -> Structured {
        let mut out = Structured::default();
        let mut named = "";
        let mut open: Option<Fields> = None;
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (opens, line) = match line.strip_suffix('{') {
                Some(name) => (true, name.trim()),
                None => (false, line),
            };
            if opens {
                let name = if line.is_empty() { named } else { line };
                // An array that is never closed ends where the next one begins
                if let Some(before) = open.replace(Fields::default()) {
                    out.arrays.push((named.to_owned(), before));
                }
                named = name;
            } else if line == "}" {
                if let Some(array) = open.take() {
                    out.arrays.push((named.to_owned(), array));
                }
            } else if let Some(array) = &mut open {
                array.add(line);
            } else if line.contains('=') {
                out.fields.add(line);
            } else {
                named = line;
            }
        }
        if let Some(array) = open {
            out.arrays.push((named.to_owned(), array));
        }
        out
    }

    /// The arrays of this name, in order
    pub fn arrays<'s>(&'s self, name: &'s str) -> impl Iterator<Item = &'s Fields> {
        let of_name = move |(n, _): &&(String, Fields)| n.eq_ignore_ascii_case(name);
        self.arrays.iter().filter(of_name).map(|(_, fields)| fields)
    }
}

/// The attribute names and texts that the records of one file refer to by number
#[derive(Debug, Default)]
pub(super) struct Attributes {
    names: BTreeMap<u32, String>,
    texts: BTreeMap<u32, String>,
}

impl Attributes {
    /// Takes a line `@0 .smd` or `&0 a text`; whether it was one. Version 7 files may have them behind a `#`.
    pub fn take(&mut self, line: &str) -> bool {
        let line = line
            .strip_prefix('#')
            .filter(|l| l.starts_with(['@', '&']))
            .unwrap_or(line);
        let table = match line.as_bytes().first() {
            Some(b'@') => &mut self.names,
            Some(b'&') => &mut self.texts,
            _ => return false,
        };
        let (number, text) = line[1..]
            .split_once(char::is_whitespace)
            .unwrap_or((&line[1..], ""));
        if let Ok(number) = number.parse() {
            table.insert(number, text.trim().to_owned());
        }
        true
    }

    /// The attributes of a record, from what stands behind its first `;`: the name, and the value where it has one
    pub fn of<'a>(&'a self, list: &'a str) -> impl Iterator<Item = (&'a str, Option<&'a str>)> {
        let own = list.split(';').next().unwrap_or_default();
        own.split(',').filter_map(|attribute| {
            let (number, value) = match attribute.trim().split_once('=') {
                Some((number, value)) => (number, Some(value.trim())),
                None => (attribute.trim(), None),
            };
            let name = self.names.get(&number.trim().parse().ok()?)?;
            Some((name.as_str(), value))
        })
    }

    /// A value that is the number of a text
    pub fn text(&self, value: Option<&str>) -> Option<&str> {
        self.numbered(value?.parse().ok()?)
    }

    /// A text by its number; `None` for an empty one
    pub fn numbered(&self, number: u32) -> Option<&str> {
        let text = self.texts.get(&number).map(String::as_str);
        text.filter(|t| !t.is_empty())
    }
}

/// A record without its attributes, and the attributes
pub(super) fn split_attributes(line: &str) -> (&str, &str) {
    line.split_once(';').unwrap_or((line, ""))
}

/// The text between the first and the last quote, with what stands before and behind
pub(super) fn quoted(line: &str) -> Option<(&str, &str, &str)> {
    let (first, last) = (line.find('\'')?, line.rfind('\'')?);
    (first < last).then(|| (&line[..first], &line[first + 1..last], &line[last + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    // An inch is 25.4 mm and a mil 25.4 µm, and y points up in the file
    #[test]
    fn units_and_the_direction_of_y() {
        assert_eq!(
            Units::Mm.point("1.5", "-2"),
            Some(Pt::new(1_500_000, 2_000_000))
        );
        assert_eq!(
            Units::Inch.point("1", "0.001"),
            Some(Pt::new(25_400_000, -25_400))
        );
        assert_eq!(Units::Mm.size("300.0"), Some(300_000));
        assert_eq!(Units::Inch.size("10"), Some(254_000));
        for no_length in ["", "x", "nan", "inf", "1e30", "-3000"] {
            assert_eq!(Units::Mm.length(no_length), None, "{no_length}");
        }
        for (word, units) in [
            ("MM", Some(Units::Mm)),
            ("I", Some(Units::Inch)),
            ("inch", Some(Units::Inch)),
            ("MIL", None),
        ] {
            assert_eq!(Units::parse(word), units, "{word}");
        }
    }

    #[test]
    fn arrays_with_the_brace_on_either_line() {
        let text = "UNITS=MM\n# a comment\nSTEP {\n  COL=1\n  NAME=PCB\n}\nLAYER\n{\n NAME = TOP\n ROW=\n}\nLAYER {\nNAME=cut";
        let read = Structured::parse(text);
        assert_eq!(read.fields.units(), Some(Units::Mm));
        let names =
            |array| -> Vec<Option<&str>> { read.arrays(array).map(|f| f.get("name")).collect() };
        assert_eq!(names("step"), [Some("PCB")]);
        assert_eq!(names("LAYER"), [Some("TOP"), Some("cut")]);
        assert_eq!(read.arrays("LAYER").next().unwrap().get("ROW"), None);
    }

    #[test]
    fn attributes_by_their_numbers() {
        let mut table = Attributes::default();
        for line in [
            "@0 .pad_usage",
            "#@1 .smd",
            "@2 .string",
            "&0 X1 or so",
            "&1 ",
        ] {
            assert!(table.take(line), "{line}");
        }
        assert!(!table.take("# a comment") && !table.take("P 0 0 0 P 0 0"));
        let list: Vec<_> = table.of("0=1,1,2=0,9=3;ID=12").collect();
        assert_eq!(
            list,
            [
                (".pad_usage", Some("1")),
                (".smd", None),
                (".string", Some("0"))
            ]
        );
        assert_eq!(table.text(Some("0")), Some("X1 or so"));
        assert_eq!((table.text(Some("1")), table.text(Some("7"))), (None, None));
        assert_eq!(table.of(";;ID=5").count(), 0);
        assert_eq!(split_attributes("P 1 2;0=1;ID=3"), ("P 1 2", "0=1;ID=3"));
    }

    #[test]
    fn quotes_inside_a_text_stay() {
        assert_eq!(quoted("T 'it's 5' v1"), Some(("T ", "it's 5", " v1")));
        assert_eq!(quoted("T 'open"), None);
    }
}
