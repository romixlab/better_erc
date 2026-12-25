//! What a `.kicad_wks` file says, as KiCad 5 to 10 write it.

use super::embedded::base64_text;
use super::{ITEMS_MAX, PNG_BYTES_MAX, POINTS_MAX, REPEATS_MAX};
use crate::sexpr::{self, ParseError, Sexp};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use erc_model::drawing_sheet::{
    Anchored, Corner, DrawingSheet, OnPages, Repeat, Setup, TemplateItem, TemplateShape,
    TemplateText,
};
use erc_model::geometry::{Colour, HAlign, VAlign};
use erc_model::layout::{mm_to_nm, pt_mm};
use std::fmt;

/// The largest length a file may state, millimetres: far beyond any paper, and nothing computed from it overflows
const MM_MAX: f64 = 100_000.0;
/// The largest scale of a picture
const SCALE_MAX: f64 = 1_000.0;

/// Why a file is not read as a drawing sheet
#[derive(Clone, Debug, PartialEq)]
pub enum WksError {
    /// The text is no s-expression
    Syntax(ParseError),
    /// It is one of something else
    NotASheet,
    /// It has more items than [`ITEMS_MAX`]
    TooManyItems,
    /// A picture is no PNG file, or is larger than [`PNG_BYTES_MAX`]
    BadPicture,
    /// A polygon has more points than [`POINTS_MAX`]
    TooManyPoints,
}

impl fmt::Display for WksError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WksError::Syntax(e) => write!(f, "{e}"),
            WksError::NotASheet => write!(f, "it is not a drawing sheet: no `(kicad_wks ...)`"),
            WksError::TooManyItems => write!(f, "it has more than {ITEMS_MAX} items"),
            WksError::BadPicture => write!(
                f,
                "a picture in it is damaged or larger than {} MB",
                PNG_BYTES_MAX >> 20
            ),
            WksError::TooManyPoints => write!(f, "a polygon has more than {POINTS_MAX} points"),
        }
    }
}

impl std::error::Error for WksError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WksError::Syntax(e) => Some(e),
            _ => None,
        }
    }
}

/// Reads the text of a `.kicad_wks` file. An item it does not know is left out.
pub fn read(text: &str) -> Result<DrawingSheet, WksError> {
    let parsed = sexpr::parse(text).map_err(WksError::Syntax)?;
    // `page_layout` is what KiCad 5 called it
    let is_sheet = |s: &&Sexp| matches!(s.head(), Some("kicad_wks" | "page_layout"));
    let root = parsed.first().filter(is_sheet).ok_or(WksError::NotASheet)?;
    let mut sheet = DrawingSheet {
        setup: root.child("setup").map_or_else(Setup::default, setup),
        items: Vec::new(),
    };
    for item in root.args() {
        let Some(shape) = shape(item)? else { continue };
        if sheet.items.len() == ITEMS_MAX {
            return Err(WksError::TooManyItems);
        }
        sheet.items.push(TemplateItem {
            on: on_pages(item),
            repeat: repeat(item),
            shape,
        });
    }
    Ok(sheet)
}

fn shape(item: &Sexp) -> Result<Option<TemplateShape>, WksError> {
    let width = length(item, "linewidth").unwrap_or(0);
    let (start, end) = (anchored(item, "start"), anchored(item, "end"));
    Ok(Some(match item.head() {
        Some("line") => TemplateShape::Line { start, end, width },
        Some("rect") => TemplateShape::Rect { start, end, width },
        Some("polygon") => TemplateShape::Polygon {
            at: anchored(item, "pos"),
            turn: turn(item),
            width,
            outlines: outlines(item)?,
        },
        Some("tbtext") => TemplateShape::Text(text(item)),
        Some("bitmap") => TemplateShape::Bitmap {
            at: anchored(item, "pos"),
            scale: number(item, "scale").map_or(1.0, |s| s.clamp(0.0, SCALE_MAX)),
            png: png(item)?.into(),
        },
        _ => return Ok(None),
    }))
}

fn finite(item: &Sexp, n: usize) -> Option<f64> {
    item.num(n).filter(|v| v.is_finite())
}

fn number(item: &Sexp, key: &str) -> Option<f64> {
    finite(item.child(key)?, 0)
}

/// A length of the file in nanometres
fn nm(item: &Sexp, n: usize) -> Option<i64> {
    finite(item, n).map(|mm| mm_to_nm(mm.clamp(-MM_MAX, MM_MAX)))
}

fn length(item: &Sexp, key: &str) -> Option<i64> {
    nm(item.child(key)?, 0)
}

/// The angle in degrees, counter-clockwise
fn turn(item: &Sexp) -> f64 {
    number(item, "rotate").map_or(0.0, |a| a.rem_euclid(360.0))
}

