//! Text extents in the font KiCad draws a text in: the text's own face, else the default font, else the stroke font
//! ([`super::font`]). An outline (TrueType, OpenType) face is found among the system's fonts by family, as KiCad's
//! fontconfig finds it, and measured as KiCad's `OUTLINE_FONT` does: HarfBuzz's advances at KiCad's face size,
//! summed in its units. Checked against `kicad-cli sch export svg` (`tests/fonts.rs`).

use super::font;
use draw_check::{FontMetrics, Newstroke, Style};
use erc_model::ImportOptions;
use read_fonts::TableProvider;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;

/// KiCad's name for its stroke font, as a face or the default font
const STROKE_FONT: &str = "KiCad Font";

/// How much larger KiCad draws an outline font than its size: the stroke font's size is its cap height
const SIZE_COMPENSATION: f64 = 1.4;

/// KiCad's face size, in 1/64 point: 16 points by [`SIZE_COMPENSATION`], truncated as KiCad's `int`
const FACE_SIZE: i64 = (16.0 * 64.0 * SIZE_COMPENSATION) as i64;

/// The face size of `_{sub}` and `^{super}` text: [`FACE_SIZE`] by 0.64, rounded
const SCRIPT_FACE_SIZE: i64 = 917;

/// KiCad's glyph resolution and FreeType's default one, in dots per inch
const GLYPH_RESOLUTION: i64 = 1152;
const DEFAULT_DPI: f64 = 72.0;

/// The system's fonts, scanned once per process on the first outline face asked for: a font database is
/// read-only once built, and scanning a system's fonts takes long enough to do it once
static SYSTEM: OnceLock<fontdb::Database> = OnceLock::new();

fn system() -> &'static fontdb::Database {
    SYSTEM.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        db
    })
}

/// A face as a text asks for it: its family and style
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct FaceKey {
    family: String,
    bold: bool,
    italic: bool,
}

/// A loaded outline face
struct Face {
    data: Vec<u8>,
    index: u32,
    shaper: harfrust::ShaperData,
    /// The line box over the font size as KiCad scales it: FreeType's ascender plus descender at KiCad's face size
    line_box: f64,
}

impl Face {
    /// The face of `key` in `db`: its family matched without case, as fontconfig does, its style the nearest;
    /// with whether the style is the one asked for
    fn find(db: &fontdb::Database, key: &FaceKey) -> Option<(Face, bool)> {
        let name = db
            .faces()
            .flat_map(|f| &f.families)
            .find(|(n, _)| n.eq_ignore_ascii_case(&key.family))
            .map(|(n, _)| n.clone())?;
        let id = db.query(&fontdb::Query {
            families: &[fontdb::Family::Name(&name)],
            weight: if key.bold {
                fontdb::Weight::BOLD
            } else {
                fontdb::Weight::NORMAL
            },
            stretch: fontdb::Stretch::Normal,
            style: if key.italic {
                fontdb::Style::Italic
            } else {
                fontdb::Style::Normal
            },
        })?;
        let info = db.face(id)?;
        let exact = (info.weight.0 >= fontdb::Weight::SEMIBOLD.0) == key.bold
            && (info.style != fontdb::Style::Normal) == key.italic;
        let (data, index) = db.with_face_data(id, |d, i| (d.to_vec(), i))?;
        let font = harfrust::FontRef::from_index(&data, index).ok()?;
        let shaper = harfrust::ShaperData::new(&font);
        let line_box = line_box(&font);
        Some((
            Face {
                data,
                index,
                shaper,
                line_box,
            },
            exact,
        ))
    }

    /// KiCad's cursor after `text` shaped at `face_size`, in units of 1/[`FACE_SIZE`] of the font size as KiCad
    /// scales it: each advance rounded to 1/64 pixel at KiCad's resolution, then added and truncated as KiCad's
    /// integer cursor
    fn cursor(&self, text: &str, face_size: i64) -> i64 {
        let Ok(font) = harfrust::FontRef::from_index(&self.data, self.index) else {
            return 0;
        };
        let shaper = self.shaper.shaper(&font).build();
        let em = f64::from(shaper.units_per_em().max(1));
        let pixels_26_6 = (face_size * GLYPH_RESOLUTION) as f64 / DEFAULT_DPI;
        let mut buffer = harfrust::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let glyphs = shaper.shape(buffer, harfrust::ShapeOptions::new());
        let mut cursor = 0i64;
        for p in glyphs.glyph_positions() {
            let advance_26_6 = (f64::from(p.x_advance) * pixels_26_6 / em).round();
            cursor = (cursor as f64 + advance_26_6 * DEFAULT_DPI / GLYPH_RESOLUTION as f64) as i64;
        }
        cursor
    }
}

