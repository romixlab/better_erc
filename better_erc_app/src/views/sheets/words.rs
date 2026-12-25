//! The texts of a sheet: in the app's font, fitted to the box that was measured for KiCad's.

use super::inks::paint;
use super::shapes::boxed;
use better_erc::model::geometry::{HAlign, Rect, Text};
use better_erc::model::markup::{SpanStyle, spans};
use egui::Color32;
use paint_list::kurbo::{Affine, Line};
use paint_list::{
    Align, Color, Fragment, Item, Level, NoFont, Setting, Stroke, TextBlock, Typesetter,
};
use std::f64::consts::FRAC_PI_2;
use std::sync::Arc;
use ve_theme::{PLEX_MONO, PLEX_SANS, PLEX_SANS_BOLD};

/// The height of a capital over the font size, in the app's font
const CAPITAL: f64 = 0.698;
/// From one line of a text to the next in KiCad, over the height of a capital
const PITCH: f64 = 1.62;

/// The size of `_{sub}` and `^{super}`, and how far each is below the line, over that of the text around it. The second
/// and all below are over the height of a capital, as KiCad has them.
const SCRIPT: f64 = 0.8;
const SUB_BELOW: f64 = 0.11;
const SUPER_BELOW: f64 = -0.29;
/// The bar over `~{RESET}`: its height above the line, how much shorter it is at each end, and how far a slanted text
/// moves it
const BAR_ABOVE: f64 = 1.28;
const BAR_INSET: f64 = 0.1;
const BAR_SLANT: f64 = 0.16;
/// Its width, in a plain and in a bold text
const BAR: f64 = 0.12;
const BAR_BOLD: f64 = 0.2;
/// The font size below which a text is left out ([`paint_list::View`]), and its bars with it; pixels
const READABLE: f64 = 4.0;

/// A text to draw: its box on the sheet and how it lies in it
#[derive(Clone, Copy, Debug)]
pub(super) struct Words<'a> {
    /// With KiCad's markup where it has any
    pub(super) text: &'a str,
    /// The height of a capital, nanometres
    pub(super) height: i64,
    pub(super) bbox: Rect,
    /// Reads upwards
    pub(super) vertical: bool,
    pub(super) halign: HAlign,
    pub(super) is_bold: bool,
    pub(super) is_italic: bool,
}

impl<'a> From<&'a Text> for Words<'a> {
    fn from(t: &'a Text) -> Words<'a> {
        Words {
            text: match t.markup.is_empty() {
                true => &t.text,
                false => &t.markup,
            },
            height: t.size.0,
            bbox: t.bbox,
            vertical: t.vertical,
            halign: t.halign,
            is_bold: t.bold,
            is_italic: t.italic,
        }
    }
}

/// The app's fonts, for a sheet
pub(super) fn typesetter() -> Result<Typesetter, NoFont> {
    let fonts = [PLEX_SANS, PLEX_SANS_BOLD, PLEX_MONO];
    Typesetter::new(fonts, (PITCH * CAPITAL) as f32)
}

impl Words<'_> {
    /// The text in its box: as high as in the drawing, smaller when it would leave the box. `None` for an empty one.
    pub(super) fn set(&self, with: &mut Typesetter, colour: Color32) -> Option<Item> {
        if self.text.trim().is_empty() {
            return None;
        }
        let align = match self.halign {
            HAlign::Left => Align::Start,
            HAlign::Center => Align::Middle,
            HAlign::Right => Align::End,
        };
        let is_marked = ["~{", "_{", "^{"].iter().any(|m| self.text.contains(m));
        let colour = paint(colour);
        if is_marked {
            let marked = self.marked(with, align, colour);
            let transform = self.placed(align, (marked.width, marked.drop));
            return Some(Item::place(marked.fragment, transform));
        }
        let block = with.set(self.text, self.setting(align));
        let transform = self.placed(align, (block.width, block.drop));
        Some(Item::text(block, transform, colour))
    }

    fn setting(&self, align: Align) -> Setting {
        Setting {
            is_bold: self.is_bold,
            is_italic: self.is_italic,
            align,
        }
    }

    /// From the space of a text at font size 1 to its box. The text is `width` wide, and `drop` is from its first
    /// baseline to the last.
    fn placed(&self, align: Align, (width, drop): (f64, f64)) -> Affine {
        let bbox = boxed(self.bbox);
        let (room, turn) = match self.vertical {
            true => (bbox.height(), -FRAC_PI_2),
            false => (bbox.width(), 0.0),
        };
        let height = self.height as f64 / CAPITAL;
        let size = height.min(room / width.max(f64::EPSILON));
        let width = width * size;
        let x = match align {
            Align::Start => -room / 2.0,
            Align::Middle => -width / 2.0,
            Align::End => room / 2.0 - width,
        };
        // The capitals of the first line to the baseline of the last, in the middle of the box
        let y = (CAPITAL - drop) / 2.0 * size;
        let turned = match self.vertical {
            true => Affine::rotate(turn),
            // Exactly upright, so that a small text can be fitted to the pixel rows
            false => Affine::IDENTITY,
        };
        Affine::translate(bbox.center().to_vec2())
            * turned
            * Affine::translate((x, y))
            * Affine::scale(size)
    }

    /// The text at font size 1, each piece in the style of its markup. Markup ends with its line, as in KiCad.
    fn marked(&self, with: &mut Typesetter, align: Align, colour: Color) -> Marked {
        let setting = self.setting(Align::Start);
        let lines: Vec<MarkedLine> = self
            .text
            .split('\n')
            .map(|line| MarkedLine::of(line, |text| with.set(text, setting)))
            .collect();
        let width = lines.iter().map(|l| l.width).fold(0.0, f64::max);
        let mut items = Vec::new();
        let mut baseline = 0.0;
        for (i, line) in lines.into_iter().enumerate() {
            baseline = i as f64 * PITCH * CAPITAL;
            let indent = match align {
                Align::Start => 0.0,
                Align::Middle => (width - line.width) / 2.0,
                Align::End => width - line.width,
            };
            for piece in line.pieces {
                piece.draw((indent, baseline), self, colour, &mut items);
            }
        }
        let bounds = items.iter().map(Item::bounds).reduce(|a, b| a.union(b));
        let longer = bounds.map_or(0.0, |b| b.width().max(b.height()));
        let level = |px_from, items| Level { px_from, items };
        let levels = vec![level(READABLE * longer, items), level(0.0, Vec::new())];
        Marked {
            fragment: Arc::new(Fragment::new(levels)),
            width,
            drop: baseline,
        }
    }
}

