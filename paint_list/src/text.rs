//! Texts: shaped once at font size 1, drawn at any size.

use kurbo::Rect;
use parley::fontique::Blob;
use parley::{
    FontContext, FontFamily, FontFamilyName, FontStyle, FontWeight, LayoutContext, LineHeight,
    PositionedLayoutItem, StyleProperty,
};
use peniko::FontData;
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

/// The font size texts are shaped at. Advances grow with the size, so a text is shaped once and scaled.
const SHAPED_AT: f32 = 100.0;

/// Where the lines of a text line up
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    #[default]
    Start,
    Middle,
    End,
}

/// How a text is set
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Setting {
    pub is_bold: bool,
    pub is_italic: bool,
    pub align: Align,
}

/// A glyph with its origin in the text's space
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

/// Glyphs of one font
#[derive(Clone, Debug)]
pub struct Run {
    pub font: FontData,
    /// Coordinates of a variable font, normalised
    pub coords: Vec<i16>,
    /// The slant to draw with where the font has no italic, degrees
    pub slant: Option<f32>,
    pub glyphs: Vec<Glyph>,
}

/// A shaped text of one or more lines, at font size 1: x from its left edge, y down from the first baseline
#[derive(Clone, Debug, Default)]
pub struct TextBlock {
    pub runs: Vec<Run>,
    /// The longest line
    pub width: f64,
    /// Of the first line, above its baseline
    pub ascent: f64,
    /// From the first baseline to the last
    pub drop: f64,
    /// Of the last line, below its baseline
    pub descent: f64,
}

impl TextBlock {
    pub fn bounds(&self) -> Rect {
        Rect::new(0.0, -self.ascent, self.width, self.drop + self.descent)
    }
}

/// The fonts given hold none that can be read
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoFont;

impl std::fmt::Display for NoFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no font that can be read")
    }
}

impl std::error::Error for NoFont {}

/// Shapes texts and keeps the results
pub struct Typesetter {
    fonts: FontContext,
    layouts: LayoutContext<()>,
    families: Vec<String>,
    line_pitch: f32,
    /// By text, so that a lookup needs no copy of it
    blocks: HashMap<String, Vec<(Setting, Arc<TextBlock>)>>,
}

impl Typesetter {
    /// Sets texts in these fonts (the bytes of TrueType or OpenType files): the family of the first, then the others
    /// for characters it lacks. `line_pitch` is from one baseline to the next, over the font size.
    pub fn new(
        fonts: impl IntoIterator<Item = &'static [u8]>,
        line_pitch: f32,
    ) -> Result<Typesetter, NoFont> {
        let mut context = FontContext::new();
        let mut families: Vec<String> = Vec::new();
        for bytes in fonts {
            let blob = Blob::new(Arc::new(bytes));
            for (family, _) in context.collection.register_fonts(blob, None) {
                if let Some(name) = context.collection.family_name(family)
                    && !families.iter().any(|f| f == name)
                {
                    families.push(name.to_owned());
                }
            }
        }
        match families.is_empty() {
            true => Err(NoFont),
            false => Ok(Typesetter {
                fonts: context,
                layouts: LayoutContext::new(),
                families,
                line_pitch,
                blocks: HashMap::new(),
            }),
        }
    }

    /// The shaped text. A line break in it starts a new line.
    pub fn set(&mut self, text: &str, setting: Setting) -> Arc<TextBlock> {
        let known = self.blocks.get(text);
        if let Some((_, block)) = known.and_then(|b| b.iter().find(|(s, _)| *s == setting)) {
            return Arc::clone(block);
        }
        let block = Arc::new(self.shape(text, setting));
        let kept = self.blocks.entry(text.to_owned()).or_default();
        kept.push((setting, Arc::clone(&block)));
        block
    }

    fn shape(&mut self, text: &str, setting: Setting) -> TextBlock {
        let families: Vec<FontFamilyName<'_>> = self
            .families
            .iter()
            .map(|f| FontFamilyName::Named(Cow::Borrowed(f.as_str())))
            .collect();
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(FontFamily::List(Cow::Owned(
            families,
        ))));
        builder.push_default(StyleProperty::FontSize(SHAPED_AT));
        builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
            self.line_pitch,
        )));
        if setting.is_bold {
            builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD));
        }
        if setting.is_italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        let mut layout = builder.build(text);
        layout.break_all_lines(None);

        let widest = layout.lines().map(|l| l.metrics().advance);
        let widest = widest.fold(0.0, f32::max);
        let first = layout.lines().next().map_or(0.0, |l| l.metrics().baseline);
        let mut block = TextBlock {
            width: f64::from(widest / SHAPED_AT),
            ..TextBlock::default()
        };
        for (i, line) in layout.lines().enumerate() {
            let metrics = line.metrics();
            block.drop = f64::from((metrics.baseline - first) / SHAPED_AT);
            block.descent = 0.0;
            let room = widest - metrics.advance;
            let indent = match setting.align {
                Align::Start => 0.0,
                Align::Middle => room / 2.0,
                Align::End => room,
            };
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let font = run.run().font_metrics();
                if i == 0 {
                    block.ascent = block.ascent.max(f64::from(font.ascent / SHAPED_AT));
                }
                block.descent = block.descent.max(f64::from(font.descent / SHAPED_AT));
                let glyphs = run.positioned_glyphs().map(|g| Glyph {
                    id: g.id,
                    x: (g.x + indent) / SHAPED_AT,
                    y: (g.y - first) / SHAPED_AT,
                });
                block.runs.push(Run {
                    glyphs: glyphs.collect(),
                    font: run.run().font().clone(),
                    coords: run
                        .run()
                        .normalized_coords()
                        .iter()
                        .map(|c| c.to_bits())
                        .collect(),
                    slant: run.run().synthesis().skew(),
                });
            }
        }
        block
    }
}
