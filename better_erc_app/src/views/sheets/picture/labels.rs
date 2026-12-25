//! Labels, and the symbols of sheets with their pins.

use super::Picture;
use crate::views::sheets::inks::paint;
use crate::views::sheets::shapes::{LINE, boxed, flag, solid};
use crate::views::sheets::words::Words;
use better_erc::model::LabelKind;
use better_erc::model::geometry::{DrawnLabel, DrawnSheet, DrawnSheetPin};
use paint_list::Item;

impl Picture<'_> {
    pub(super) fn sheet_symbol(&mut self, symbol: &DrawnSheet) {
        let fill = paint(self.inks.sheet_fill);
        self.items.push(Item::fill(boxed(symbol.rect), fill));
        self.outline(symbol.rect, self.inks.sheet);
        for pin in &symbol.pins {
            self.sheet_pin(pin);
        }
        for field in symbol.fields.iter().filter(|f| !f.hidden) {
            let ink = self
                .inks
                .own(field.text_colour, self.inks.sheet_symbol_field(&field.name));
            self.words(Words::from(&field.text), ink);
        }
    }

    fn sheet_pin(&mut self, pin: &DrawnSheetPin) {
        let theme = self.inks.label(LabelKind::SheetPin);
        let ink = self.inks.own(pin.text_colour, theme);
        let height = pin.text.size.0;
        let size = (height, height / 2);
        let outline = flag(pin.at, pin.side.opposite(), size, &pin.shape);
        self.items
            .push(Item::stroke(outline, solid(LINE), paint(ink)));
        self.words(Words::from(&pin.text), ink);
    }

    pub(super) fn label(&mut self, label: &DrawnLabel) {
        let ink = self
            .inks
            .own(label.text_colour, self.inks.label(label.kind));
        let shape = label.shape.as_deref().unwrap_or_default();
        let (along, across) = match label.runs.is_horizontal() {
            true => (label.bbox.width(), label.bbox.height()),
            false => (label.bbox.height(), label.bbox.width()),
        };
        let height = label.text.size.0;
        let size = match label.kind {
            LabelKind::Global => Some((along, across / 2)),
            LabelKind::Hierarchical => Some((height, height / 2)),
            _ => None,
        };
        if let Some(size) = size {
            let outline = flag(label.at, label.runs, size, shape);
            self.items
                .push(Item::stroke(outline, solid(LINE), paint(ink)));
        }
        self.words(Words::from(&label.text), ink);
    }
}