/// A text with markup at font size 1, from the left end of its first baseline
struct Marked {
    fragment: Arc<Fragment>,
    width: f64,
    drop: f64,
}

/// A line of it, its pieces from left to right
struct MarkedLine {
    pieces: Vec<Piece>,
    width: f64,
}

/// A piece of a line in one style
struct Piece {
    block: Arc<TextBlock>,
    style: SpanStyle,
    /// Where it starts in the line, and its width there
    x: f64,
    width: f64,
}

impl MarkedLine {
    fn of(line: &str, mut set: impl FnMut(&str) -> Arc<TextBlock>) -> MarkedLine {
        let mut x = 0.0;
        let pieces = spans(line).into_iter().map(|span| {
            let block = set(&span.text);
            let width = block.width * size_of(span.style);
            let piece = Piece {
                block,
                style: span.style,
                x,
                width,
            };
            x += width;
            piece
        });
        let pieces = pieces.collect();
        MarkedLine { pieces, width: x }
    }
}

/// The size of a piece over that of the text
fn size_of(style: SpanStyle) -> f64 {
    match style {
        SpanStyle::Plain | SpanStyle::Bar => 1.0,
        SpanStyle::Sub | SpanStyle::Super => SCRIPT,
    }
}

impl Piece {
    /// Adds the glyphs, and the bar over them, of a line that starts at `(x, y)`
    fn draw(self, (x, y): (f64, f64), of: &Words<'_>, colour: Color, items: &mut Vec<Item>) {
        let x = x + self.x;
        let below = match self.style {
            SpanStyle::Plain | SpanStyle::Bar => 0.0,
            SpanStyle::Sub => SUB_BELOW,
            SpanStyle::Super => SUPER_BELOW,
        };
        let at = Affine::translate((x, y + below * CAPITAL));
        let transform = at * Affine::scale(size_of(self.style));
        items.push(Item::text(self.block, transform, colour));
        if self.style == SpanStyle::Bar {
            let width = if of.is_bold { BAR_BOLD } else { BAR };
            let slant = if of.is_italic { BAR_SLANT } else { 0.0 };
            let above = y - BAR_ABOVE * CAPITAL;
            let from = x + (slant + BAR_INSET) * CAPITAL;
            let to = x + self.width + (slant - BAR_INSET) * CAPITAL;
            let bar = Line::new((from, above), (to.max(from), above));
            items.push(Item::stroke(bar, Stroke::new(width * CAPITAL), colour));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::model::layout::Pt;

    fn words(text: &str, halign: HAlign, vertical: bool) -> Words<'_> {
        let far = match vertical {
            true => Pt::new(1_270_000, 30_000_000),
            false => Pt::new(30_000_000, 1_270_000),
        };
        Words {
            text,
            height: 1_270_000,
            bbox: Rect::of(Pt::new(0, 0), far),
            vertical,
            halign,
            is_bold: false,
            is_italic: false,
        }
    }

    #[test]
    fn a_text_starts_at_the_end_of_its_box_it_is_aligned_to() {
        let mut with = typesetter().unwrap();
        let mut bounds = |halign, vertical| {
            let item = words("RESET", halign, vertical).set(&mut with, Color32::WHITE);
            item.unwrap().bounds()
        };
        assert!(bounds(HAlign::Left, false).x0.abs() < 1.0);
        assert!((bounds(HAlign::Right, false).x1 - 30e6).abs() < 1.0);
        assert!((bounds(HAlign::Center, false).center().x - 15e6).abs() < 1.0);
        // Reads upwards: it starts at the bottom
        let up = bounds(HAlign::Left, true);
        assert!((up.y1 - 30e6).abs() < 1.0 && up.height() > up.width());
    }

    #[test]
    fn a_text_wider_than_its_box_is_set_smaller() {
        let mut with = typesetter().unwrap();
        let long = "A".repeat(200);
        let item = words(&long, HAlign::Left, false).set(&mut with, Color32::WHITE);
        let bounds = item.unwrap().bounds();
        assert!((bounds.width() - 30e6).abs() < 1.0, "{bounds:?}");
    }

    #[test]
    fn an_empty_text_draws_nothing() {
        let mut with = typesetter().unwrap();
        assert!(
            words(" \n", HAlign::Left, false)
                .set(&mut with, Color32::WHITE)
                .is_none()
        );
    }
}
