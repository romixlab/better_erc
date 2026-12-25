//! Wires, buses and what sits on them.

use super::Picture;
use crate::views::sheets::inks::paint;
use crate::views::sheets::shapes::{LINE, point, polyline, solid, styled};
use better_erc::model::geometry::DrawnWire;
use better_erc::model::layout::Pt;
use egui::Color32;
use paint_list::Item;
use paint_list::kurbo::Line;

/// How far the cross of a no-connect flag reaches from its centre, nanometres
const NO_CONNECT: i64 = 609_600;

/// Whether a point is on a wire or bus, its ends included
pub(super) fn is_on(wire: &DrawnWire, at: Pt) -> bool {
    let (a, b) = (wire.a, wire.b);
    let from_a = |p: Pt| {
        (
            i128::from(p.x) - i128::from(a.x),
            i128::from(p.y) - i128::from(a.y),
        )
    };
    let ((bx, by), (x, y)) = (from_a(b), from_a(at));
    wire.bbox().contains(at) && bx * y == by * x
}

impl Picture<'_> {
    pub(super) fn line(&mut self, wire: &DrawnWire, width: i64, theme: Color32) {
        let ink = self.inks.own(wire.stroke.colour, theme);
        let stroke = better_erc::model::geometry::Stroke {
            width,
            ..wire.stroke.clone()
        };
        let line = Line::new(point(wire.a), point(wire.b));
        self.items
            .push(Item::stroke(line, styled(&stroke), paint(ink)));
    }

    pub(super) fn no_connect(&mut self, at: Pt) {
        let corner = |x: i64, y: i64| Pt::new(at.x + x * NO_CONNECT, at.y + y * NO_CONNECT);
        let mut cross = polyline(&[corner(-1, -1), corner(1, 1)]);
        cross.extend(polyline(&[corner(-1, 1), corner(1, -1)]));
        let ink = paint(self.inks.no_connect);
        self.items.push(Item::stroke(cross, solid(LINE), ink));
    }
}
