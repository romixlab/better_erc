//! What draws into a layout, for every way to place a circuit.

use super::gather::{Element, Gathered, Repeat, Role};
use super::place::{ARROW, HALF, REACH};
use super::{
    FONT, Fold, LINE, Layout, PinPlace, Placed, Rail, Side, Text, TextRole, Wire, widest, width_of,
};
use circuit_model::id::ObjectId;
use paint_list::Align;
use paint_list::kurbo::{Line, Point, Rect};
use std::collections::BTreeMap;

pub(super) struct Pen<'a> {
    pub of: &'a Gathered,
    pub out: Layout,
}

/// Where three lines of a node or more meet
fn dots(wires: &[Wire]) -> Vec<Point> {
    let mut by_node: BTreeMap<ObjectId, Vec<Line>> = BTreeMap::new();
    for wire in wires {
        by_node.entry(wire.node).or_default().push(wire.line);
    }
    let is_same = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let mut out = Vec::new();
    for lines in by_node.values() {
        let mut found: Vec<Point> = Vec::new();
        for at in lines.iter().flat_map(|l| [l.p0, l.p1]) {
            // Whether a line goes left, right, up and down from here
            let mut arms = [false; 4];
            for line in lines {
                let r = Rect::from_points(line.p0, line.p1);
                if is_same(r.y0, r.y1) && is_same(at.y, r.y0) {
                    arms[0] |= r.x0 < at.x - 1e-6 && at.x <= r.x1 + 1e-6;
                    arms[1] |= r.x1 > at.x + 1e-6 && at.x >= r.x0 - 1e-6;
                }
                if is_same(r.x0, r.x1) && is_same(at.x, r.x0) {
                    arms[2] |= r.y0 < at.y - 1e-6 && at.y <= r.y1 + 1e-6;
                    arms[3] |= r.y1 > at.y + 1e-6 && at.y >= r.y0 - 1e-6;
                }
            }
            let is_new = !found
                .iter()
                .any(|p| is_same(p.x, at.x) && is_same(p.y, at.y));
            if is_new && arms.iter().filter(|a| **a).count() >= 3 {
                found.push(at);
            }
        }
        out.extend(found);
    }
    out
}

impl<'a> Pen<'a> {
    pub(super) fn new(of: &'a Gathered) -> Pen<'a> {
        Pen {
            of,
            out: Layout {
                left_out: of.left_out.clone(),
                ..Layout::default()
            },
        }
    }

    /// The layout, once everything is in it
    pub(super) fn finish(mut self) -> Layout {
        self.out.dots = dots(&self.out.wires);
        self.out
    }

    pub(super) fn label(&self, net: usize) -> &str {
        &self.of.nets[net].label
    }

    /// Whether its sign is below what joins it
    pub(super) fn is_below(&self, net: usize) -> bool {
        self.of.nets[net].role.is_below()
    }

    pub(super) fn wire(&mut self, net: usize, from: impl Into<Point>, to: impl Into<Point>) {
        let line = Line::new(from, to);
        if line.p0 != line.p1 {
            self.out.wires.push(Wire {
                node: self.of.nets[net].node,
                line,
            });
        }
    }

    pub(super) fn text(&mut self, text: &str, at: impl Into<Point>, align: Align, role: TextRole) {
        self.out.texts.push(Text {
            text: text.to_owned(),
            at: at.into(),
            align,
            role,
            width: width_of(text),
        });
    }

    /// The sign of a supply or a ground with its name, whose middle is at `label_x`
    pub(super) fn sign(&mut self, net: usize, at: Point, label_x: f64, is_up: bool) {
        self.out.rails.push(Rail {
            node: self.of.nets[net].node,
            at,
            is_ground: self.of.nets[net].role == Role::Ground,
            is_up,
        });
        let y = if is_up { at.y - 1.0 } else { at.y + 1.4 + FONT };
        let label = self.label(net).to_owned();
        self.text(&label, (label_x, y), Align::Middle, TextRole::Name);
    }

    pub(super) fn element(&mut self, element: &Element, rect: Rect, ends: (Point, Point)) {
        self.out.elements.push(Placed {
            object: element.objects[0],
            objects: element.objects.clone(),
            rect,
            nodes: element.nodes.clone(),
            symbol: element.symbol,
            ends,
        });
    }

    /// The symbol of an element with two terminals that lies on a line, with its middle at `at`
    pub(super) fn lying(&mut self, element: &Element, at: Point, is_first_left: bool) {
        let left = Point::new(at.x - REACH, at.y);
        let right = Point::new(at.x + REACH, at.y);
        let ends = match is_first_left {
            true => (left, right),
            false => (right, left),
        };
        let rect = Rect::from_center_size(at, (2.0 * REACH, 2.0 * HALF));
        self.element(element, rect, ends);
    }

    /// The header of a repeat, broken into `lines`: `at` is its left end on the first baseline
    pub(super) fn header(&mut self, repeat: &Repeat, lines: &[String], at: Point) {
        for (i, line) in lines.iter().enumerate() {
            let role = match i {
                0 => TextRole::Name,
                _ => TextRole::Note,
            };
            let at = (at.x + ARROW, at.y + i as f64 * LINE);
            self.text(line, at, Align::Start, role);
        }
        let below = (lines.len() - 1) as f64 * LINE + 0.25 * FONT;
        self.out.folds.push(Fold {
            repeat: repeat.id,
            channels: repeat.channels,
            times: repeat.times,
            rect: Rect::new(
                at.x,
                at.y - 0.8 * FONT,
                at.x + ARROW + widest(lines),
                at.y + below,
            ),
            is_open: repeat.is_open,
            can_fold: repeat.can_fold,
        });
    }

    pub(super) fn pins(&mut self, net: usize, side: Side, at: Point) {
        for pin in &self.of.nets[net].pins {
            self.out.pins.push(PinPlace {
                name: pin.name.clone(),
                side,
                at,
                node: pin.node,
            });
        }
    }
}
