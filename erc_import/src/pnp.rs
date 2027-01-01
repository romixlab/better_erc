//! Pick-and-place (component position) files as KiCad, Altium and Allegro write them, read into a board with
//! a layout and its parts, without nets: one footprint and part per row with reference, position, rotation, side, value
//! and package, and the other columns as fields. It has no schematic and no pads; it is the placement source of the PnP compare
//! ([`erc_model::placecmp`]) and of the test-point checks.
//!
//! The header row is the first row naming at least five of the known columns (`Ref`/`RefDes`/`Designator`,
//! `PosX`/`Center-X`/`Center-X(mm)`/`Mid X`, the Y twins, `Rot`/`Rotation`, `Side`/`Layer`/`TB`); the separator is the
//! one of `,`, tab and `;` the file uses most. KiCad's own format (`.pos`) has columns of text instead: its header is a
//! comment (`# Ref Val Package PosX PosY Rot Side`), and blanks separate the cells. Lines before the header (Altium's and
//! Allegro's file information) are not kept. Positions are millimetres unless the header or else a statement of the unit in
//! the file information (`Units used: mil`) says mil or inch, and are kept as the file writes them (most PnP files count y upwards, a board file downwards).

use crate::notes::Notes;
use crate::{file_name, text};
use erc_model::layout::{Footprint, FootprintAttrs, Nm, Pt, Side};
use erc_model::*;

/// The pick-and-place importer
pub struct PnpImporter;

const DESIGNATOR: &[&str] = &["Ref", "RefDes", "Designator"];
const X: &[&str] = &["PosX", "Center-X", "Center-X(mm)", "Center-X(mil)", "Mid X"];
const Y: &[&str] = &["PosY", "Center-Y", "Center-Y(mm)", "Center-Y(mil)", "Mid Y"];
const ROTATION: &[&str] = &["Rot", "Rotation"];
const SIDE: &[&str] = &["Side", "Layer", "TB"];
const VALUE: &[&str] = &["Val", "Value", "Comment"];
const PACKAGE: &[&str] = &["Package", "Footprint"];

/// Designator, X, Y, rotation, side
const MINIMUM_COLUMNS: usize = 5;

fn known(column: &str) -> bool {
    [DESIGNATOR, X, Y, ROTATION, SIDE]
        .iter()
        .any(|names| names.contains(&column))
}

/// The separator the file uses most
fn separator(text: &str) -> u8 {
    let count = |c: char| text.chars().filter(|x| *x == c).count();
    let mut counts = [(count(','), b','), (count('\t'), b'\t'), (count(';'), b';')];
    counts.sort_by_key(|c| c.0);
    counts[2].1
}

/// The columns of KiCad's own format, which it always writes in this order
const KICAD_COLUMNS: [&str; 7] = ["Ref", "Val", "Package", "PosX", "PosY", "Rot", "Side"];

/// The rows of a file in KiCad's own format, its header without the comment sign, or `None` for another format. An empty
/// reference, value or package leaves its column blank, so a row of fewer cells is cut where the header's columns start.
fn kicad_rows(text: &str) -> Option<Vec<Vec<String>>> {
    let is_header = |line: &&str| {
        line.strip_prefix('#')
            .is_some_and(|l| l.split_whitespace().eq(KICAD_COLUMNS))
    };
    let header = text.lines().find(is_header)?;
    // KiCad pads the cells by characters, and the header is ASCII
    let (value, package) = (header.find("Val")?, header.find("Package")?);
    let row = |line: &str| -> Vec<String> {
        if is_header(&line) {
            return KICAD_COLUMNS.map(String::from).to_vec();
        }
        let cells =
            |part: &str| -> Vec<String> { part.split_whitespace().map(String::from).collect() };
        let all = cells(line);
        if line.starts_with('#') || all.len() == KICAD_COLUMNS.len() {
            return all;
        }
        let part = |from: usize, to: usize| -> String {
            line.chars().skip(from).take(to - from).collect()
        };
        let mut row = vec![
            part(0, value).trim().to_owned(),
            part(value, package).trim().to_owned(),
        ];
        let mut rest = cells(&line.chars().skip(package).collect::<String>());
        if row.len() + rest.len() < KICAD_COLUMNS.len() {
            rest.insert(0, String::new());
        }
        row.extend(rest);
        row
    };
    let ends = |line: &&str| line.trim() != "## End";
    Some(text.lines().take_while(ends).map(row).collect())
}

