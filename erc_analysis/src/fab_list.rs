//! The lists an assembler gets: a BOM and a placement (pick-and-place) file, read from the separated text every ECAD
//! tool writes (comma, semicolon or tab). Only what both can be held against is kept: designators, side, value, and
//! whether a row says its parts are not fitted. Positions are `erc_import`'s placement importer's.

use erc_model::layout::Side;

/// What a list is for, by the columns it has
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ListKind {
    Bom,
    Placement,
}

/// One row: the parts of a BOM line, or one placed part
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRow {
    /// As the row lists them, ranges written out (`R1-R4`)
    pub designators: Vec<String>,
    pub side: Option<Side>,
    /// The value column, when it has a text
    pub value: Option<String>,
    /// The row says that its parts are not fitted
    pub not_fitted: bool,
}

/// A list as read
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FabList {
    pub kind: ListKind,
    pub rows: Vec<ListRow>,
}

/// Words that say a part is not fitted, in any cell. `NF` and `NP` are left out: a unit column may hold `nF`.
const NOT_FITTED: [&str; 9] = [
    "DNP",
    "DNF",
    "DNM",
    "DNI",
    "NOPOP",
    "NOT FITTED",
    "NOT POPULATED",
    "DO NOT POPULATE",
    "DO NOT PLACE",
];

/// The most parts a range is written out to: a longer one is no range of designators
const RANGE_MAX: u32 = 2000;

/// The separators tried on a header
const SEPARATORS: [char; 3] = [',', ';', '\t'];

/// What a column holds
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    Designator,
    X,
    Y,
    Side,
    Value,
    /// Says that a part is left out
    NotFitted,
    /// Says that a part is mounted
    Fitted,
    /// Another column that lists of this kind have
    Other,
}

/// The column of a header cell, by its letters alone (`Reference(s)`, `Center-X(mm)`, `Mid X`)
fn column(cell: &str) -> Option<Column> {
    let name: String = cell
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    Some(match name.as_str() {
        "ref"
        | "refs"
        | "refdes"
        | "reference"
        | "references"
        | "designator"
        | "designators"
        | "referencedesignator"
        | "referencedesignators"
        | "partreference" => Column::Designator,
        "x" | "xmm" | "posx" | "posxmm" | "centerx" | "centerxmm" | "centerxmil" | "midx"
        | "midxmm" => Column::X,
        "y" | "ymm" | "posy" | "posymm" | "centery" | "centerymm" | "centerymil" | "midy"
        | "midymm" => Column::Y,
        "side" | "layer" | "boardside" => Column::Side,
        "val" | "value" | "comment" => Column::Value,
        "dnp" | "dnf" | "dni" | "donotpopulate" | "donotplace" | "donotfit" => Column::NotFitted,
        "fitted" | "populate" | "populated" | "mounted" => Column::Fitted,
        "qty"
        | "quantity"
        | "qnty"
        | "count"
        | "footprint"
        | "package"
        | "mpn"
        | "manufacturer"
        | "partnumber"
        | "manufacturerpartnumber"
        | "description"
        | "datasheet"
        | "rot"
        | "rotation" => Column::Other,
        _ => return None,
    })
}

/// The cells of a separated text, by row: a cell in double quotes may hold separators, line ends and doubled quotes
fn cells(text: &str, separator: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.trim().is_empty() => {
                cell.clear();
                quoted = true;
            }
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell).trim().to_owned());
                rows.push(std::mem::take(&mut row));
            }
            c if c == separator && !quoted => row.push(std::mem::take(&mut cell).trim().to_owned()),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell.trim().to_owned());
        rows.push(row);
    }
    rows
}

/// The header of a list: its row and the column of each cell. The first row with a designator column and another one
/// a list has.
fn header(rows: &[Vec<String>]) -> Option<(usize, Vec<Option<Column>>)> {
    rows.iter().enumerate().find_map(|(i, row)| {
        let columns: Vec<Option<Column>> = row.iter().map(|c| column(c)).collect();
        let named = columns.iter().flatten().count();
        (named >= 2 && columns.contains(&Some(Column::Designator))).then_some((i, columns))
    })
}

/// A designator's letters and number (`R12`)
fn numbered(designator: &str) -> Option<(&str, u32)> {
    let at = designator.find(|c: char| c.is_ascii_digit())?;
    let (letters, number) = designator.split_at(at);
    let plain = !letters.is_empty() && number.chars().all(|c| c.is_ascii_digit());
    plain.then(|| number.parse().ok().map(|n| (letters, n)))?
}

/// The designators of a cell: `R1, R2`, `R1 R2`, `R1-R4`, `R1..R4`
fn designators(cell: &str) -> Vec<String> {
    let cell = cell
        .replace(['–', '—'], "-")
        .replace("..", "-")
        .replace(" - ", "-");
    let mut out = Vec::new();
    for word in cell.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        if word.is_empty() {
            continue;
        }
        let ends = word
            .split_once('-')
            .and_then(|(a, b)| Some((numbered(a)?, numbered(b)?)));
        match ends {
            Some(((a, from), (b, to))) if a == b && from <= to && to - from <= RANGE_MAX => {
                out.extend((from..=to).map(|n| format!("{a}{n}")));
            }
            _ => out.push(word.to_owned()),
        }
    }
    out
}

