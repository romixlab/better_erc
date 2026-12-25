//! The paper with its drawing sheet: the frame, the title block and the pictures of the template (`VIEW-58`).

use super::Picture;
use super::bitmaps::{self, Bitmap};
use crate::views::sheets::inks::paint;
use crate::views::sheets::shapes::{boxed, point, polyline, solid};
use crate::views::sheets::words::Words;
use better_erc::model::drawing_sheet::{LaidItem, LaidSheet};
use better_erc::model::geometry::{Colour, Rect, Text};
use better_erc::model::layout::Pt;
use paint_list::kurbo::{self, Affine};
use paint_list::{Fragment, Item, Level};
use std::collections::HashMap;
use std::sync::Arc;

/// The most pixels of all pictures of a drawing sheet together, so that many small files cannot fill the memory
const SHEET_PIXELS_MAX: u64 = 1 << 25;

/// The pictures of a sheet, each file decoded once however often it is repeated
struct Bitmaps {
    /// By the place of the file in memory, which the laid sheet keeps while they are drawn
    known: HashMap<*const u8, Option<Bitmap>>,
    pixels_left: u64,
}

impl Picture<'_> {
    /// Draws the empty paper with `sheet` on it. Gives what is not as the template has it, a whole line.
    pub(super) fn paper(
        &mut self,
        (width, height): (i64, i64),
        sheet: &LaidSheet,
    ) -> Option<String> {
        let paper = Rect::of(Pt::new(0, 0), Pt::new(width, height));
        self.items
            .push(Item::fill(boxed(paper), paint(self.inks.paper)));
        self.outline(paper, self.inks.page_limit);
        let mut problem = sheet.problem.clone();
        let mut bitmaps = Bitmaps {
            known: HashMap::new(),
            pixels_left: SHEET_PIXELS_MAX,
        };
        let ink = paint(self.inks.worksheet);
        for item in &sheet.items {
            match item {
                LaidItem::Line { a, b, width } => {
                    let line = polyline(&[*a, *b]);
                    self.items.push(Item::stroke(line, solid(*width), ink));
                }
                LaidItem::Rect { rect, width } => {
                    let outline = boxed(*rect);
                    self.items.push(Item::stroke(outline, solid(*width), ink));
                }
                LaidItem::Polygon { points, width } => {
                    let mut outline = polyline(points);
                    outline.close_path();
                    self.items.push(Item::fill(outline.clone(), ink));
                    if *width > 0 {
                        self.items.push(Item::stroke(outline, solid(*width), ink));
                    }
                }
                LaidItem::Text { text, colour, turn } => self.sheet_text(text, *colour, *turn),
                LaidItem::Bitmap { at, scale, png } => match bitmaps.get(png) {
                    Ok(Some(bitmap)) => {
                        let (width, height) = bitmap.size;
                        let size = (width * scale, height * scale);
                        let into = kurbo::Rect::from_center_size(point(*at), size);
                        self.items.push(Item::image(bitmap.picture.clone(), into));
                    }
                    // Told when it was decoded
                    Ok(None) => {}
                    Err(why) => {
                        problem.get_or_insert(format!(
                            "A picture of the drawing sheet does not show: {why}."
                        ));
                    }
                },
            }
        }
        problem
    }

    fn sheet_text(&mut self, text: &Text, colour: Option<Colour>, turn: f64) {
        let ink = self.inks.own(colour, self.inks.worksheet);
        // Narrower or wider than its height asks for: set as wide as usual, then drawn into its box
        let (height, width) = (text.size.0 as f64, text.size.1 as f64);
        let is_stretched = height > 0.0 && width > 0.0 && height != width;
        let stretch = if is_stretched { width / height } else { 1.0 };
        let words = Words {
            bbox: stretched(text, 1.0 / stretch),
            ..Words::from(text)
        };
        let Some(item) = words.set(&mut self.typesetter, ink) else {
            return;
        };
        if turn == 0.0 && !is_stretched {
            self.items.push(item);
            return;
        }
        let level = Level {
            px_from: 0.0,
            items: vec![item],
        };
        // y points down, so a turn to the left is a negative angle
        let at = point(text.at).to_vec2();
        let along = match text.vertical {
            true => Affine::scale_non_uniform(1.0, stretch),
            false => Affine::scale_non_uniform(stretch, 1.0),
        };
        let placed = Affine::translate(at)
            * Affine::rotate(-turn.to_radians())
            * along
            * Affine::translate(-at);
        let fragment = Arc::new(Fragment::new(vec![level]));
        self.items.push(Item::place(fragment, placed));
    }
}

/// The box of a text, `by` times as long in the direction it reads in, from the place it is anchored at
fn stretched(text: &Text, by: f64) -> Rect {
    let long = |from: i64, to: i64| from + ((to - from) as f64 * by).round() as i64;
    let (at, r) = (text.at, text.bbox);
    match text.vertical {
        true => Rect {
            min: Pt::new(r.min.x, long(at.y, r.min.y)),
            max: Pt::new(r.max.x, long(at.y, r.max.y)),
        },
        false => Rect {
            min: Pt::new(long(at.x, r.min.x), r.min.y),
            max: Pt::new(long(at.x, r.max.x), r.max.y),
        },
    }
}

impl Bitmaps {
    /// The picture of a file; `None` for one that failed before, and the reason the first time
    fn get(&mut self, png: &Arc<[u8]>) -> Result<Option<&Bitmap>, String> {
        let key = png.as_ptr();
        if !self.known.contains_key(&key) {
            let decoded = bitmaps::decode(png, self.pixels_left);
            let (bitmap, why) = match decoded {
                Ok(bitmap) => (Some(bitmap), None),
                Err(why) => (None, Some(why)),
            };
            if let Some(bitmap) = &bitmap {
                let (width, height) = bitmap.picture.size();
                let pixels = u64::from(width) * u64::from(height);
                self.pixels_left = self.pixels_left.saturating_sub(pixels);
            }
            self.known.insert(key, bitmap);
            if let Some(why) = why {
                return Err(why);
            }
        }
        Ok(self.known.get(&key).and_then(Option::as_ref))
    }
}