fn rows(text: &str) -> Vec<Vec<String>> {
    if let Some(rows) = kicad_rows(text) {
        return rows;
    }
    csv::ReaderBuilder::new()
        .delimiter(separator(text))
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes())
        .into_records()
        .map_while(Result::ok)
        .map(|r| r.iter().map(|c| c.trim().to_string()).collect())
        .collect()
}

/// The index of the header row
fn header(rows: &[Vec<String>]) -> Option<usize> {
    rows.iter()
        .position(|r| r.iter().filter(|c| known(c)).count() >= MINIMUM_COLUMNS)
}

const NM_PER_MM: f64 = 1_000_000.0;
const NM_PER_MIL: f64 = 25_400.0;
const NM_PER_INCH: f64 = 25_400_000.0;

/// Nanometres in the unit that a word names
fn unit(word: &str) -> Option<f64> {
    match word {
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => Some(NM_PER_MM),
        "mil" | "mils" | "thou" => Some(NM_PER_MIL),
        "inch" | "inches" => Some(NM_PER_INCH),
        _ => None,
    }
}

/// How the file information begins a statement of the unit (Allegro writes `Unites:  mm`), and what may stand before the
/// unit itself
const UNIT_WORDS: [&str; 4] = ["unit", "units", "unites", "uunits"];
const UNIT_FILLERS: [&str; 4] = ["used", "is", "are", "in"];

/// The unit that a line of the file information states. An inch elsewhere in it, such as in the name of a project, is none.
fn stated_unit(line: &str) -> Option<f64> {
    let line = line.to_ascii_lowercase();
    let mut words = line
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .skip_while(|w| !UNIT_WORDS.contains(w))
        .skip(1)
        .skip_while(|w| UNIT_FILLERS.contains(w));
    unit(words.next()?)
}

/// Nanometres in the unit of the positions: what the header of their column says, else the file information, else
/// millimetres
fn nm_per_unit(column: &str, info: &[Vec<String>]) -> f64 {
    let in_header = column
        .split_once('(')
        .and_then(|(_, u)| unit(u.trim_end_matches(')')));
    in_header
        .or_else(|| info.iter().find_map(|row| stated_unit(&row.join(" "))))
        .unwrap_or(NM_PER_MM)
}

