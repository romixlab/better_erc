//! The rungs from the top to the bottom, and what is drawn in each.

use super::across::{Across, Lines, Part, PinLabel, rail_width};
use super::{Ladder, Rung};
use crate::layout::pen::Pen;
use crate::layout::place::{GAP, HALF, LEAD, PITCH, REACH, SIGN};
use crate::layout::{FONT, LINE, Layout, Side, TextRole};
use paint_list::Align;
use paint_list::kurbo::{Point, Rect};

/// From an element's line to a sign above or below its symbol
const FAR_LEAD: f64 = 3.0;
/// The line of a supply's or a ground's pin into the frame
const STUB: f64 = 2.54;
/// From a line to the text over it
const OVER: f64 = 0.5;

/// A rung with everything whose size depends on its room
struct Shape {
    /// From its first line to its top and to its bottom
    above: f64,
    below: f64,
    /// Texts of the element, above and below; those of a box are inside it
    names: Lines,
    notes: Lines,
    pins: Vec<PinLabel>,
    header: Vec<String>,
}

impl Ladder<'_> {
    pub(super) fn draw(&self, across: &Across) -> Layout {
        let mut pen = Pen::new(self.of);
        let shapes: Vec<Shape> = (0..self.rungs.len())
            .map(|rung| self.shape(across, &pen, rung))
            .collect();
        let edge = |is_below| match self.rail_labels(is_below, across.width).is_empty() {
            true => GAP,
            false => STUB + GAP,
        };
        let mut y = edge(false);
        let mut lines = Vec::new();
        for shape in &shapes {
            lines.push(y + shape.above);
            y += shape.above + shape.below + GAP;
        }
        let height = y - GAP + edge(true);
        pen.out.frame = Rect::new(0.0, 0.0, across.width, height);
        for (rung, shape) in shapes.iter().enumerate() {
            self.rung(&mut pen, across, (rung, lines[rung]), shape);
        }
        // The lines from rung to rung
        for (net, own) in self.lines.iter().enumerate() {
            if let (Some(first), Some(last)) = (own.first(), own.last()) {
                let y = |(rung, line): (usize, usize)| lines[rung] + line as f64 * PITCH;
                let x = across.tracks[net];
                pen.wire(net, (x, y(*first)), (x, y(*last)));
            }
        }
        self.rail_pins(&mut pen, Side::Top);
        self.rail_pins(&mut pen, Side::Bottom);
        pen.finish()
    }

    fn shape(&self, across: &Across, pen: &Pen<'_>, rung: usize) -> Shape {
        let own = &self.rungs[rung];
        let x = self.x(across, rung);
        let mut shape = Shape {
            above: 0.0,
            below: GAP / 2.0,
            names: self.texts(across, (rung, x), Part::Above, &[]),
            notes: self.texts(across, (rung, x), Part::Above, &[]),
            pins: self.pin_labels(across, rung),
            header: Vec::new(),
        };
        if let Rung::Header(repeat) = own {
            shape.header = self.header_lines(across, rung, *repeat);
            shape.above = FONT + GAP / 2.0;
            shape.below += (shape.header.len() - 1) as f64 * LINE;
            return shape;
        }
        if let Rung::Name { .. } = own {
            shape.above = LINE;
        }
        if let Some(element) = self.element(own) {
            let last = self.last_line(own);
            shape.notes = self.texts(across, (rung, x), Part::Below(last), &element.notes);
            if let Some(block) = self.block(own, self.column_width(across, own)) {
                (shape.above, shape.below) = block.room(pen, element);
            } else {
                shape.names = self.texts(across, (rung, x), Part::Above, &element.names);
                (shape.above, shape.below) = (HALF, HALF);
            }
        }
        for (net, is_left) in signs(own) {
            let sign = self.sign(across, (rung, x), (net, is_left));
            let room = SIGN + if sign.is_far { FAR_LEAD } else { LEAD };
            let side = match pen.is_below(net) {
                true => &mut shape.below,
                false => &mut shape.above,
            };
            *side = side.max(room);
        }
        for label in shape.pins.iter().filter(|l| l.line == 0) {
            shape.above = shape.above.max(label.lines.len() as f64 * LINE);
        }
        shape.above += shape.names.lines.len() as f64 * LINE;
        shape.below += shape.notes.lines.len() as f64 * LINE;
        shape
    }

    fn column_width(&self, across: &Across, rung: &Rung) -> f64 {
        match rung {
            Rung::Element { ends, .. } => across.columns[ends.column].1,
            _ => 0.0,
        }
    }

    fn rung(&self, pen: &mut Pen<'_>, across: &Across, (rung, y): (usize, f64), shape: &Shape) {
        let own = &self.rungs[rung];
        let at = Point::new(self.x(across, rung), y);
        match own {
            Rung::Header(repeat) => {
                let x = self.header_room(across, rung).from;
                let repeat = &self.of.repeats[*repeat];
                pen.header(repeat, &shape.header, Point::new(x, y));
            }
            Rung::Element { element, ends } => {
                let element = &self.of.elements[*element];
                let half = match self.block(own, self.column_width(across, own)) {
                    Some(block) => {
                        block.draw(pen, element, at);
                        block.size.width / 2.0
                    }
                    None => {
                        pen.lying(element, at, ends.left.first() == Some(&0));
                        REACH
                    }
                };
                for (list, end) in [(&ends.left, at.x - half), (&ends.right, at.x + half)] {
                    for (line, terminal) in list.iter().enumerate() {
                        let net = element.ends[*terminal].net;
                        let y = y + line as f64 * PITCH;
                        pen.wire(net, (across.tracks[net], y), (end, y));
                    }
                }
            }
            Rung::Hanging {
                element,
                net,
                is_before,
                ..
            } => {
                let element = &self.of.elements[*element];
                let is_first = element.pair().is_some_and(|(a, _)| a == *net);
                pen.lying(element, at, is_first != *is_before);
                let near = if *is_before { REACH } else { -REACH };
                pen.wire(*net, (across.tracks[*net], y), (at.x + near, y));
            }
            Rung::Between { element, nets } => {
                let element = &self.of.elements[*element];
                let is_first = element.pair().is_some_and(|(a, _)| a == nets.0);
                pen.lying(element, at, is_first);
            }
            Rung::Name { net } => {
                let (room, is_right) = self.name_room(across, rung, *net);
                let name = pen.label(*net).to_owned();
                let width = crate::layout::width_of(&name);
                let (x, end, align) = match is_right {
                    true => (room.from, room.from + width, Align::Start),
                    false => (room.to, room.to - width, Align::End),
                };
                pen.text(&name, (x, y - OVER), align, TextRole::Name);
                pen.wire(*net, (across.tracks[*net], y), (end, y));
            }
            Rung::Pin => {}
        }
        for (net, is_left) in signs(own) {
            self.sign_at(pen, across, (rung, at), (net, is_left));
        }
        self.words(pen, at, shape);
        for label in &shape.pins {
            self.pin(pen, across, y, label);
        }
    }

    /// The sign at an end of an element that lies, with its line
    fn sign_at(
        &self,
        pen: &mut Pen<'_>,
        across: &Across,
        (rung, at): (usize, Point),
        (net, is_left): (usize, bool),
    ) {
        let sign = self.sign(across, (rung, at.x), (net, is_left));
        let end = if is_left { -REACH } else { REACH };
        let lead = if sign.is_far { FAR_LEAD } else { LEAD };
        let is_up = !pen.is_below(net);
        let foot = Point::new(sign.x, at.y);
        let tip = Point::new(sign.x, at.y + if is_up { -lead } else { lead });
        pen.wire(net, (at.x + end, at.y), foot);
        pen.wire(net, foot, tip);
        pen.sign(net, tip, sign.label_x, is_up);
    }

    /// The texts above and below an element
    fn words(&self, pen: &mut Pen<'_>, at: Point, shape: &Shape) {
        let Lines { lines, x } = &shape.names;
        let first = at.y - shape.above + LINE - 0.25 * FONT;
        for (i, line) in lines.iter().enumerate() {
            let y = first + i as f64 * LINE;
            pen.text(line, (*x, y), Align::Middle, TextRole::Name);
        }
        let Lines { lines, x } = &shape.notes;
        let first = at.y + shape.below - lines.len() as f64 * LINE + 0.8 * FONT;
        for (i, line) in lines.iter().enumerate() {
            let y = first + i as f64 * LINE;
            pen.text(line, (*x, y), Align::Middle, TextRole::Note);
        }
    }

    /// The pins of a net at the edge, with their line and their names over it
    fn pin(&self, pen: &mut Pen<'_>, across: &Across, y: f64, label: &PinLabel) {
        let y = y + label.line as f64 * PITCH;
        let (edge, inside, side, align) = match label.is_left {
            true => (0.0, OVER, Side::Left, Align::Start),
            false => (across.width, -OVER, Side::Right, Align::End),
        };
        pen.wire(label.net, (edge, y), (across.tracks[label.net], y));
        for (i, line) in label.lines.iter().rev().enumerate() {
            let at = (edge + inside, y - OVER - i as f64 * LINE);
            pen.text(line, at, align, TextRole::Name);
        }
        pen.pins(label.net, side, Point::new(edge, y));
    }

    /// The pins of the supplies along the top of the frame, or of the grounds along the bottom
    fn rail_pins(&self, pen: &mut Pen<'_>, side: Side) {
        let frame = pen.out.frame;
        let is_below = side == Side::Bottom;
        let (y, inside) = match is_below {
            true => (frame.y1, -STUB),
            false => (0.0, STUB),
        };
        let mut x = GAP;
        for (net, label) in self.rail_labels(is_below, frame.width()) {
            let width = rail_width(&label);
            let at = Point::new(x + width / 2.0, y);
            pen.wire(net, at, (at.x, y + inside));
            let first = match is_below {
                true => y + 0.4 + FONT,
                false => y - 1.0 - (label.len() - 1) as f64 * LINE,
            };
            for (i, line) in label.iter().enumerate() {
                let y = first + i as f64 * LINE;
                pen.text(line, (at.x, y), Align::Middle, TextRole::Name);
            }
            pen.pins(net, side, at);
            x += width;
        }
    }
}

/// The nets with a sign at the ends of what lies in a rung, and whether each is at the left
fn signs(rung: &Rung) -> Vec<(usize, bool)> {
    match rung {
        Rung::Hanging { far, is_before, .. } => vec![(*far, *is_before)],
        Rung::Between { nets, .. } => vec![(nets.0, true), (nets.1, false)],
        _ => Vec::new(),
    }
}
