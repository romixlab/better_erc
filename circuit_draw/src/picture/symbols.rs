//! The symbols, drawn along a line from their first end to their second.

use crate::layout::{Placed, Remains, Symbol};
use paint_list::kurbo::{Affine, BezPath, Point, Rect, Shape, Vec2};

/// Half the length of what stands between the leads
const BODY: f64 = 1.9;
/// Half the length of a contact
const CONTACT: f64 = 1.6;
/// Where the way through the diode of a contact leaves its leads, and how far from the contact it runs
const BRANCH: (f64, f64) = (2.6, 2.3);
/// Half the size of a diode beside a contact, and of one that stands alone
const SMALL: f64 = 0.7;
const LARGE: f64 = 1.1;
/// From the leads to a mark
const MARK: f64 = 2.6;
/// How much of a lead is missing while an element that is no contact is open
const GAP: f64 = 0.9;

/// An element as lines
pub(super) struct Drawn {
    /// What the state shown is about
    pub own: BezPath,
    /// The diodes beside a contact
    pub beside: BezPath,
    /// Where a mark goes
    pub mark: Vec2,
}

pub(super) fn symbol(element: &Placed, is_open: bool) -> Drawn {
    if element.symbol == Symbol::Block {
        let corner = Vec2::new(element.rect.x1 - 1.0, element.rect.y0 + 1.2);
        return Drawn {
            own: element.rect.to_path(0.1),
            beside: BezPath::new(),
            mark: corner,
        };
    }
    let (first, second) = element.ends;
    let across = second - first;
    let half = across.hypot() / 2.0;
    let along = match half > 0.0 {
        true => across / (2.0 * half),
        false => Vec2::new(1.0, 0.0),
    };
    let middle = first.midpoint(second);
    // The normal always points down or right, so that a diode is below its contact or right of it
    let down = match along.x > 0.0 || along.y < 0.0 {
        true => Vec2::new(-along.y, along.x),
        false => Vec2::new(along.y, -along.x),
    };
    let place = Affine::new([along.x, along.y, down.x, down.y, middle.x, middle.y]);
    let (own, beside) = match element.symbol {
        Symbol::Contact(remains) => (contact(half, is_open), diodes(remains)),
        other => (body(other, half, is_open), BezPath::new()),
    };
    Drawn {
        own: place * own,
        beside: place * beside,
        mark: middle.to_vec2() - down * MARK,
    }
}

fn line(path: &mut BezPath, from: impl Into<Point>, to: impl Into<Point>) {
    path.move_to(from.into());
    path.line_to(to.into());
}

fn rect(path: &mut BezPath, rect: Rect) {
    path.extend(rect.path_elements(0.1));
}

/// A contact with its lever down or up
fn contact(half: f64, is_open: bool) -> BezPath {
    let mut out = BezPath::new();
    line(&mut out, (-half, 0.0), (-CONTACT, 0.0));
    line(&mut out, (CONTACT, 0.0), (half, 0.0));
    let end = if is_open {
        (CONTACT - 0.5, -1.5)
    } else {
        (CONTACT, 0.0)
    };
    line(&mut out, (-CONTACT, 0.0), end);
    // Its two ends
    for x in [-CONTACT, CONTACT] {
        line(&mut out, (x, -0.35), (x, 0.35));
    }
    out
}

/// What is left of a contact while it is off, on a way of its own beside it
fn diodes(remains: Remains) -> BezPath {
    let mut out = BezPath::new();
    let own: &[(f64, f64)] = match remains {
        Remains::Blocks => &[(-1.1, 1.0), (1.1, -1.0)],
        Remains::DiodeFromFirst => &[(0.0, 1.0)],
        Remains::DiodeFromSecond => &[(0.0, -1.0)],
        Remains::NotStated => return out,
    };
    let (x, y) = BRANCH;
    out.move_to((-x, 0.0));
    out.line_to((-x, y));
    out.line_to((x, y));
    out.line_to((x, 0.0));
    for (at, way) in own {
        diode(&mut out, Point::new(*at, y), *way, SMALL);
    }
    out
}

/// A diode that conducts along x where `way` is 1, against it where it is -1
fn diode(path: &mut BezPath, at: Point, way: f64, size: f64) {
    let tip = at.x + way * size;
    let back = at.x - way * size;
    path.move_to((back, at.y - size));
    path.line_to((back, at.y + size));
    path.line_to((tip, at.y));
    path.close_path();
    line(path, (tip, at.y - size), (tip, at.y + size));
}

fn body(symbol: Symbol, half: f64, is_open: bool) -> BezPath {
    let mut out = BezPath::new();
    let reach = match symbol {
        Symbol::Diode | Symbol::Clamp => LARGE,
        Symbol::Capacitor => 0.5,
        _ => BODY,
    };
    let near = if is_open { reach + GAP } else { reach };
    line(&mut out, (-half, 0.0), (-near, 0.0));
    line(&mut out, (near, 0.0), (half, 0.0));
    match symbol {
        Symbol::Resistor => rect(&mut out, Rect::new(-BODY, -0.7, BODY, 0.7)),
        Symbol::Capacitor => {
            for x in [-reach, reach] {
                line(&mut out, (x, -1.5), (x, 1.5));
            }
        }
        Symbol::Inductor => {
            let turn = BODY / 2.0;
            out.move_to((-BODY, 0.0));
            for i in 0..4 {
                let from = -BODY + f64::from(i) * turn;
                out.curve_to((from, -1.2), (from + turn, -1.2), (from + turn, 0.0));
            }
        }
        Symbol::Diode => diode(&mut out, Point::ZERO, 1.0, LARGE),
        Symbol::Clamp => {
            diode(&mut out, Point::ZERO, 1.0, LARGE);
            line(&mut out, (LARGE, -LARGE), (LARGE - 0.5, -LARGE));
            line(&mut out, (LARGE, LARGE), (LARGE + 0.5, LARGE));
        }
        Symbol::Contact(_) | Symbol::Block => {}
    }
    out
}

/// A question mark around the origin. It is drawn, so that the picture needs no font.
pub(super) fn question() -> BezPath {
    let mut out = BezPath::new();
    out.move_to((-0.45, -0.3));
    out.curve_to((-0.45, -0.95), (0.5, -0.95), (0.5, -0.3));
    out.curve_to((0.5, 0.05), (0.0, 0.05), (0.0, 0.4));
    line(&mut out, (0.0, 0.62), (0.0, 0.78));
    out
}

/// An unequal sign around the origin
pub(super) fn unequal() -> BezPath {
    let mut out = BezPath::new();
    line(&mut out, (-0.6, -0.2), (0.6, -0.2));
    line(&mut out, (-0.6, 0.2), (0.6, 0.2));
    line(&mut out, (-0.35, 0.65), (0.35, -0.65));
    out
}