impl Importer for PnpImporter {
    fn name(&self) -> &'static str {
        "pnp"
    }

    fn sniff(&self, src: &Source) -> Confidence {
        let lower = src.main.to_ascii_lowercase();
        if ![".csv", ".txt", ".pos"].iter().any(|e| lower.ends_with(e)) {
            return Confidence::No;
        }
        match src.files.read(&src.main) {
            Some(b) if header(&rows(&text::decode(&b))).is_some() => Confidence::Yes,
            Some(_) if lower.ends_with(".csv") => Confidence::Maybe,
            _ => Confidence::No,
        }
    }

    fn is_board_only(&self) -> bool {
        true
    }

    fn import(&self, src: &Source, _opts: &ImportOptions) -> Result<Imported, ImportError> {
        let file = src.main.as_str();
        let text = text::read(src, file)?;
        let rows = rows(&text);
        let invalid = |message: String| ImportError::Invalid {
            file: file.to_string(),
            message,
        };
        let h = header(&rows).ok_or_else(|| {
            invalid(format!(
                "no header row with {MINIMUM_COLUMNS} of the columns designator, X, Y, rotation and side"
            ))
        })?;
        let head = &rows[h];
        let col = |names: &[&str]| head.iter().position(|c| names.contains(&c.as_str()));
        let need = |names: &[&str], what: &str| {
            col(names).ok_or_else(|| invalid(format!("no {what} column")))
        };
        let (ci, cx, cy, cr, cs) = (
            need(DESIGNATOR, "designator")?,
            need(X, "X position")?,
            need(Y, "Y position")?,
            need(ROTATION, "rotation")?,
            need(SIDE, "side")?,
        );
        let (cv, cp) = (col(VALUE), col(PACKAGE));
        let mut notes = Notes::default();
        if h > 0 {
            notes.ignored(
                file,
                "",
                format!("{h} lines of file information before the header are not kept"),
            );
        }
        let per = nm_per_unit(&head[cx], &rows[..h]);
        let src_fact = Provenance::Placement { file: file.into() };
        let mut layout = Layout {
            file: file.to_string(),
            states: Stated::of(&[BoardData::Positions]),
            ..Layout::default()
        };
        for (i, row) in rows.iter().enumerate().skip(h + 1) {
            let line = format!("row {}", i + 1);
            if row.iter().all(String::is_empty) {
                continue;
            }
            let cell = |c: usize| row.get(c).map(String::as_str).unwrap_or("");
            let reference = cell(ci);
            if reference.is_empty() {
                notes.invalid(file, &line, "no designator; row not read");
                continue;
            }
            let at = format!("{line} {reference}");
            let coord = |c: usize| length(cell(c), per);
            let (Some(x), Some(y)) = (coord(cx), coord(cy)) else {
                notes.invalid(
                    file,
                    &at,
                    format!("position `{}`, `{}`; row not read", cell(cx), cell(cy)),
                );
                continue;
            };
            let Ok(rotation) = cell(cr).parse::<f64>() else {
                notes.invalid(file, &at, format!("rotation `{}`; row not read", cell(cr)));
                continue;
            };
            let side = match cell(cs).to_ascii_lowercase().as_str() {
                "top" | "toplayer" | "t" | "front" => Side::Front,
                "bottom" | "bottomlayer" | "b" | "back" => Side::Back,
                s => {
                    notes.invalid(file, &at, format!("board side `{s}`; row not read"));
                    continue;
                }
            };
            let mut fields = Vec::new();
            for (c, name) in head.iter().enumerate() {
                let used = [Some(ci), Some(cx), Some(cy), Some(cr), Some(cs), cv, cp];
                if name.is_empty() || used.contains(&Some(c)) || cell(c).is_empty() {
                    continue;
                }
                fields.push(Field::new(
                    name.clone(),
                    Fact::new(cell(c).to_string(), src_fact.clone()),
                ));
            }
            if row.len() > head.len() && row[head.len()..].iter().any(|c| !c.is_empty()) {
                notes.invalid(file, &at, "cells beyond the header's columns are not kept");
            }
            layout.footprints.push(Footprint {
                reference: reference.to_string(),
                part: None,
                schematic_path: None,
                lib_id: cp.map(cell).unwrap_or("").to_string(),
                value: cv.map(cell).unwrap_or("").to_string(),
                side,
                at: Pt { x, y },
                rotation,
                attrs: FootprintAttrs::default(),
                fields,
                pads: Vec::new(),
                graphics: Vec::new(),
                texts: Vec::new(),
                net_tie_pad_groups: Vec::new(),
                models: Vec::new(),
                settings: Default::default(),
                zones: Vec::new(),
            });
        }
        let name = file_name(file);
        let board = crate::board_parts::board(
            name.rsplit_once('.').map_or(name, |(s, _)| s),
            "pnp",
            layout,
            &src_fact,
            &mut notes,
        );
        Ok(Imported {
            design: Design::single(board),
            notes: notes.into_vec(),
        })
    }
}

