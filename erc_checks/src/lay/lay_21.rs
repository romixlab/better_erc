//! `LAY-21` Silk without revision, date code or serial blank

use super::NM_PER_MM;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::layout::{
    BoardData, BoardText, Footprint, Geom, LayerKind, Layout, Pt, Shape, Side,
};
use erc_model::{Board, Provenance, Subject};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay21;

static META: CheckMeta = CheckMeta {
    id: "LAY-21",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Layout,
        Need::Board(BoardData::Silk),
        Need::Board(BoardData::Texts),
        Need::Board(BoardData::Outline),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "serial",
            default: 0.0,
            unit: "",
            doc: "whether a board needs a place for a serial number and its assembly revision",
            choices: &["optional", "required"],
        },
        Param {
            name: "blank",
            default: 40.0,
            unit: "mm²",
            doc: "area from which a rectangle on the silk is a blank to write on",
            choices: &[],
        },
    ],
};

/// The layers a person can read on the made board: silk, bare copper, openings in the mask
const READABLE: [LayerKind; 3] = [LayerKind::Silk, LayerKind::Copper, LayerKind::Mask];

/// KiCad's text variables that print no revision and no date
const SAYS_NOTHING: [&str; 9] = [
    "REFERENCE",
    "VALUE",
    "LAYER",
    "NET_NAME",
    "SHORT_NET_NAME",
    "NET_CLASS",
    "PIN_NAME",
    "FOOTPRINT_NAME",
    "FOOTPRINT_LIBRARY",
];

const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];

/// What the texts of a board say about it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Marks {
    revision: bool,
    date: bool,
    serial: bool,
}

impl Marks {
    fn and(self, other: Marks) -> Marks {
        Marks {
            revision: self.revision || other.revision,
            date: self.date || other.date,
            serial: self.serial || other.serial,
        }
    }
}

/// `text` with the variables `values` knows replaced, and the names of the others
fn expand(text: &str, values: &BTreeMap<&str, &str>) -> (String, Vec<String>) {
    let (mut out, mut unknown) = (String::new(), Vec::new());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("${") {
        out.push_str(before);
        let Some((name, tail)) = after.split_once('}') else {
            rest = after;
            break;
        };
        match values.get(name) {
            Some(value) => out.push_str(value),
            None => unknown.push(name.to_uppercase()),
        }
        rest = tail;
    }
    out.push_str(rest);
    (out, unknown)
}

/// What a text variable without a known value may print: its name says so, else it could be anything
fn variable_marks(name: &str) -> Marks {
    let name = name.split(['(', ':']).next().unwrap_or(name);
    if SAYS_NOTHING.contains(&name) {
        return Marks::default();
    }
    let (revision, date) = (name.contains("REV"), name.contains("DATE"));
    let serial = name.contains("SERIAL");
    if revision || date || serial {
        Marks {
            revision,
            date,
            serial,
        }
    } else {
        Marks {
            revision: true,
            date: true,
            serial: false,
        }
    }
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// Whether a word, in capitals, is a revision: `REV`, `REVB`, `VERSION`, `V1` of `V1.2`, or a board number with
/// its letter (`XY310C`). A `V` after the digits is a voltage (`VIN24V`).
fn revision_word(word: &str) -> bool {
    if matches!(word, "REVISION" | "VERSION" | "VER") {
        return true;
    }
    if let Some(rest) = word.strip_prefix("REV") {
        return rest.len() <= 3;
    }
    if word.strip_prefix('V').is_some_and(all_digits) {
        return true;
    }
    let number = word.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let digits = number.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    number.len() < word.len()
        && digits.len() >= 2
        && all_digits(digits)
        && number.len() == digits.len() + 1
        && !number.ends_with('V')
}

/// The runs of letters and of digits in a text: `07Nov24` is `07`, `Nov`, `24`
fn runs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut last = None;
    for c in text.chars() {
        let kind = (c.is_ascii_alphabetic(), c.is_ascii_digit());
        if kind != (false, false) {
            match out.last_mut() {
                Some(run) if last == Some(kind) => run.push(c),
                _ => out.push(c.to_string()),
            }
        }
        last = Some(kind);
    }
    out
}

/// Whether a run of letters, in capitals, is a month or its first three letters
fn month(run: &str) -> bool {
    MONTHS.iter().any(|m| *m == run || m[..3] == *run)
}

