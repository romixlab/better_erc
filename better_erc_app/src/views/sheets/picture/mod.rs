//! A sheet as a display list, in nanometres: the paper, what is drawn on it from the back to the front, and the title
//! block. Symbols drawn alike share one fragment, with less in it the smaller it is on the screen.

mod bitmaps;
#[cfg(test)]
mod end_to_end;
mod graphics;
mod labels;
#[cfg(test)]
mod look;
mod paper;
mod symbols;
mod wires;

use super::inks::{Inks, paint};
use super::shapes::{LINE, boxed, point, solid};
use super::words::{self, Words};
use better_erc::model::geometry::{Rect, SheetGeometry};
use better_erc::workspace::query::SheetDrawing;
use egui::Color32;
use paint_list::kurbo::Circle;
use paint_list::{Item, Layer, NoFont, Typesetter};
use std::collections::HashMap;
use symbols::Looks;

/// The width of a bus in KiCad's default settings, nanometres
const BUS: i64 = 304_800;
/// The radius of a junction's dot, nanometres
const JUNCTION: f64 = 457_200.0;

/// A sheet ready to be shown
pub(super) struct Drawn {
    pub(super) layer: Layer,
    /// What of its drawing sheet is not as the template has it, a whole line
    pub(super) problem: Option<String>,
}

/// The sheet as a layer
pub(super) fn of(drawing: &SheetDrawing, inks: &Inks) -> Result<Drawn, NoFont> {
    let geometry = drawing.geometry();
    let mut picture = Picture::new(geometry, inks)?;
    picture.drawing = Some(drawing);
    let problem = picture.paper(geometry.paper_size, &drawing.drawing_sheet(&today()));
    picture.draw();
    Ok(Drawn {
        layer: Layer::new(picture.items),
        problem,
    })
}

/// Today as KiCad writes it (`2026-12-25`)
fn today() -> String {
    jiff::Zoned::now().date().to_string()
}

/// What is drawn on a sheet, without the paper, its texts as the file has them
pub(super) fn loose(geometry: &SheetGeometry, inks: &Inks) -> Result<Vec<Item>, NoFont> {
    let mut picture = Picture::new(geometry, inks)?;
    picture.draw();
    Ok(picture.items)
}

struct Picture<'a> {
    geometry: &'a SheetGeometry,
    /// What the design says of the symbols; without it they are as the file has them
    drawing: Option<&'a SheetDrawing>,
    inks: &'a Inks,
    typesetter: Typesetter,
    /// The fragments made so far, by the library symbol and its unit
    symbols: HashMap<(&'a str, u32), Looks>,
    items: Vec<Item>,
}

impl<'a> Picture<'a> {
    fn new(geometry: &'a SheetGeometry, inks: &'a Inks) -> Result<Self, NoFont> {
        Ok(Self {
            geometry,
            drawing: None,
            inks,
            typesetter: words::typesetter()?,
            symbols: HashMap::new(),
            items: Vec::new(),
        })
    }

    fn draw(&mut self) {
        let sheet = self.geometry;
        for item in &sheet.graphics {
            self.graphic(item);
        }
        for item in &sheet.rule_areas {
            self.rule_area(item);
        }
        let cells = sheet.tables.iter().flat_map(|t| &t.cells);
        for item in sheet.text_boxes.iter().chain(cells) {
            self.text_box(item);
        }
        for symbol in &sheet.sheets {
            self.sheet_symbol(symbol);
        }
        for (i, symbol) in sheet.symbols.iter().enumerate() {
            self.symbol(i, symbol);
        }
        let wire = self.inks.wire;
        for item in &sheet.wires {
            self.line(item, item.stroke.width, wire);
        }
        for item in &sheet.buses {
            self.line(item, item.stroke.width.max(BUS), self.inks.bus);
        }
        for item in &sheet.bus_entries {
            self.line(item, item.stroke.width, wire);
        }
        for at in &sheet.junctions {
            let dot = Circle::new(point(*at), JUNCTION);
            let ink = match sheet.buses.iter().any(|b| wires::is_on(b, *at)) {
                true => self.inks.bus_junction,
                false => self.inks.junction,
            };
            self.items.push(Item::fill(dot, paint(ink)));
        }
        for at in &sheet.no_connects {
            self.no_connect(*at);
        }
        for label in &sheet.labels {
            self.label(label);
        }
        for text in &sheet.texts {
            let ink = self.inks.own(text.text_colour, self.inks.note);
            self.words(Words::from(&text.text), ink);
        }
        let left_out = |i: &usize| self.drawing.is_some_and(|d| d.is_left_out(*i));
        let left_out: Vec<_> = (0..sheet.symbols.len()).filter(left_out).collect();
        for i in left_out {
            self.not_fitted(&sheet.symbols[i]);
        }
    }