/// A coordinate in the file's unit (a `mm` or `mil` suffix allowed), in nanometres: exact for millimetres
fn length(text: &str, nm_per_unit: f64) -> Option<i64> {
    let (t, per) = if let Some(t) = text.strip_suffix("mm") {
        (t, NM_PER_MM)
    } else if let Some(t) = text.strip_suffix("mil") {
        (t, NM_PER_MIL)
    } else {
        (text, nm_per_unit)
    };
    let t = t.trim();
    if per == NM_PER_MM
        && let Some(nm) = Nm::parse(t.strip_prefix('+').unwrap_or(t))
    {
        return Some(nm);
    }
    let v: f64 = t.parse().ok()?;
    v.is_finite()
        .then(|| (v * per).round())
        .filter(|n| n.abs() < 9.0e15)
        .map(|n| n as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::MemFiles;

    fn read(name: &str, text: &str) -> Imported {
        let files = MemFiles::default().with(name, text);
        let source = Source::new(name, &files);
        assert_eq!(PnpImporter.sniff(&source), Confidence::Yes);
        PnpImporter
            .import(&source, &ImportOptions::default())
            .unwrap()
    }

    fn placed(read: &Imported) -> Vec<(&str, &str, &str, Pt, f64, Side)> {
        let layout = read.design.boards[0].layout.as_ref().unwrap();
        layout
            .footprints
            .iter()
            .map(|f| {
                let texts = (f.reference.as_str(), f.value.as_str(), f.lib_id.as_str());
                (texts.0, texts.1, texts.2, f.at, f.rotation, f.side)
            })
            .collect()
    }

    const fn at(x: i64, y: i64) -> Pt {
        Pt { x, y }
    }

    /// As kicad-cli 10 writes it: an empty package and an empty value leave their columns blank, a part without a
    /// reference is not read
    #[test]
    fn kicad_own_format() {
        let text = "### Footprint positions - created on 2027-01-01T13:06:50 ###
### Printed by KiCad version 10.0.9
## Unit = mm, Angle = deg.
## Side : All
# Ref     Val         Package                PosX       PosY       Rot  Side
          x           A                   30.0000   -10.0000   90.0000  bottom
R1        10k         R_0603              40.0000   -10.0000   90.0000  bottom
U1                    SOT_23              10.0000   -10.0000    0.0000  top
U2        4.7_uF_16V                      20.0000   -10.0000    0.0000  top
## End
";
        let found = read("b.pos", text);
        assert_eq!(
            placed(&found),
            [
                (
                    "R1",
                    "10k",
                    "R_0603",
                    at(40_000_000, -10_000_000),
                    90.0,
                    Side::Back
                ),
                (
                    "U1",
                    "",
                    "SOT_23",
                    at(10_000_000, -10_000_000),
                    0.0,
                    Side::Front
                ),
                (
                    "U2",
                    "4.7_uF_16V",
                    "",
                    at(20_000_000, -10_000_000),
                    0.0,
                    Side::Front
                ),
            ]
        );
        assert!(
            found
                .notes
                .iter()
                .any(|n| n.message.contains("no designator")),
            "{:?}",
            found.notes
        );
    }

    #[test]
    fn kicad_own_format_in_inches() {
        let text = "## Unit = inches, Angle = deg.
## Side : top
# Ref     Val       Package             PosX       PosY       Rot  Side
U1        IC8       SOIC-8            5.0000    -1.0000    0.0000  top
## End
";
        let found = read("b.pos", text);
        assert_eq!(placed(&found)[0].3, at(127_000_000, -25_400_000));
    }

    /// The header's unit counts before that of the file information, and there only a statement of the unit
    #[test]
    fn the_unit_is_what_the_file_states() {
        let x = |info: &str, unit: &str| {
            let text = format!(
                "{info}\nDesignator,Center-X{unit},Center-Y{unit},Layer,Rotation\nR1,10,0,T,0\n"
            );
            placed(&read("a.csv", &text))[0].3.x
        };
        let (mm, mil, inch) = (10_000_000, 254_000, 254_000_000);
        assert_eq!(x("Project: 7 inch display", "(mm)"), mm);
        assert_eq!(x("Units used: mil", "(mm)"), mm);
        assert_eq!(x("Units used: mm", "(mil)"), mil);
        assert_eq!(x("Project: 7 inch display", ""), mm);
        assert_eq!(x("A military unit", ""), mm);
        assert_eq!(x("Units used: mil", ""), mil);
        assert_eq!(x("UUNITS = MILS", ""), mil);
        assert_eq!(x("Unites:  mm", ""), mm);
        assert_eq!(x("Units: inch", ""), inch);
    }

    #[test]
    fn middle_and_side_columns_of_other_files() {
        let text = "Designator,Mid X,Mid Y,Layer,Rotation\nR1,1.5mm,2mm,T,90\n";
        assert_eq!(
            placed(&read("a.csv", text))[0],
            ("R1", "", "", at(1_500_000, 2_000_000), 90.0, Side::Front)
        );
        let text = "Designator\tMid X\tMid Y\tTB\tRotation\nR1\t100mil\t0mil\tB\t0\n";
        assert_eq!(
            placed(&read("a.txt", text))[0],
            ("R1", "", "", at(2_540_000, 0), 0.0, Side::Back)
        );
    }
}