/// Whether a text without spaces is a date in digits: `2026-05-12`, `12.05.26`, `05/26`. A part has the digits of a
/// day, a month or a year, so `10/100/1000` is none.
fn digit_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split(['.', '/', '-']).collect();
    match parts.as_slice() {
        [a, b, c] => {
            [a, b, c]
                .iter()
                .all(|p| all_digits(p) && matches!(p.len(), 1 | 2 | 4))
                && a.len() + b.len() + c.len() >= 4
        }
        [a, b] => {
            text.contains('/')
                && [a, b]
                    .iter()
                    .all(|p| all_digits(p) && matches!(p.len(), 2 | 4))
        }
        [year] => matches!(year.len(), 4 | 8) && all_digits(year) && year.starts_with("20"),
        _ => false,
    }
}

/// What a text says, `revision` being the one in the schematic's title block. A revision of one letter or digit
/// counts after another word (`Widget B`).
fn text_marks(text: &str, revision: Option<&str>) -> Marks {
    let text = text.to_uppercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let runs = runs(&text);
    let dated = runs.windows(2).any(|pair| {
        (month(&pair[0]) && all_digits(&pair[1])) || (all_digits(&pair[0]) && month(&pair[1]))
    });
    let stated = revision
        .map(str::to_uppercase)
        .is_some_and(|r| match words.as_slice() {
            [.., before, last] if r.len() == 1 => before.len() > 1 && *last == r,
            _ => r.len() > 1 && text.contains(&r),
        });
    Marks {
        revision: stated || words.iter().any(|w| revision_word(w)),
        date: dated
            || words
                .iter()
                .any(|w| matches!(*w, "DATE" | "WEEK" | "YYWW" | "WWYY"))
            || text.split_whitespace().any(digit_date),
        serial: text.contains("S/N") || words.iter().any(|w| matches!(*w, "SN" | "SER" | "SERIAL")),
    }
}

/// The silk rectangles that are drawn as an area or as four lines, by two corners: an exchange file has no others
fn drawn_boxes<'l>(shapes: impl Iterator<Item = &'l Shape>) -> Vec<[Pt; 2]> {
    let mut out = Vec::new();
    // The level lines by their side and ends, with their heights, and the upright ones
    let mut level: BTreeMap<(bool, i64, i64), BTreeSet<i64>> = BTreeMap::new();
    let mut upright: BTreeSet<(bool, i64, i64, i64)> = BTreeSet::new();
    for shape in shapes.filter(|s| s.layer.kind() == LayerKind::Silk) {
        let is_back = shape.layer.side() == Some(Side::Back);
        match &shape.geom {
            Geom::Line(a, b) if a.y == b.y && a.x != b.x => {
                let ends = (is_back, a.x.min(b.x), a.x.max(b.x));
                level.entry(ends).or_default().insert(a.y);
            }
            Geom::Line(a, b) if a.x == b.x => {
                upright.insert((is_back, a.x, a.y.min(b.y), a.y.max(b.y)));
            }
            Geom::Poly(corners) => {
                let corners: BTreeSet<(i64, i64)> = corners.iter().map(|p| (p.x, p.y)).collect();
                let (Some(low), Some(high)) = (corners.first(), corners.last()) else {
                    continue;
                };
                let all = [*low, (low.0, high.1), (high.0, low.1), *high];
                if corners.len() == 4 && corners == BTreeSet::from(all) {
                    out.push([Pt::new(low.0, low.1), Pt::new(high.0, high.1)]);
                }
            }
            _ => {}
        }
    }
    for ((is_back, left, right), heights) in &level {
        for (i, top) in heights.iter().enumerate() {
            let closed = heights.iter().skip(i + 1).filter(|bottom| {
                let has = |x: i64| upright.contains(&(*is_back, x, *top, **bottom));
                has(*left) && has(*right)
            });
            out.extend(closed.map(|bottom| [Pt::new(*left, *top), Pt::new(*right, *bottom)]));
        }
    }
    out
}