    fn words(&mut self, words: Words<'_>, ink: Color32) {
        self.items.extend(words.set(&mut self.typesetter, ink));
    }

    fn outline(&mut self, r: Rect, ink: Color32) {
        self.items
            .push(Item::stroke(boxed(r), solid(LINE), paint(ink)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::scene::SheetScene;
    use crate::views::sheets::support::{PARTS, REPEATED, inks, scene};
    use better_erc::model::geometry::HAlign;
    use better_erc::model::layout::Pt;
    use egui::Theme;
    use paint_list::kurbo::Affine;
    use paint_list::{Op, View};
    use paint_vello::Cpu;
    use std::sync::Arc;

    /// Compares a part of a sheet with its picture in `tests/snapshots`; `width` in pixels
    pub(super) fn compare(
        scene: &SheetScene,
        shown: paint_list::kurbo::Rect,
        width: u16,
        name: &str,
    ) {
        let scale = f64::from(width) / shown.width();
        let height = (shown.height() * scale).round() as u16;
        let to_px = Affine::scale(scale) * Affine::translate(-shown.origin().to_vec2());
        let view = View::new((width, height), to_px);
        compare_layer((&scene.picture, &scene.inks), &view, (width, height), name);
    }

    fn compare_layer(
        (layer, inks): (&Layer, &Inks),
        view: &View,
        (width, height): (u16, u16),
        name: &str,
    ) {
        let drawn = Cpu::new().picture(view, paint(inks.ground), &[layer]);
        let pixels = drawn.unwrap();
        let picture = image::RgbaImage::from_raw(width.into(), height.into(), pixels.rgba);
        egui_kittest::image_snapshot(&picture.unwrap(), name);
    }

    #[test]
    fn a_sheet_in_both_themes() {
        for (theme, name) in [(Theme::Dark, "sheet_dark"), (Theme::Light, "sheet_light")] {
            let scene = scene(REPEATED, "Clamp B", theme);
            compare(&scene, scene.bounds(), 1200, name);
        }
    }

    /// The parts of the sheet, large enough for every text
    #[test]
    fn a_sheet_from_near() {
        let scene = scene(PARTS, PARTS, Theme::Dark);
        let items = scene.drawing.items().iter();
        let bodies = items.filter(|i| i.symbol.is_some()).map(|i| i.rect);
        let around = bodies.reduce(|a, b| a.union(b)).unwrap().grown(2_540_000);
        compare(&scene, boxed(around), 1200, "sheet_near");
    }

    /// How well a text reads at the sizes a zoom gives it, on a whole pixel row and beside one
    #[test]
    fn texts_from_small_to_large() {
        let inks = inks(Theme::Dark);
        let mut typesetter = words::typesetter().unwrap();
        let mut top = 8;
        let mut lines = Vec::new();
        for height in [6, 8, 10, 12, 14, 18, 24, 32, 48] {
            let text = format!("{height} px: R501 10k SDA1_3V3 +3.3V");
            let width = text.chars().count() as i64 * height * 3 / 5;
            let bbox = Rect {
                min: Pt::new(8, top),
                max: Pt::new(8 + width, top + height),
            };
            let words = Words {
                text: &text,
                height,
                bbox,
                vertical: false,
                halign: HAlign::Left,
                is_bold: false,
                is_italic: false,
            };
            lines.extend(words.set(&mut typesetter, inks.text));
            top += height * 3 / 2 + 1;
        }
        let size = (1000, top as u16);
        let view = View::new(size, Affine::translate((0.0, 0.5)));
        compare_layer((&Layer::new(lines), &inks), &view, size, "sheet_text_sizes");
    }

    #[test]
    fn symbols_that_look_alike_share_what_is_drawn() {
        let scene = scene(PARTS, PARTS, Theme::Dark);
        let placed = scene.picture.items().iter().filter_map(|i| match i.op() {
            Op::Place { fragment, .. } => Some(Arc::as_ptr(fragment)),
            _ => None,
        });
        let placed: Vec<_> = placed.collect();
        let mut own = placed.clone();
        own.sort_unstable();
        own.dedup();
        assert!(
            own.len() < placed.len(),
            "{} of {}",
            own.len(),
            placed.len()
        );
    }
}
