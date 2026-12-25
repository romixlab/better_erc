//! Symbols: a shared fragment for those drawn alike, and the fields of each.

use super::Picture;
use crate::views::sheets::inks::paint;
use crate::views::sheets::shapes::{LINE, area, boxed, outline, point, solid, styled};
use crate::views::sheets::words::Words;
use better_erc::model::geometry::{
    Colour, DrawnPin, DrawnShape, DrawnSymbol, DrawnText, Rect, ShapeFill, Text,
};
use better_erc::model::layout::Pt;
use paint_list::kurbo::{self, Affine, BezPath, Line, Shape};
use paint_list::{Color, Fill, Fragment, Item, Level, Op};
use std::sync::Arc;

/// How much of a part shows that the checked variant leaves out
const LEFT_OUT: f32 = 0.45;
/// The size a symbol needs on the screen for the texts of its pins, and for its lines; a box below, pixels
const WITH_TEXTS: f64 = 24.0;
const WITH_LINES: f64 = 6.0;
/// The width of the cross over a part that is not fitted, nanometres
const CROSS: i64 = 3 * LINE;
/// How far a pin's connection point reaches around it for the size of the cross, nanometres
const PIN_REACH: f64 = 381_000.0;
/// How much of the room the pins take beside the body the cross goes over: along the axis, and at least so much of
/// the other's
const CROSS_ALONG: f64 = 0.6;
const CROSS_ACROSS: f64 = 0.3;

/// What makes two symbols look alike: everything their fragment is made of, relative to where they are
#[derive(PartialEq)]
pub(super) struct Look {
    rotation: i32,
    mirror: Option<char>,
    graphics: Vec<DrawnShape>,
    texts: Vec<DrawnText>,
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
                Some(drawing) => drawing.field_markup(at, field),
                None => Words::from(&field.text).text.to_owned(),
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
        let mut lines = self.body(&look.graphics);
        for pin in &look.pins {
            let line = Line::new(point(pin.at), point(pin.root()));
            lines.push(Item::stroke(line, solid(LINE), paint(self.inks.pin)));
        }
        let mut with_texts = lines.clone();
        with_texts.extend(self.texts(&look));
        let bbox = symbol.outline();
        let bbox = boxed(moved(bbox, symbol.at));
        let has_ground = |g: &DrawnShape| matches!(g.fill, ShapeFill::Background);
        let ground = look.graphics.iter().any(has_ground);
        let ground = ground.then(|| Item::fill(bbox, paint(self.inks.body_fill)));
        let mut small: Vec<Item> = ground.into_iter().collect();
        small.push(Item::stroke(bbox, solid(LINE), paint(ink)));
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

    /// The library graphics: the grounds first, or that of one would hide the lines of another
    fn body(&self, graphics: &[DrawnShape]) -> Vec<Item> {
        let filled = |path: BezPath, colour: Color| {
            Item::new(Op::Fill {
                path,
                // A polyline can cross itself
                rule: Fill::EvenOdd,
                colour,
            })
        };
        let mut items = Vec::new();
        for shape in graphics {
            let ground = match shape.fill {
                ShapeFill::Background => self.inks.body_fill,
                ShapeFill::Colour(own) => self.inks.fill(own),
                ShapeFill::None | ShapeFill::Outline => continue,
            };
            items.push(filled(area(&shape.outline), paint(ground)));
        }
        for shape in graphics {
            let ink = paint(self.inks.own(shape.stroke.colour, self.inks.body));
            if shape.fill == ShapeFill::Outline {
                items.push(filled(area(&shape.outline), ink));
            }
            if shape.stroke.width >= 0 {
                items.push(Item::stroke(
                    outline(&shape.outline),
                    styled(&shape.stroke),
                    ink,
                ));
            }
        }
        items
    }

    /// The texts among the library graphics, and the names and numbers of the pins
    fn texts(&mut self, look: &Look) -> Vec<Item> {
        let inks = self.inks;
        let graphics = look.texts.iter();
        let graphics = graphics.map(|t| (&t.text, inks.own(t.text_colour, inks.body)));
        let of_pins = look.pins.iter().flat_map(|pin| {
            let name = pin.name_text.as_ref().map(|t| (t, inks.pin_name));
            let number = pin.number_text.as_ref().map(|t| (t, inks.pin_number));
            name.into_iter().chain(number)
        });
        let texts = graphics.chain(of_pins);
        let set = texts.filter_map(|(t, ink)| Words::from(t).set(&mut self.typesetter, ink));
        set.collect()
    }

    /// The cross over a part that is not fitted
    pub(super) fn not_fitted(&mut self, symbol: &DrawnSymbol) {
        let Some(r) = crossed(symbol) else { return };
        let mut cross = BezPath::new();
        cross.move_to((r.x0, r.y0));
        cross.line_to((r.x1, r.y1));
        cross.move_to((r.x1, r.y0));
        cross.line_to((r.x0, r.y1));
        let ink = paint(self.inks.not_fitted);
        self.items.push(Item::stroke(cross, solid(CROSS), ink));
    }
}

/// The box whose corners the cross joins, as KiCad finds it: the body, and more where pins stand out of it. `None` for
/// a symbol that shows nothing.
fn crossed(symbol: &DrawnSymbol) -> Option<kurbo::Rect> {
    let graphics = symbol.graphics.iter().map(|g| {
        let half = g.stroke.width.max(0) as f64 / 2.0;
        outline(&g.outline).bounding_box().inflate(half, half)
    });
    let texts = symbol.texts.iter().map(|t| boxed(t.text.bbox));
    let pins = || symbol.pins.iter().filter(|p| !p.hidden);
    let at_point = |p: Pt| kurbo::Rect::from_center_size(point(p), (0.0, 0.0));
    let roots = pins().map(|p| at_point(p.root()));
    let body = graphics.chain(texts).chain(roots);
    let body = body.reduce(|a, b| a.union(b))?;
    let ends = pins().map(|p| at_point(p.at).inflate(PIN_REACH, PIN_REACH));
    let all = ends.fold(body, |a, b| a.union(b));
    let beside = (
        (body.x0 - all.x0).max(all.x1 - body.x1),
        (body.y0 - all.y0).max(all.y1 - body.y1),
    );
    let x = (beside.0 * CROSS_ALONG).max(beside.1 * CROSS_ACROSS);
    let y = (beside.1 * CROSS_ALONG).max(x * CROSS_ACROSS);
    Some(body.inflate(x, y))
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
        let graphic = |g: &DrawnShape| DrawnShape {
            outline: g.outline.map(from),
            ..g.clone()
        };
        let library_text = |t: &DrawnText| DrawnText {
            text: text(&t.text),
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
            graphics: symbol.graphics.iter().map(graphic).collect(),
            texts: symbol.texts.iter().map(library_text).collect(),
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