/// The marks of the board's own texts and rectangles a person can read. A designator says nothing.
fn board_marks(b: &Board, layout: &Layout, blank: f64) -> Marks {
    let mut values: BTreeMap<&str, &str> = b
        .settings
        .text_vars
        .iter()
        .filter_map(|v| Some((v.key.as_str(), v.value.get()?.as_str())))
        .collect();
    values.extend(
        layout
            .setup
            .iter()
            .filter_map(|(k, v)| Some((k.strip_prefix("property.")?, v.as_str()))),
    );
    let revision = b
        .sheets
        .first()
        .and_then(|s| s.rev.as_deref())
        .map(str::trim)
        .filter(|r| !r.is_empty());
    let read = |text: &BoardText, f: Option<&Footprint>| {
        if text.hidden
            || !READABLE.contains(&text.layer.kind())
            || f.is_some_and(|f| text.text == f.reference)
        {
            return Marks::default();
        }
        let (shown, unknown) = expand(&text.text, &values);
        unknown
            .iter()
            .map(|name| variable_marks(name))
            .fold(text_marks(&shown, revision), Marks::and)
    };
    let is_large = |a: Pt, b: Pt| {
        let (w, h) = ((a.x - b.x).abs() as f64, (a.y - b.y).abs() as f64);
        w * h / NM_PER_MM.powi(2) >= blank
    };
    let boxed = |s: &Shape| match &s.geom {
        Geom::Rect(a, b) => s.layer.kind() == LayerKind::Silk && is_large(*a, *b),
        _ => false,
    };
    // The outline of a part stands around its pads, and nobody writes there
    let is_free = |low: Pt, high: Pt| {
        let inside = |p: Pt| low.x <= p.x && p.x <= high.x && low.y <= p.y && p.y <= high.y;
        !layout.pads.iter().any(|p| inside(p.at))
    };
    // A footprint without pads is a label; the texts of a part name the part (`BC847B`), not the board
    let labels: Vec<&Footprint> = layout
        .footprints
        .iter()
        .filter(|f| f.pads.is_empty())
        .collect();
    let shapes = || {
        let of_labels = labels.iter().flat_map(|f| &f.graphics);
        layout.graphics.iter().chain(of_labels)
    };
    let drawn = Marks {
        serial: shapes().any(boxed)
            || drawn_boxes(shapes())
                .iter()
                .any(|[low, high]| is_large(*low, *high) && is_free(*low, *high)),
        ..Marks::default()
    };
    let own = layout.texts.iter().map(|t| read(t, None));
    let placed = labels
        .iter()
        .flat_map(|f| f.texts.iter().map(move |t| (t, *f)))
        .map(|(t, f)| read(t, Some(f)));
    own.chain(placed).fold(drawn, Marks::and)
}

impl Check for Lay21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A board with an outline and parts whose silk, copper and mask texts give no revision or no date, and, where
    /// the project requires a serial number, no field or blank for it. A text variable without a known value may
    /// hold any of them, so it counts as the revision and the date.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let started =
            layout.outline().next().is_some() && layout.footprints.iter().any(|f| f.part.is_some());
        if !started {
            return Vec::new();
        }
        let marks = board_marks(b, layout, cx.param(&META, "blank"));
        let serial = cx.choice(&META, "serial");
        let mut missing = Vec::new();
        if !marks.revision {
            missing.push("no revision");
        }
        if !marks.date {
            missing.push("no date code");
        }
        if serial == "required" && !marks.serial {
            missing.push("no place for a serial number");
        }
        if missing.is_empty() {
            return Vec::new();
        }
        vec![
            cx.finding(&META)
                .subject(Subject::Board(cx.board_id))
                .message(format!(
                    "the board's texts on silk, copper and mask have {}",
                    and_list(&missing)
                ))
                .fact(
                    "missing",
                    and_list(&missing),
                    Provenance::Board {
                        file: layout.file.clone(),
                    },
                )
                .fact("serial", serial, cx.param_source(&META, "serial"))
                .fix(
                    "print the board's name and revision from text variables (${REVISION}, ${ISSUE_DATE}), a date \
                     code, and a blank rectangle for the serial number and assembly revision",
                )
                .build(),
        ]
    }
}

inventory::submit!(Registered(&Lay21));

#[cfg(test)]
mod tests {
    use super::{Marks, drawn_boxes, expand, text_marks, variable_marks};
    use crate::testing::{fingerprints, fingerprints_with, with_project};
    use erc_model::layout::{Geom, Layer, LayerRole, Shape, Side};
    use erc_model::pt_mm;
    use std::collections::BTreeMap;