fn side(cell: &str) -> Option<Side> {
    Some(match cell.to_ascii_lowercase().as_str() {
        "top" | "toplayer" | "t" | "front" | "f.cu" => Side::Front,
        "bottom" | "bottomlayer" | "bot" | "b" | "back" | "b.cu" => Side::Back,
        _ => return None,
    })
}

/// Whether a text in a yes-or-no column says no
fn is_no(cell: &str) -> bool {
    ["0", "no", "n", "false"]
        .iter()
        .any(|w| cell.eq_ignore_ascii_case(w))
}

/// Whether a text is one of the words for a part that is not fitted
fn says_not_fitted(text: &str) -> bool {
    NOT_FITTED
        .iter()
        .any(|w| text.trim().eq_ignore_ascii_case(w))
}

fn row_of(row: &[String], columns: &[Option<Column>]) -> Option<ListRow> {
    let cell = |want: Column| {
        let at = columns.iter().position(|c| *c == Some(want))?;
        row.get(at).map(String::as_str).filter(|c| !c.is_empty())
    };
    let designators = designators(cell(Column::Designator)?);
    let marked = cell(Column::NotFitted).is_some_and(|c| !is_no(c))
        || cell(Column::Fitted).is_some_and(is_no)
        || row.iter().any(|c| says_not_fitted(c));
    (!designators.is_empty()).then(|| ListRow {
        designators,
        side: cell(Column::Side).and_then(side),
        value: cell(Column::Value).map(str::to_owned),
        not_fitted: marked,
    })
}

/// Reads a list; `None` when no row of it is a header with a designator column. One with X and Y columns is a
/// placement file, any other a BOM.
pub fn read(text: &str) -> Option<FabList> {
    let text = text.trim_start_matches('\u{feff}');
    let (rows, at, columns) = SEPARATORS
        .into_iter()
        .filter_map(|separator| {
            let rows = cells(text, separator);
            let (at, columns) = header(&rows)?;
            Some((rows, at, columns))
        })
        .max_by_key(|(_, _, columns)| columns.iter().flatten().count())?;
    let has = |c: Column| columns.contains(&Some(c));
    let kind = if has(Column::X) && has(Column::Y) {
        ListKind::Placement
    } else {
        ListKind::Bom
    };
    let rows = rows[at + 1..]
        .iter()
        .filter_map(|row| row_of(row, &columns))
        .collect();
    Some(FabList { kind, rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(list: &FabList) -> Vec<&str> {
        list.rows
            .iter()
            .flat_map(|r| r.designators.iter().map(String::as_str))
            .collect()
    }

    /// As KiCad's `sch export bom` writes it, with its ranges
    #[test]
    fn a_kicad_bom() {
        let text = "\"Refs\",\"Value\",\"Footprint\",\"Qty\",\"DNP\"\n\
                    \"R1-R3,R7\",\"10k\",\"R_0603\",\"4\",\"\"\n\
                    \"C1\",\"DNP\",\"C_0603\",\"1\",\"\"\n\"R9\",\"1k\",\"R_0603\",\"1\",\"DNP\"\n";
        let list = read(text).unwrap();
        assert_eq!(list.kind, ListKind::Bom);
        assert_eq!(all(&list), ["R1", "R2", "R3", "R7", "C1", "R9"]);
        let marks: Vec<bool> = list.rows.iter().map(|r| r.not_fitted).collect();
        assert_eq!(marks, [false, true, true]);
        assert_eq!(list.rows[0].value.as_deref(), Some("10k"));
    }

    /// Semicolons between the columns and commas between the parts, a title before the header
    #[test]
    fn a_bom_with_semicolons() {
        let text = "\u{feff}Board 7\nComment;Designator;Quantity\n100n;C1, C2, C3, C4;4\n\n";
        let list = read(text).unwrap();
        assert_eq!(all(&list), ["C1", "C2", "C3", "C4"]);
        assert_eq!(list.rows[0].value.as_deref(), Some("100n"));
    }

    #[test]
    fn placement_files() {
        let kicad = "Ref,Val,Package,PosX,PosY,Rot,Side\n\"U1\",\"X\",\"SO\",1.0,-2.0,90.0,top\n\
                     \"U2\",\"X\",\"SO\",1.0,-2.0,90.0,bottom\n";
        let altium = "Designator\tLayer\tCenter-X(mm)\tCenter-Y(mm)\tRotation\nU1\tTopLayer\t1\t2\t90\n\
                      U2\tBottomLayer\t1\t2\t0\n";
        for text in [kicad, altium] {
            let list = read(text).unwrap();
            assert_eq!(list.kind, ListKind::Placement);
            let sides: Vec<Option<Side>> = list.rows.iter().map(|r| r.side).collect();
            assert_eq!(sides, [Some(Side::Front), Some(Side::Back)]);
        }
    }

    #[test]
    fn designators_and_ranges() {
        assert_eq!(designators("R1 - R3; R5"), ["R1", "R2", "R3", "R5"]);
        assert_eq!(designators("R1..R2"), ["R1", "R2"]);
        // No range: two kinds, backwards, a number alone, a name with a dash
        for one in ["R1-C3", "R4-R1", "R1-4", "X-Y"] {
            assert_eq!(designators(one), [one]);
        }
    }

    #[test]
    fn other_texts() {
        for text in [
            "",
            "a,b\n1,2\n",
            "Designator\nR1\n",
            "# Notes\n\nText, and more.\n",
        ] {
            assert_eq!(read(text), None, "{text:?}");
        }
    }
}