/// A face's line box over the font size as KiCad scales it. FreeType scales the `hhea` ascender and descender to
/// KiCad's face size and rounds them out to whole pixels; KiCad scales the sum back by the face size.
fn line_box(font: &harfrust::FontRef) -> f64 {
    let (Ok(head), Ok(hhea)) = (font.head(), font.hhea()) else {
        return 0.0;
    };
    let em = f64::from(head.units_per_em().max(1));
    let pixels_26_6 = (FACE_SIZE * GLYPH_RESOLUTION) as f64 / DEFAULT_DPI;
    let pixel = |units: i16, round: fn(f64) -> f64| {
        round(f64::from(units) * pixels_26_6 / em / 64.0) * 64.0
    };
    let ascender = pixel(hhea.ascender().to_i16(), f64::ceil);
    let descender = -pixel(hhea.descender().to_i16(), f64::floor);
    let scaled = (ascender + descender) * DEFAULT_DPI / GLYPH_RESOLUTION as f64;
    scaled * SIZE_COMPENSATION / FACE_SIZE as f64
}

/// The fonts of one import: the default font, the faces loaded so far and the families not found
pub(crate) struct Fonts {
    /// The family of a text that names none; `None`: the stroke font
    default: Option<String>,
    /// Fonts of [`ImportOptions::font_dirs`], looked in before the system's
    extra: Option<fontdb::Database>,
    faces: RefCell<HashMap<FaceKey, Option<Rc<Face>>>>,
    missing: RefCell<BTreeSet<String>>,
}

/// An outline family, or `None` for the stroke font
fn outline(family: Option<&str>) -> Option<&str> {
    family
        .map(str::trim)
        .filter(|f| !f.is_empty() && !f.eq_ignore_ascii_case(STROKE_FONT))
}

impl Fonts {
    /// The fonts an import's options ask for
    pub fn new(opts: &ImportOptions) -> Fonts {
        Fonts::with(opts.default_font.as_deref(), &opts.font_dirs)
    }

    /// The fonts with a default family and directories to look in before the system's
    pub fn with(default: Option<&str>, dirs: &[PathBuf]) -> Fonts {
        let extra = (!dirs.is_empty()).then(|| {
            let mut db = fontdb::Database::new();
            for d in dirs {
                db.load_fonts_dir(d);
            }
            db
        });
        Fonts {
            default: outline(default).map(str::to_owned),
            extra,
            faces: RefCell::default(),
            missing: RefCell::default(),
        }
    }

    /// The families asked for and not found, whose texts were measured in the stroke font
    pub fn missing(&self) -> Vec<String> {
        self.missing.borrow().iter().cloned().collect()
    }

    fn face(&self, key: FaceKey) -> Option<Rc<Face>> {
        if let Some(f) = self.faces.borrow().get(&key) {
            return f.clone();
        }
        // A face of the font directories in the style asked for, else the system's, else the nearest style: KiCad
        // draws a style the family lacks by slanting or emboldening the regular face, which keeps its advances
        let extra = self.extra.as_ref().and_then(|db| Face::find(db, &key));
        let found = match extra {
            Some((f, true)) => Some(f),
            extra => match Face::find(system(), &key) {
                Some((f, true)) => Some(f),
                system => extra.or(system).map(|(f, _)| f),
            },
        }
        .map(Rc::new);
        if found.is_none() {
            self.missing.borrow_mut().insert(key.family.clone());
        }
        self.faces.borrow_mut().insert(key, found.clone());
        found
    }

    /// The height of a line in the outline face a text is drawn in (`face` the text's own family, `None` for the
    /// default font), at `size`, from its ascender to its descender; `None` in the stroke font
    pub fn line_height(&self, size: f64, face: Option<&str>, style: Style) -> Option<f64> {
        let family = match face {
            Some(f) => outline(Some(f)),
            None => self.default.as_deref(),
        }?;
        let key = FaceKey {
            family: family.to_owned(),
            bold: style.bold,
            italic: style.italic,
        };
        self.face(key).map(|f| f.line_box * size)
    }