    fn marks(revision: bool, date: bool, serial: bool) -> Marks {
        Marks {
            revision,
            date,
            serial,
        }
    }

    // The board's name on the silk; its revision and date on the fab layer and in a hidden text only.
    #[test]
    fn a_board_with_only_its_name() {
        let found = fingerprints(&super::Lay21, "lay-21_no_revision");
        assert_eq!(found, ["LAY-21:board lay-21_no_revision"], "{found:?}");
    }

    // The revision as a text variable on the silk, the date in the mask; an empty rectangle for the serial number.
    #[test]
    fn a_board_with_all_marks() {
        const SCHEMATIC: &str = "lay-21_revision_shown";
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-21.serial", "required").unwrap();
        let found = fingerprints_with(&super::Lay21, SCHEMATIC, &opts);
        assert!(found.is_empty(), "{found:?}");
        opts.config.set_text("LAY-21.blank", "500").unwrap();
        let found = fingerprints_with(&super::Lay21, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-21:board lay-21_revision_shown"], "{found:?}");
    }

    // An exchange file draws a rectangle as four lines, or as an area where it is filled
    #[test]
    fn rectangles_of_lines_and_areas() {
        let on = |side: Side, geom: Geom| Shape {
            layer: Layer::new("silk", LayerRole::Silk(side)),
            geom,
            width: 100_000,
            filled: false,
        };
        let corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 5.0), (0.0, 5.0)].map(|(x, y)| pt_mm(x, y));
        let line = |i: usize| Geom::Line(corners[i], corners[(i + 1) % 4]);
        let mut lines: Vec<Shape> = (0..4).map(|i| on(Side::Front, line(i))).collect();
        let wanted = vec![[corners[0], corners[2]]];
        assert_eq!(drawn_boxes(lines.iter()), wanted);
        lines[3] = on(Side::Back, line(3));
        assert!(drawn_boxes(lines.iter()).is_empty(), "a side is missing");

        let area = on(Side::Front, Geom::Poly(corners.to_vec()));
        assert_eq!(drawn_boxes([&area].into_iter()), wanted);
        let mut slanted = corners.to_vec();
        slanted[0] = pt_mm(1.0, 0.0);
        let area = on(Side::Front, Geom::Poly(slanted));
        assert!(drawn_boxes([&area].into_iter()).is_empty());
    }

    #[test]
    fn what_texts_say() {
        for text in [
            "Rev B",
            "REV1.2",
            "Widget v2",
            "XY310C",
            "XY210C_4",
            "ver. 3",
        ] {
            assert_eq!(text_marks(text, None), marks(true, false, false), "{text}");
        }
        for text in [
            "Aug 2026",
            "07Nov24",
            "2026-05-12",
            "12.05.26",
            "05/26",
            "(c) 2026",
        ] {
            assert_eq!(text_marks(text, None), marks(false, true, false), "{text}");
        }
        for text in ["SN", "S/N:", "Serial"] {
            assert_eq!(text_marks(text, None), marks(false, false, true), "{text}");
        }
        for text in [
            "+3V3",
            "GND",
            "CR2032",
            "1 2 3",
            "A11",
            "IO0A",
            "Reverse",
            "+1.8 V",
            "VIN24V",
            "10/100",
            "10/100/1000",
        ] {
            assert_eq!(text_marks(text, None), Marks::default(), "{text}");
        }
        assert!(text_marks("Widget B", Some("B")).revision);
        assert!(!text_marks("B", Some("B")).revision);
    }

    #[test]
    fn variables() {
        let values = BTreeMap::from([("BOARD", "XY310C")]);
        let (text, unknown) = expand("${BOARD} ${REVISION}", &values);
        assert_eq!(
            (text.as_str(), unknown),
            ("XY310C ", vec!["REVISION".to_owned()])
        );
        assert_eq!(variable_marks("REVISION"), marks(true, false, false));
        assert_eq!(variable_marks("ISSUE_DATE"), marks(false, true, false));
        assert_eq!(variable_marks("NET_NAME(1)"), Marks::default());
        assert_eq!(variable_marks("TITLE"), marks(true, true, false));
    }
}
