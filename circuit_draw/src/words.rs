//! The texts of a layout as a layer of their own. They do not depend on the state shown, so a change of the state draws
//! only the picture again.

use crate::layout::{FONT, Layout, TextRole};
use crate::picture::Colours;
use paint_list::kurbo::Affine;
use paint_list::{Align, Item, Layer, Setting, Typesetter};

/// The names and values of a circuit, to draw over its picture. A text that is wider than its room is set smaller.
pub fn words(layout: &Layout, fonts: &mut Typesetter, colours: &Colours) -> Layer {
    let texts = layout.texts.iter().filter(|t| !t.text.trim().is_empty());
    let items = texts.map(|text| {
        let block = fonts.set(&text.text, Setting::default());
        let size = FONT.min(text.width / block.width.max(f64::MIN_POSITIVE));
        let left = match text.align {
            Align::Start => 0.0,
            Align::Middle => block.width * size / 2.0,
            Align::End => block.width * size,
        };
        let colour = match text.role {
            TextRole::Name => colours.frame,
            TextRole::Note => colours.quiet,
        };
        let place = Affine::translate((text.at.x - left, text.at.y)) * Affine::scale(size);
        Item::text(block, place, colour)
    });
    Layer::new(items.collect())
}