    /// The width of one line with its markup, in the units of `size` (the font's width), drawn in `face` (the
    /// text's own family, `None` for the default font) and the style
    pub fn line_width(&self, line: &str, size: f64, face: Option<&str>, style: Style) -> f64 {
        let family = match face {
            Some(f) => outline(Some(f)),
            None => self.default.as_deref(),
        };
        let Some(family) = family else {
            return font::line_width(line, size);
        };
        let key = FaceKey {
            family: family.to_owned(),
            bold: style.bold,
            italic: style.italic,
        };
        let Some(f) = self.face(key) else {
            return font::line_width(line, size);
        };
        let scale = size * SIZE_COMPENSATION / FACE_SIZE as f64;
        font::runs(line)
            .iter()
            .map(|r| {
                let face_size = if r.script {
                    SCRIPT_FACE_SIZE
                } else {
                    FACE_SIZE
                };
                f.cursor(&r.text, face_size) as f64 * scale
            })
            .sum()
    }
}

/// The font a text is drawn in, as [`FontMetrics`]: its own family (`None` for the default font) among the fonts,
/// widths measured with KiCad's markup. Lines are as far apart as in the stroke font, whatever the face.
pub struct TextFont<'a> {
    pub fonts: &'a Fonts,
    pub family: Option<&'a str>,
}

impl FontMetrics for TextFont<'_> {
    fn line_width(&self, line: &str, size: f64, style: Style) -> f64 {
        self.fonts.line_width(line, size, self.family, style)
    }

    fn line_pitch(&self) -> f64 {
        Newstroke::LINE_PITCH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_fonts(default: Option<&str>) -> Fonts {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fonts");
        Fonts::with(default, &[dir])
    }

    #[test]
    fn stroke_font_by_name_or_none() {
        let f = Fonts::with(Some("KiCad Font"), &[]);
        assert!(f.default.is_none());
        assert_eq!(
            f.line_width("connect", 1.27, None, Style::default()),
            font::line_width("connect", 1.27)
        );
        assert!(Fonts::with(Some(" "), &[]).default.is_none());
    }

    #[test]
    fn plex_widths_as_kicad_draws_them() {
        let f = fixture_fonts(Some("ibm plex sans"));
        // textLength of kicad-cli's SVG with IBM Plex Sans as the default font
        let w = f.line_width("User switch", 3.0, None, Style::default());
        assert!((w - 21.9525).abs() < 2e-3, "{w}");
        let w = f.line_width("SBU2_GPIO_OD", 1.27, None, Style::default());
        assert!((w - 12.7760).abs() < 2e-3, "{w}");
        assert!(f.missing().is_empty());
    }

    #[test]
    fn plex_line_box_as_freetype_rounds_it() {
        let f = fixture_fonts(Some("IBM Plex Sans"));
        // hhea 1025 and -275 of 1000 units at 358.25 pixels (face size 1433/64 pt): 368 and 99 whole pixels, by 1.4
        let h = f
            .line_height(1.0, None, Style::default())
            .expect("Plex is an outline face");
        assert!((h - 467.0 / 358.25 * 1.4).abs() < 1e-9, "{h}");
        assert!(
            f.line_height(1.0, Some("KiCad Font"), Style::default())
                .is_none()
        );
    }

    #[test]
    fn script_is_smaller() {
        let f = fixture_fonts(Some("IBM Plex Sans"));
        let plain = f.line_width("a1", 1.27, None, Style::default());
        let sub = f.line_width("a_{1}", 1.27, None, Style::default());
        assert!(sub < plain, "{sub} {plain}");
        assert_eq!(
            f.line_width("~{RST}", 1.27, None, Style::default()),
            f.line_width("RST", 1.27, None, Style::default())
        );
    }

    #[test]
    fn unknown_family_is_the_stroke_font_and_noted() {
        let f = fixture_fonts(None);
        let w = f.line_width("connect", 1.27, Some("No Such Family"), Style::default());
        assert_eq!(w, font::line_width("connect", 1.27));
        f.line_width(
            "again",
            1.27,
            Some("No Such Family"),
            Style {
                bold: true,
                italic: false,
            },
        );
        assert_eq!(f.missing(), ["No Such Family"]);
    }
}
