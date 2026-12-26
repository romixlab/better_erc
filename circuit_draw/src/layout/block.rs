//! An element without a symbol of its own: a box with its terminals by name, its supplies above and its grounds below.

use super::gather::{Element, Gathered};
use super::pen::Pen;
use super::place::{BOX_TOP, GAP, LEAD, PITCH, SIGN};
use super::{FONT, LINE, TextRole, widest, width_of};
use paint_list::Align;
use paint_list::kurbo::{Point, Rect, Size};

/// How a box is laid out
pub(super) struct Block<'a> {
    pub size: Size,
    /// The room of the names of its terminals on each side
    left: f64,
    right: f64,
    /// Between two supplies or grounds
    rail_pitch: f64,
    /// The terminals at the left, at the right, and at a supply or a ground
    ends: [&'a [usize]; 3],
    /// The lines of its own name
    names: Vec<String>,
}

impl<'a> Block<'a> {
    pub(super) fn of(
        of: &Gathered,
        element: &Element,
        ends: [&'a [usize]; 3],
        names: Vec<String>,
    ) -> Block<'a> {
        let [left, right, rails] = ends;
        let side = |ends: &[usize]| {
            let names = ends.iter().map(|e| width_of(&element.ends[*e].name));
            names.fold(0.0, f64::max) + 2.0 * GAP
        };
        let label = |end: &usize| width_of(&of.nets[element.ends[*end].net].label);
        let rail_pitch = rails.iter().map(label).fold(PITCH, f64::max) + GAP;
        let (left_width, right_width) = (side(left), side(right));
        let inside = left_width + widest(&names) + right_width;
        let lines = left.len().max(right.len()).max(1);
        let texts = names.len() as f64 * LINE;
        let height = (2.0 * BOX_TOP + (lines - 1) as f64 * PITCH).max(texts + 2.0 * GAP);
        Block {
            size: Size::new(inside.max(rail_pitch * rails.len() as f64), height),
            left: left_width,
            right: right_width,
            rail_pitch,
            ends,
            names,
        }
    }

    /// Draws it with its middle at `at` on its first line. Gives how far down it goes, its signs too.
    pub(super) fn draw(&self, pen: &mut Pen<'_>, element: &Element, at: Point) -> f64 {
        let [left_ends, right_ends, rails] = self.ends;
        let (left, top) = (at.x - self.size.width / 2.0, at.y - BOX_TOP);
        let rect = Rect::from_origin_size((left, top), self.size);
        let ends = (Point::new(left, at.y), Point::new(rect.x1, at.y));
        pen.element(element, rect, ends);
        let middle = (left + self.left + rect.x1 - self.right) / 2.0;
        let first = rect.center().y - self.names.len() as f64 * LINE / 2.0 + 0.8 * FONT;
        for (i, name) in self.names.iter().enumerate() {
            let y = first + i as f64 * LINE;
            pen.text(name, (middle, y), Align::Middle, TextRole::Name);
        }
        let sides = [
            (left_ends, rect.x0 + GAP / 2.0, Align::Start),
            (right_ends, rect.x1 - GAP / 2.0, Align::End),
        ];
        for (ends, x, align) in sides {
            for (line, end) in ends.iter().enumerate() {
                let y = at.y + line as f64 * PITCH + 0.3 * FONT;
                pen.text(&element.ends[*end].name, (x, y), align, TextRole::Note);
            }
        }
        let mut has_below = false;
        for (i, end) in rails.iter().enumerate() {
            let net = element.ends[*end].net;
            let is_below = pen.is_below(net);
            has_below |= is_below;
            let x = left + self.rail_pitch * (i as f64 + 0.5);
            let (edge, far) = match is_below {
                true => (rect.y1, rect.y1 + LEAD),
                false => (rect.y0, rect.y0 - LEAD),
            };
            pen.wire(net, (x, edge), (x, far));
            pen.sign(net, Point::new(x, far), x, !is_below);
        }
        rect.y1 + if has_below { LEAD + SIGN } else { 0.0 }
    }

    /// How wide it is inside without its own name
    pub(super) fn inside(&self) -> f64 {
        self.left + self.right
    }

    /// How far it goes above and below its first line, with its signs
    pub(super) fn room(&self, pen: &Pen<'_>, element: &Element) -> (f64, f64) {
        let sign = |is_below| {
            let mut nets = self.ends[2].iter().map(|e| element.ends[*e].net);
            let has_one = nets.any(|n| pen.is_below(n) == is_below);
            if has_one { LEAD + SIGN } else { 0.0 }
        };
        (
            BOX_TOP + sign(false),
            self.size.height - BOX_TOP + sign(true),
        )
    }
}
