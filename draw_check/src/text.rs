//! Texts and their boxes: a text's extent from a font's metrics, placed on its anchor by its alignment

use crate::geom::{Pt, Rect};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// How a text sits on its anchor along its reading direction
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum HAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// How a text sits on its anchor across its reading direction
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum VAlign {
    Top,
    #[default]
    Center,
    Bottom,
}

/// The weight and slant a text is set in
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
}

/// The widths of a font: what a text's box is measured with
pub trait FontMetrics {
    /// The width of one line of text at character width `size`, in the unit of `size`
    fn line_width(&self, line: &str, size: f64, style: Style) -> f64;

    /// The distance from one line's baseline to the next over the character height
    fn line_pitch(&self) -> f64;
}

/// The extent of a text of lines split at `\n`, at character `size` (height, width): its widest line along the
/// reading direction and its lines across it
pub fn extent(
    text: &str,
    size: (i64, i64),
    style: Style,
    metrics: &impl FontMetrics,
) -> (i64, i64) {
    let lines = text.split('\n').count().max(1) as f64;
    let width = text
        .split('\n')
        .map(|l| metrics.line_width(l, size.1 as f64, style))
        .fold(0.0, f64::max) as i64;
    let height = (size.0 as f64 * (1.0 + (lines - 1.0) * metrics.line_pitch())) as i64;
    (width, height)
}

/// A text as drawn
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Text {
    /// As shown, lines joined by `\n`
    pub text: String,
    /// The text with the source's markup (KiCad's `~{RESET}`), where it has any; else empty
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "String::is_empty")
    )]
    pub markup: String,
    /// The anchor
    pub at: Pt,
    /// Reads upwards, not left to right
    pub vertical: bool,
    /// Character height and width
    pub size: (i64, i64),
    pub bold: bool,
    pub italic: bool,
    pub halign: HAlign,
    pub valign: VAlign,
    /// The box the glyphs fill, line pitch included
    pub bbox: Rect,
}

impl Text {
    /// A text with its box measured in `metrics`; `bbox` is filled in from the other fields
    pub fn measured(mut self, metrics: &impl FontMetrics) -> Text {
        let e = extent(&self.text, self.size, self.style(), metrics);
        self.bbox = text_rect(self.at, self.vertical, e, self.halign, self.valign);
        self
    }

    pub fn style(&self) -> Style {
        Style {
            bold: self.bold,
            italic: self.italic,
        }
    }

    /// The size of the box along the reading direction and across it, whichever way the text reads
    pub fn extent(&self) -> (i64, i64) {
        let (w, h) = (self.bbox.width(), self.bbox.height());
        if self.vertical { (h, w) } else { (w, h) }
    }
}

/// The box of a text of `extent` (along its reading direction, across it) on its anchor. A vertical text reads
/// upwards: its start is at the bottom.
pub fn text_rect(
    at: Pt,
    vertical: bool,
    extent: (i64, i64),
    halign: HAlign,
    valign: VAlign,
) -> Rect {
    let (width, height) = extent;
    // Along the reading direction, then across it towards the top of the letters
    let (along0, along1) = match halign {
        HAlign::Left => (0, width),
        HAlign::Center => (-width / 2, width - width / 2),
        HAlign::Right => (-width, 0),
    };
    let (across0, across1) = match valign {
        VAlign::Bottom => (0, height),
        VAlign::Center => (-height / 2, height - height / 2),
        VAlign::Top => (-height, 0),
    };
    if vertical {
        Rect::of(
            Pt::new(at.x - across1, at.y - along1),
            Pt::new(at.x - across0, at.y - along0),
        )
    } else {
        Rect::of(
            Pt::new(at.x + along0, at.y - across1),
            Pt::new(at.x + along1, at.y - across0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every glyph as wide as the character width
    struct Mono;

    impl FontMetrics for Mono {
        fn line_width(&self, line: &str, size: f64, _: Style) -> f64 {
            line.chars().count() as f64 * size
        }

        fn line_pitch(&self) -> f64 {
            1.5
        }
    }

    #[test]
    fn a_text_is_boxed_on_its_anchor() {
        let t = Text {
            text: "ab\nabcd".into(),
            at: Pt::new(100, 100),
            size: (10, 10),
            halign: HAlign::Left,
            valign: VAlign::Bottom,
            ..Text::default()
        }
        .measured(&Mono);
        assert_eq!(t.bbox, Rect::of(Pt::new(100, 75), Pt::new(140, 100)));
        assert_eq!(t.extent(), (40, 25));
        let up = Text {
            vertical: true,
            ..t
        }
        .measured(&Mono);
        assert_eq!(up.bbox, Rect::of(Pt::new(75, 60), Pt::new(100, 100)));
        assert_eq!(up.extent(), (40, 25));
    }
}