fn anchored(item: &Sexp, key: &str) -> Anchored {
    let Some(at) = item.child(key) else {
        return Anchored::default();
    };
    let corner = match at.arg(2) {
        Some("ltcorner") => Corner::LeftTop,
        Some("rtcorner") => Corner::RightTop,
        Some("lbcorner") => Corner::LeftBottom,
        _ => Corner::RightBottom,
    };
    Anchored {
        x: nm(at, 0).unwrap_or(0),
        y: nm(at, 1).unwrap_or(0),
        corner,
    }
}

/// Height and width; the file has the width first
fn size(item: &Sexp, key: &str) -> Option<(i64, i64)> {
    let size = item.child(key)?;
    Some((nm(size, 1)?.max(0), nm(size, 0)?.max(0)))
}

fn setup(item: &Sexp) -> Setup {
    let given = Setup::default();
    let or = |key: &str, default: i64| length(item, key).unwrap_or(default);
    Setup {
        text_size: size(item, "textsize").unwrap_or(given.text_size),
        line_width: or("linewidth", given.line_width),
        text_line_width: or("textlinewidth", given.text_line_width),
        left_margin: or("left_margin", given.left_margin),
        right_margin: or("right_margin", given.right_margin),
        top_margin: or("top_margin", given.top_margin),
        bottom_margin: or("bottom_margin", given.bottom_margin),
    }
}

fn on_pages(item: &Sexp) -> OnPages {
    match item.value("option") {
        Some("page1only") => OnPages::First,
        Some("notonpage1") => OnPages::NotFirst,
        _ => OnPages::All,
    }
}

fn repeat(item: &Sexp) -> Repeat {
    let whole = |key: &str| item.value(key).and_then(|v| v.parse::<i32>().ok());
    let count = whole("repeat").map_or(1, |n| n.max(1).unsigned_abs());
    Repeat {
        count: count.min(REPEATS_MAX),
        step: (
            length(item, "incrx").unwrap_or(0),
            length(item, "incry").unwrap_or(0),
        ),
        label_step: whole("incrlabel").or(whole("inclabel")).unwrap_or(1),
    }
}

fn outlines(item: &Sexp) -> Result<Vec<Vec<erc_model::Pt>>, WksError> {
    let mut left = POINTS_MAX;
    let mut out = Vec::new();
    for outline in item.children("pts") {
        let mut points = Vec::new();
        for xy in outline.children("xy") {
            left = left.checked_sub(1).ok_or(WksError::TooManyPoints)?;
            let at = |n| finite(xy, n).map_or(0.0, |mm| mm.clamp(-MM_MAX, MM_MAX));
            points.push(pt_mm(at(0), at(1)));
        }
        out.push(points);
    }
    Ok(out)
}

fn has(item: &Sexp, word: &str) -> bool {
    let is_word = |a: &Sexp| matches!(a, Sexp::Atom(w) if *w == word);
    item.args().iter().any(is_word) || item.flag(word).unwrap_or(false)
}

fn text(item: &Sexp) -> TemplateText {
    let mut out = TemplateText {
        // KiCad keeps a line break as the two characters `\n`
        text: item.arg(0).unwrap_or_default().replace("\\n", "\n"),
        at: anchored(item, "pos"),
        turn: turn(item),
        width_max: length(item, "maxlen").unwrap_or(0).max(0),
        height_max: length(item, "maxheight").unwrap_or(0).max(0),
        ..TemplateText::default()
    };
    if let Some(font) = item.child("font") {
        out.face = font
            .value("face")
            .filter(|f| !f.trim().is_empty())
            .map(str::to_owned);
        out.size = size(font, "size").unwrap_or((0, 0));
        out.line_width = length(font, "linewidth").unwrap_or(0).max(0);
        out.is_bold = has(font, "bold");
        out.is_italic = has(font, "italic");
        out.colour = font.child("color").and_then(colour);
    }
    for word in item.child("justify").map_or(&[][..], |j| j.args()) {
        match word.text() {
            Some("left") => out.halign = HAlign::Left,
            Some("right") => out.halign = HAlign::Right,
            Some("center") => (out.halign, out.valign) = (HAlign::Center, VAlign::Center),
            Some("top") => out.valign = VAlign::Top,
            Some("bottom") => out.valign = VAlign::Bottom,
            _ => {}
        }
    }
    out
}

fn colour(item: &Sexp) -> Option<Colour> {
    let part = |n| finite(item, n).map(|v| v.clamp(0.0, 255.0) as u8);
    let a = finite(item, 3).unwrap_or(1.0).clamp(0.0, 1.0) as f32;
    let (r, g, b) = (part(0)?, part(1)?, part(2)?);
    (a > 0.0).then_some(Colour { r, g, b, a })
}

