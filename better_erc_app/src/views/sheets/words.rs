//! The texts of a sheet: in the app's font, fitted to the box that was measured for KiCad's.

use super::inks::paint;
use super::shapes::boxed;
use better_erc::model::geometry::{HAlign, Rect, Text};
use egui::Color32;
use paint_list::kurbo::Affine;
use paint_list::{Align, Item, NoFont, Setting, Typesetter};
use std::f64::consts::FRAC_PI_2;
use ve_theme::{PLEX_MONO, PLEX_SANS, PLEX_SANS_BOLD};

/// The height of a capital over the font size, in the app's font
const CAPITAL: f64 = 0.698;
/// From one line of a text to the next in KiCad, over the height of a capital
const PITCH: f64 = 1.62;

/// A text to draw: its box on the sheet and how it lies in it
#[derive(Clone, Copy, Debug)]
pub(super) struct Words<'a> {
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
            text: &t.text,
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
        let block = with.set(
            self.text,
            Setting {
                is_bold: self.is_bold,
                is_italic: self.is_italic,
                align,
            },
        );
        let bbox = boxed(self.bbox);
        let (room, turn) = match self.vertical {
            true => (bbox.height(), -FRAC_PI_2),
            false => (bbox.width(), 0.0),
        };
        let height = self.height as f64 / CAPITAL;
        let size = height.min(room / block.width.max(f64::EPSILON));
        let width = block.width * size;
        let x = match align {
            Align::Start => -room / 2.0,
            Align::Middle => -width / 2.0,
            Align::End => room / 2.0 - width,
        };
        // The capitals of the first line to the baseline of the last, in the middle of the box
        let y = (CAPITAL - block.drop) / 2.0 * size;
        let turned = match self.vertical {
            true => Affine::rotate(turn),
            // Exactly upright, so that a small text can be fitted to the pixel rows
            false => Affine::IDENTITY,
        };
        let transform = Affine::translate(bbox.center().to_vec2())
            * turned
            * Affine::translate((x, y))
            * Affine::scale(size);
        Some(Item::text(block, transform, paint(colour)))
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
