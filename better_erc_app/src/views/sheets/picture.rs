//! A sheet as a display list, in nanometres: the paper, what is drawn on it from the back to the front, and the title
//! block. Symbols drawn alike share one fragment, with less in it the smaller it is on the screen.

use super::inks::{Inks, paint};
use super::shapes::{LINE, boxed, flag, graphic, point, polyline, solid, styled};
use super::words::{self, Words};
use better_erc::model::LabelKind;
use better_erc::model::geometry::{
    Colour, Dir, DrawnGraphic, DrawnLabel, DrawnPin, DrawnSheet, DrawnSheetPin, DrawnSymbol,
    DrawnTextBox, DrawnWire, HAlign, Rect, Shape, SheetGeometry,
};
use better_erc::model::layout::Pt;
use better_erc::workspace::query::SheetDrawing;
use egui::Color32;
use paint_list::kurbo::{Affine, Circle, Line};
use paint_list::{Fragment, Item, Layer, Level, NoFont, Op, Typesetter};
use std::collections::HashMap;
use std::sync::Arc;

/// The width of a bus in KiCad's default settings, nanometres
const BUS: i64 = 304_800;
/// The radius of a junction's dot, nanometres
const JUNCTION: f64 = 457_200.0;
/// How far the cross of a no-connect flag reaches from its centre, nanometres
const NO_CONNECT: i64 = 609_600;
/// The margin between the paper and its frame, nanometres
const MARGIN: i64 = 10_000_000;
/// The title block: its width, the height of a line and of its letters, nanometres
const BLOCK: i64 = 108_000_000;
const BLOCK_LINE: i64 = 5_000_000;
const BLOCK_TEXT: i64 = 1_800_000;
/// How much of a part shows that the checked variant leaves out
const LEFT_OUT: f32 = 0.45;
/// The size a symbol needs on the screen for the texts of its pins, and for its lines; a box below, pixels
const WITH_TEXTS: f64 = 24.0;
const WITH_LINES: f64 = 6.0;

/// The sheet as a layer
pub(super) fn of(drawing: &SheetDrawing, inks: &Inks) -> Result<Layer, NoFont> {
    let geometry = drawing.geometry();
    let mut picture = Picture::new(geometry, inks)?;
    picture.drawing = Some(drawing);
    picture.paper(geometry, &drawing.sheet.name);
    picture.draw();
    Ok(Layer::new(picture.items))
}

/// What is drawn on a sheet, without the paper, its texts as the file has them
pub(super) fn loose(geometry: &SheetGeometry, inks: &Inks) -> Result<Vec<Item>, NoFont> {
    let mut picture = Picture::new(geometry, inks)?;
    picture.draw();
    Ok(picture.items)
}

/// What makes two symbols look alike: everything their fragment is made of, relative to where they are
#[derive(PartialEq)]
struct Look {
    rotation: i32,
    mirror: Option<char>,
    shapes: Vec<Shape>,
    colour: Option<Colour>,
    pins: Vec<DrawnPin>,
}