/// The PNG file of a picture: bytes in hexadecimal, or base64
fn png(item: &Sexp) -> Result<Vec<u8>, WksError> {
    let file = match item.child("pngdata") {
        Some(rows) => hexadecimal(rows),
        None => {
            let text = item.child("data").map(base64_text).unwrap_or_default();
            let is_short = text.len() / 4 * 3 <= PNG_BYTES_MAX;
            let text = is_short.then_some(text);
            text.and_then(|t| STANDARD.decode(t).ok())
        }
    };
    let is_png = |f: &Vec<u8>| f.starts_with(b"\x89PNG\r\n\x1a\n") && f.len() <= PNG_BYTES_MAX;
    file.filter(is_png).ok_or(WksError::BadPicture)
}

fn hexadecimal(rows: &Sexp) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    for row in rows.children("data") {
        for byte in row.arg(0)?.split_ascii_whitespace() {
            if out.len() == PNG_BYTES_MAX {
                return None;
            }
            out.push(u8::from_str_radix(byte, 16).ok()?);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: &str = r#"(kicad_wks (version 20231118) (generator "pl_editor")
        (setup (textsize 2 3) (linewidth 0.2) (left_margin 5))
        (rect (name "") (start 110 34) (end 2 2) (linewidth 0.3) (comment "block"))
        (line (start 50 2 ltcorner) (end 50 0 ltcorner) (repeat 30) (incrx 50))
        (tbtext "Rev ${REVISION}\\nB" (pos 24 6.9 lbcorner) (font (face "IBM Plex Sans") (size 1 2) bold (color 1 2 3 1))
          (justify right top) (rotate 90) (maxlen 40) (option page1only))
        (tbtext "A" (pos 1 1 rtcorner) (repeat 9999) (incrlabel 2) (font (italic yes)) (justify center) (option notonpage1))
        (polygon (pos 5 5) (rotate 45) (linewidth 0.1) (pts (xy 0 0) (xy 1 0) (xy 0 1)) (pts (xy 2 2)))
        (bitmap (pos 3 4) (scale 0.5) (pngdata (data "89 50 4E 47 0D 0A ") (data "1A 0A 00")))
        (from_the_future (pos 1 1)))"#;

    #[test]
    fn reads_every_kind_of_item() {
        let sheet = read(SHEET).unwrap();
        assert_eq!(sheet.setup.text_size, (3_000_000, 2_000_000));
        assert_eq!(sheet.setup.left_margin, 5_000_000);
        assert_eq!(sheet.setup.right_margin, 10_000_000);
        let [rect, line, rev, letter, polygon, bitmap] = &sheet.items[..] else {
            panic!("{:?}", sheet.items);
        };
        assert!(
            matches!(&rect.shape, TemplateShape::Rect { start, width: 300_000, .. }
                if *start == Anchored { x: 110_000_000, y: 34_000_000, corner: Corner::RightBottom })
        );
        assert_eq!(line.repeat.count, 30);
        assert_eq!(line.repeat.step, (50_000_000, 0));
        let TemplateShape::Text(text) = &rev.shape else {
            panic!("{rev:?}");
        };
        assert_eq!(rev.on, OnPages::First);
        assert_eq!(text.text, "Rev ${REVISION}\nB");
        assert_eq!(text.size, (2_000_000, 1_000_000));
        assert_eq!((text.halign, text.valign), (HAlign::Right, VAlign::Top));
        assert_eq!((text.turn, text.width_max), (90.0, 40_000_000));
        assert!(text.is_bold && !text.is_italic && text.colour.is_some());
        assert_eq!(text.face.as_deref(), Some("IBM Plex Sans"));
        assert_eq!(letter.on, OnPages::NotFirst);
        assert_eq!(letter.repeat.count, REPEATS_MAX);
        assert_eq!(letter.repeat.label_step, 2);
        assert!(
            matches!(&polygon.shape, TemplateShape::Polygon { outlines, .. } if outlines.len() == 2)
        );
        assert!(
            matches!(&bitmap.shape, TemplateShape::Bitmap { png, scale: 0.5, .. } if png.len() == 9)
        );
    }

    #[test]
    fn a_file_that_is_no_sheet_or_too_much_says_so() {
        assert_eq!(read("(kicad_sch)"), Err(WksError::NotASheet));
        assert!(matches!(read("(kicad_wks"), Err(WksError::Syntax(_))));
        let many = format!("(kicad_wks {})", "(line)".repeat(ITEMS_MAX + 1));
        assert_eq!(read(&many), Err(WksError::TooManyItems));
        let gif = r#"(kicad_wks (bitmap (pngdata (data "47 49 46"))))"#;
        assert_eq!(read(gif), Err(WksError::BadPicture));
        let odd = read("(kicad_wks (line (start nan 1e300) (end inf 0)))").unwrap();
        assert!(
            matches!(odd.items[0].shape, TemplateShape::Line { start, .. }
            if start.x == 0 && start.y == 100_000_000_000)
        );
    }
}
