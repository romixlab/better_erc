//! Symbols: a shared fragment for those drawn alike, and the fields of each.

use super::Picture;
use crate::views::sheets::inks::paint;
use crate::views::sheets::shapes::{LINE, boxed, point, polyline, solid};
use crate::views::sheets::words::Words;
use better_erc::model::geometry::{Colour, Dir, DrawnPin, DrawnSymbol, HAlign, Rect, Shape, Text};
use better_erc::model::layout::Pt;
use egui::Color32;
use paint_list::kurbo::{Affine, Circle, Line};
use paint_list::{Fragment, Item, Level, Op};
use std::sync::Arc;

/// How much of a part shows that the checked variant leaves out
const LEFT_OUT: f32 = 0.45;
/// The size a symbol needs on the screen for the texts of its pins, and for its lines; a box below, pixels
const WITH_TEXTS: f64 = 24.0;
const WITH_LINES: f64 = 6.0;

/// What makes two symbols look alike: everything their fragment is made of, relative to where they are
#[derive(PartialEq)]
pub(super) struct Look {
    rotation: i32,
    mirror: Option<char>,
    shapes: Vec<Shape>,
    colour: Option<Colour>,
    pins: Vec<DrawnPin>,
}

/// The fragments of one library symbol's unit, by what each looks like
pub(super) type Looks = Vec<(Look, Arc<Fragment>)>;

impl<'a> Picture<'a> {
    pub(super) fn symbol(&mut self, at: usize, symbol: &'a DrawnSymbol) {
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
            let ink = self
                .inks
                .own(field.text_colour, self.inks.symbol_field(&field.name));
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
            lines.push(Item::stroke(line, solid(LINE), paint(self.inks.pin)));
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
        let texts = [
            (&pin.name, pin.name_box, self.inks.pin_name),
            (&pin.number, pin.number_box, self.inks.pin_number),
        ];
        // KiCad writes `~` for no name
        let named = texts.into_iter().filter(|(text, ..)| *text != "~");
        let shown = named.filter_map(|(t, b, ink)| Some((t, b?, ink)));
        let set = shown.filter_map(|(text, bbox, ink)| {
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
            words.set(&mut self.typesetter, ink)
        });
        set.collect()
    }
}

impl Look {
    fn of(symbol: &DrawnSymbol) -> Look {
        let by = symbol.at;
        let from = |p: Pt| Pt::new(p.x - by.x, p.y - by.y);
        let pins = symbol.pins.iter().filter(|p| !p.hidden);
        let text = |t: &Text| Text {
            at: from(t.at),
            bbox: moved(t.bbox, by),
            ..t.clone()
        };
        let pin = |p: &DrawnPin| DrawnPin {
            at: from(p.at),
            name_box: p.name_box.map(|b| moved(b, by)),
            number_box: p.number_box.map(|b| moved(b, by)),
            name_text: p.name_text.as_ref().map(text),
            number_text: p.number_text.as_ref().map(text),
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
