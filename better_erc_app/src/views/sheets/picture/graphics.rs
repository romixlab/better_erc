//! Shapes, texts in boxes and tables.

use super::Picture;
use crate::views::sheets::inks::paint;
use crate::views::sheets::shapes::{boxed, graphic, graphic_area, polyline, styled};
use crate::views::sheets::words::Words;
use better_erc::model::geometry::{DrawnGraphic, DrawnTextBox};
use paint_list::Item;

impl Picture<'_> {
    pub(super) fn graphic(&mut self, item: &DrawnGraphic) {
        let path = graphic(&item.kind, &item.points, item.bbox);
        if let Some(fill) = item.fill {
            let fill = paint(self.inks.fill(fill));
            let area = graphic_area(&item.kind, &item.points, item.bbox);
            self.items.push(Item::fill(area, fill));
        }
        let ink = self.inks.own(item.stroke.colour, self.inks.note);
        self.items
            .push(Item::stroke(path, styled(&item.stroke), paint(ink)));
    }

    pub(super) fn rule_area(&mut self, item: &DrawnGraphic) {
        let mut path = polyline(&item.points);
        path.close_path();
        if let Some(fill) = item.fill {
            let fill = paint(self.inks.fill(fill));
            self.items.push(Item::fill(path.clone(), fill));
        }
        let ink = self.inks.own(item.stroke.colour, self.inks.rule_area);
        self.items
            .push(Item::stroke(path, styled(&item.stroke), paint(ink)));
    }

    pub(super) fn text_box(&mut self, item: &DrawnTextBox) {
        let bbox = boxed(item.rect);
        if let Some(fill) = item.fill {
            self.items
                .push(Item::fill(bbox, paint(self.inks.fill(fill))));
        }
        let ink = self.inks.own(item.stroke.colour, self.inks.note);
        self.items
            .push(Item::stroke(bbox, styled(&item.stroke), paint(ink)));
        let ink = self.inks.own(item.text_colour, self.inks.note);
        self.words(Words::from(&item.text), ink);
    }
}