/// The fragments of one library symbol's unit, by what each looks like
type Looks = Vec<(Look, Arc<Fragment>)>;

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
            self.items.push(Item::fill(dot, paint(wire)));
        }
        for at in &sheet.no_connects {
            self.no_connect(*at);
        }
        for label in &sheet.labels {
            self.label(label);
        }
        for text in &sheet.texts {
            let ink = self.inks.own(text.text_colour, self.inks.quiet);
            self.words(Words::from(&text.text), ink);
        }
    }

    fn words(&mut self, words: Words<'_>, ink: Color32) {
        self.items.extend(words.set(&mut self.typesetter, ink));
    }

    fn outline(&mut self, r: Rect, ink: Color32) {
        self.items
            .push(Item::stroke(boxed(r), solid(LINE), paint(ink)));
    }

    fn line(&mut self, wire: &DrawnWire, width: i64, theme: Color32) {
        let ink = self.inks.own(wire.stroke.colour, theme);
        let stroke = better_erc::model::geometry::Stroke {
            width,
            ..wire.stroke.clone()
        };
        let line = Line::new(point(wire.a), point(wire.b));
        self.items
            .push(Item::stroke(line, styled(&stroke), paint(ink)));
    }

    fn paper(&mut self, sheet: &SheetGeometry, name: &str) {
        let (width, height) = sheet.paper_size;
        let paper = Rect::of(Pt::new(0, 0), Pt::new(width, height));
        self.items
            .push(Item::fill(boxed(paper), paint(self.inks.paper)));
        self.outline(paper, self.inks.frame);
        let frame = paper.grown(-MARGIN);
        self.outline(frame, self.inks.frame);

        let block = &sheet.title_block;
        let rev = match block.rev.as_str() {
            "" => String::new(),
            rev => format!("Rev {rev}"),
        };
        let comments = block.comments.iter().map(|(_, text)| text.clone());
        let mut lines: Vec<String> = comments.collect();
        lines.extend([
            block.company.clone(),
            block.title.clone(),
            format!("{}   {}", block.date, rev).trim().to_owned(),
            format!("Sheet: {name}   File: {}", sheet.file),
        ]);
        lines.retain(|l| !l.is_empty());
        let top = frame.max.y - BLOCK_LINE * lines.len() as i64;
        let left = frame.max.x - BLOCK;
        self.outline(Rect::of(Pt::new(left, top), frame.max), self.inks.frame);
        for (i, line) in lines.iter().enumerate() {
            let middle = top + BLOCK_LINE * i as i64 + BLOCK_LINE / 2;
            let words = Words {
                text: line,
                height: BLOCK_TEXT,
                bbox: Rect::of(
                    Pt::new(left + BLOCK_TEXT, middle - BLOCK_TEXT / 2),
                    Pt::new(frame.max.x - BLOCK_TEXT, middle + BLOCK_TEXT / 2),
                ),
                vertical: false,
                halign: HAlign::Left,
                is_bold: false,
                is_italic: false,
            };
            self.words(words, self.inks.quiet);
        }
    }

    fn graphic(&mut self, item: &DrawnGraphic) {
        let path = graphic(&item.kind, &item.points, item.bbox);
        if let Some(fill) = item.fill {
            let fill = paint(self.inks.fill(fill));
            self.items.push(Item::fill(path.clone(), fill));
        }
        let ink = self.inks.own(item.stroke.colour, self.inks.quiet);
        self.items
            .push(Item::stroke(path, styled(&item.stroke), paint(ink)));
    }

    fn text_box(&mut self, item: &DrawnTextBox) {
        let bbox = boxed(item.rect);
        if let Some(fill) = item.fill {
            self.items
                .push(Item::fill(bbox, paint(self.inks.fill(fill))));
        }
        let ink = self.inks.own(item.stroke.colour, self.inks.quiet);
        self.items
            .push(Item::stroke(bbox, styled(&item.stroke), paint(ink)));
        let ink = self.inks.own(item.text_colour, self.inks.quiet);
        self.words(Words::from(&item.text), ink);
    }

    fn sheet_symbol(&mut self, symbol: &DrawnSheet) {
        let fill = paint(self.inks.body_fill);
        self.items.push(Item::fill(boxed(symbol.rect), fill));
        self.outline(symbol.rect, self.inks.sheet);
        for pin in &symbol.pins {
            self.sheet_pin(pin);
        }
        for field in symbol.fields.iter().filter(|f| !f.hidden) {
            let ink = self.inks.own(field.text_colour, self.inks.sheet);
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

    fn symbol(&mut self, at: usize, symbol: &'a DrawnSymbol) {
        let opacity = match self.drawing.is_some_and(|d| d.is_left_out(at)) {
            true => LEFT_OUT,
            false => 1.0,
        };
        let fragment = self.fragment(symbol);
        self.items.push(Item::new(Op::Place {
            fragment,
            transform: Affine::translate(point(symbol.at).to_vec2()),
            opacity,
        }));
        for field in symbol.fields.iter().filter(|f| !f.hidden) {
            let text = match self.drawing {
                Some(drawing) => drawing.field_text(at, field),
                None => field.text.text.as_str().into(),
            };
            let words = Words {
                text: &text,
                ..Words::from(&field.text)
            };
            let ink = self.inks.own(field.text_colour, self.inks.text);
            self.words(words, ink.gamma_multiply(opacity));
        }
    }

    /// The body and the pins of a symbol, relative to its place; the same fragment for symbols that look alike
    fn fragment(&mut self, symbol: &'a DrawnSymbol) -> Arc<Fragment> {
        let look = Look::of(symbol);
        let key = (symbol.lib_id.as_str(), symbol.unit);
        let mut known = self.symbols.get(&key).into_iter().flatten();
        if let Some((_, fragment)) = known.find(|(l, _)| *l == look) {
            return Arc::clone(fragment);
        }
        let ink = self.inks.own(symbol.colour, self.inks.body);
        let mut lines = body(&look.shapes, (ink, self.inks.body_fill));
        for pin in &look.pins {
            let line = Line::new(point(pin.at), point(pin.root()));
            lines.push(Item::stroke(line, solid(LINE), paint(self.inks.body)));
        }
        let mut with_texts = lines.clone();
        for pin in &look.pins {
            let texts = self.pin_texts(pin);
            with_texts.extend(texts);
        }
        let bbox = symbol.outline();
        let bbox = boxed(moved(bbox, symbol.at));
        let small = vec![
            Item::fill(bbox, paint(self.inks.body_fill)),
            Item::stroke(bbox, solid(LINE), paint(ink)),
        ];
        let level = |px_from, items| Level { px_from, items };
        let fragment = Arc::new(Fragment::new(vec![
            level(WITH_TEXTS, with_texts),
            level(WITH_LINES, lines),
            level(0.0, small),
        ]));
        let alike = self.symbols.entry(key).or_default();
        alike.push((look, Arc::clone(&fragment)));
        fragment
    }

    fn pin_texts(&mut self, pin: &DrawnPin) -> Vec<Item> {
        let vertical = matches!(pin.outward, Dir::Up | Dir::Down);
        let texts = [(&pin.name, pin.name_box), (&pin.number, pin.number_box)];
        // KiCad writes `~` for no name
        let named = texts.into_iter().filter(|(text, _)| *text != "~");
        let shown = named.filter_map(|(t, b)| Some((t, b?)));
        let set = shown.filter_map(|(text, bbox)| {
            let words = Words {
                text,
                height: if vertical {
                    bbox.width()
                } else {
                    bbox.height()
                },
                bbox,
                vertical,
                halign: HAlign::Center,
                is_bold: false,
                is_italic: false,
            };
            words.set(&mut self.typesetter, self.inks.quiet)
        });
        set.collect()
    }

    fn no_connect(&mut self, at: Pt) {
        let corner = |x: i64, y: i64| Pt::new(at.x + x * NO_CONNECT, at.y + y * NO_CONNECT);
        let mut cross = polyline(&[corner(-1, -1), corner(1, 1)]);
        cross.extend(polyline(&[corner(-1, 1), corner(1, -1)]));
        let ink = paint(self.inks.quiet);
        self.items.push(Item::stroke(cross, solid(LINE), ink));
    }

    fn label(&mut self, label: &DrawnLabel) {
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

impl Look {
    fn of(symbol: &DrawnSymbol) -> Look {
        let by = symbol.at;
        let from = |p: Pt| Pt::new(p.x - by.x, p.y - by.y);
        let pins = symbol.pins.iter().filter(|p| !p.hidden);
        let pin = |p: &DrawnPin| DrawnPin {
            at: from(p.at),
            name_box: p.name_box.map(|b| moved(b, by)),
            number_box: p.number_box.map(|b| moved(b, by)),
            ..p.clone()
        };
        Look {
            rotation: symbol.rotation,
            mirror: symbol.mirror,
            shapes: symbol.shapes.iter().map(|s| s.map(from)).collect(),
            colour: symbol.colour,
            pins: pins.map(pin).collect(),
        }
    }
}

/// The box as seen from `origin`
fn moved(r: Rect, origin: Pt) -> Rect {
    let from = |p: Pt| Pt::new(p.x - origin.x, p.y - origin.y);
    Rect::of(from(r.min), from(r.max))
}

fn body(shapes: &[Shape], (ink, fill): (Color32, Color32)) -> Vec<Item> {
    let mut items = Vec::new();
    // The boxes first, or the ground of one would hide the lines in it
    for shape in shapes {
        if let Shape::Box(r) = shape {
            items.push(Item::fill(boxed(*r), paint(fill)));
        }
    }
    for shape in shapes {
        let (line, ink) = (solid(LINE), paint(ink));
        items.push(match shape {
            Shape::Box(r) => Item::stroke(boxed(*r), line, ink),
            Shape::Disc { centre, radius } => {
                Item::stroke(Circle::new(point(*centre), *radius as f64), line, ink)
            }
            Shape::Line { a, b } => Item::stroke(Line::new(point(*a), point(*b)), line, ink),
            Shape::Area { points } => {
                let mut path = polyline(points);
                path.close_path();
                Item::stroke(path, line, ink)
            }
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::scene::SheetScene;
    use crate::views::sheets::support::{PARTS, REPEATED, inks, scene};
    use egui::Theme;
    use paint_list::View;
    use paint_vello::Cpu;

    /// Compares a part of a sheet with its picture in `tests/snapshots`; `width` in pixels
    fn compare(scene: &SheetScene, shown: paint_list::kurbo::Rect, width: u16, name: &str) {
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
