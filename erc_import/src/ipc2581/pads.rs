//! The shape of a pad on a layer as the shape, size and rotation of a pad in the layout. What is no rectangle, oval or
//! circle is a pad of its own shape: a round anchor inside the copper and the copper drawn around it.

use super::features::Flash;
use super::plane::{P, Place};
use super::ring::{self, Arc};
use super::shape::{Form, Piece, Size, extent};
use erc_model::footprint::{deg360, rotate};
use erc_model::layout::{Geom, Layer, PadDetails, Pt, Shape};

/// Two sides of a pad or two places that differ by less are the same, nm
const SAME_NM: f64 = 2_000.0;
/// The least radius of the round anchor of a drawn pad, nm
const ANCHOR_NM_MIN: f64 = 1.0;
/// Two directions that differ by less are the same, degrees
const SAME_DEGREES: f64 = 0.01;

/// A pad without what it belongs to
pub(super) struct Shaped {
    pub shape: &'static str,
    /// Where the pad is: its hole, else its middle
    pub at: Pt,
    pub size: Pt,
    pub rotation: f64,
    pub details: PadDetails,
    pub primitives: Vec<Shape>,
}

/// The hole of a pad: where it is, its size and turn
#[derive(Clone, Copy)]
pub(super) struct Bore {
    pub at: P,
    pub size: Size,
    pub angle: f64,
}

/// A size in whole nanometres
pub(super) fn whole([w, h]: Size) -> Pt {
    P::new(w, -h).on_board()
}

/// Whether two directions are the same to the nearest quarter turn, and then whether they are across each other
fn quarter(a: f64, b: f64) -> Option<bool> {
    let between = deg360(a - b) % 180.0;
    let near = |to: f64| (between - to).abs() <= SAME_DEGREES;
    if near(0.0) || near(180.0) {
        Some(false)
    } else {
        near(90.0).then_some(true)
    }
}

impl Bore {
    fn is_round(&self) -> bool {
        (self.size[0] - self.size[1]).abs() < 1.0
    }

    /// The drill of a pad that is turned by `rotation`
    pub fn drill(&self, rotation: f64) -> Pt {
        let [w, h] = self.size;
        let is_across = quarter(self.angle, rotation) == Some(true);
        whole(if is_across { [h, w] } else { [w, h] })
    }
}

/// How a flash is put on the board, its own shape's turn included
fn put(flash: &Flash<'_>) -> Place {
    flash.place.of(flash.drawing.place)
}

/// The size of a flash along the sides of a pad that is turned by `rotation`, nm
pub(super) fn size_along(flash: &Flash<'_>, rotation: f64) -> Option<Size> {
    let put = put(flash);
    let scaled = |[w, h]: Size| [w * put.scale(), h * put.scale()];
    let stated = match &flash.drawing.form {
        Form::Circle(d) => return Some(scaled([*d; 2])),
        Form::Rect(s) | Form::Oval(s) | Form::Round(s, _) | Form::Cham(s, ..) => Some(scaled(*s)),
        Form::Drawn(_) => None,
    };
    match (stated, quarter(put.angle(), rotation)) {
        (Some(size), Some(false)) => Some(size),
        (Some([w, h]), Some(true)) => Some([h, w]),
        _ => {
            let back = Place::turned(-rotation, false).of(flash.place);
            let [low, high] = extent(&flash.drawing.pieces(back))?;
            Some([high.x - low.x, high.y - low.y])
        }
    }
}

/// How much larger an opening is than its pad on each side, nm, negative where it is smaller; with two different
/// amounts the lesser one. The second value says whether it is the same all around.
pub(super) fn margin(
    copper: &Flash<'_>,
    opening: &Flash<'_>,
    rotation: f64,
) -> Option<(i64, bool)> {
    let (c, o) = (
        size_along(copper, rotation)?,
        size_along(opening, rotation)?,
    );
    let (x, y) = ((o[0] - c[0]) / 2.0, (o[1] - c[1]) / 2.0);
    // A circle drawn with edges is a little smaller than one that is stated
    Some((x.min(y).round() as i64, (x - y).abs() <= SAME_NM))
}

/// The paste opening of a pad as a margin and a share of its size, which make any opening of a pad with two different
/// sides
pub(super) fn paste(copper: &Flash<'_>, opening: &Flash<'_>, rotation: f64) -> Option<(i64, f64)> {
    let (even, is_even) = margin(copper, opening, rotation)?;
    if is_even {
        return Some((even, 0.0));
    }
    let (c, o) = (
        size_along(copper, rotation)?,
        size_along(opening, rotation)?,
    );
    if (c[0] - c[1]).abs() <= SAME_NM {
        return Some((even, 0.0));
    }
    let (x, y) = ((o[0] - c[0]) / 2.0, (o[1] - c[1]) / 2.0);
    let ratio = (x - y) / (c[0] - c[1]);
    Some(((x - ratio * c[0]).round() as i64, ratio))
}

/// A flash as a pad, with its hole when it has one. `None` for a shape without an area.
pub(super) fn shaped(flash: &Flash<'_>, bore: Option<Bore>, layer: &Layer) -> Option<Shaped> {
    let put = put(flash);
    let angle = put.angle();
    let scaled = |[w, h]: Size| [w * put.scale(), h * put.scale()];
    let long = bore.filter(|b| !b.is_round());
    let fits = long.is_none_or(|b| quarter(b.angle, angle).is_some());
    let mut details = PadDetails::default();
    let (shape, size) = match &flash.drawing.form {
        Form::Circle(d) => ("circle", scaled([*d; 2])),
        _ if !fits => return drawn(flash, bore, layer),
        Form::Rect(s) => ("rect", scaled(*s)),
        Form::Oval(s) => ("oval", scaled(*s)),
        Form::Round(s, radius) => {
            details.roundrect_rratio = Some(ratio(*radius, *s).min(0.5));
            ("roundrect", scaled(*s))
        }
        Form::Cham(s, chamfer, corners) => {
            // In the order of the shape; mirrored, left and right change places
            let names = if put.is_mirrored() {
                ["top_right", "top_left", "bottom_right", "bottom_left"]
            } else {
                ["top_left", "top_right", "bottom_left", "bottom_right"]
            };
            let cut = corners.iter().zip(names).filter(|(is_cut, _)| **is_cut);
            details.chamfer = cut.map(|(_, name)| name.to_owned()).collect();
            details.chamfer_ratio = Some(ratio(*chamfer, *s).min(0.5));
            ("chamfered_rect", scaled(*s))
        }
        Form::Drawn(_) => {
            return rectangle(flash, bore).or_else(|| drawn(flash, bore, layer));
        }
    };
    // A circle turns with a long hole
    let rotation = match long {
        Some(b) if shape == "circle" => b.angle,
        _ => angle,
    };
    stated(shape, put.at, size, rotation, bore, details)
}

fn ratio(length: f64, [w, h]: Size) -> f64 {
    let small = w.min(h);
    if small > 0.0 { length / small } else { 0.0 }
}

fn stated(
    shape: &'static str,
    middle: P,
    size: Size,
    rotation: f64,
    bore: Option<Bore>,
    mut details: PadDetails,
) -> Option<Shaped> {
    let size = whole(size);
    if size.x <= 0 || size.y <= 0 {
        return None;
    }
    let middle = middle.on_board();
    let at = bore.map_or(middle, |b| b.at.on_board());
    if at != middle {
        let off = Pt::new(middle.x - at.x, middle.y - at.y);
        details.drill_offset = Some(rotate(off, -rotation));
    }
    Some(Shaped {
        shape,
        at,
        size,
        rotation: deg360(rotation),
        details,
        primitives: Vec::new(),
    })
}

/// The corners from which an outline can stand for a circle: a hexagon and an octagon are shapes of their own
const ROUND_CORNERS_MIN: usize = 12;

/// The middle and the diameter of an outline that stands for a circle
fn round(outer: &[P]) -> Option<(P, f64)> {
    let [low, high] = extent(&[Piece::Area {
        outer: outer.to_vec(),
        holes: Vec::new(),
        width: 0.0,
    }])?;
    let middle = P::new((low.x + high.x) / 2.0, (low.y + high.y) / 2.0);
    let radius = (high.x - low.x).max(high.y - low.y) / 2.0;
    let is_round = |p: &P| (p.distance(middle) - radius).abs() <= SAME_NM;
    (outer.len() >= ROUND_CORNERS_MIN && outer.iter().all(is_round))
        .then_some((middle, radius * 2.0))
}

/// A pad that is drawn as a rectangle, or as a ring around its drill
fn rectangle(flash: &Flash<'_>, bore: Option<Bore>) -> Option<Shaped> {
    let pieces = flash.drawing.pieces(flash.place);
    let [
        Piece::Area {
            outer,
            holes,
            width,
        },
    ] = pieces.as_slice()
    else {
        return None;
    };
    // An opening around the drill is no gap in the copper: the drill takes it away
    let is_drilled = |h: &Vec<P>| bore.is_some_and(|b| ring::holds(h, b.at));
    if !holes.iter().all(is_drilled) {
        return None;
    }
    if !holes.is_empty()
        && let Some((middle, diameter)) = round(outer)
    {
        let (size, turn) = ([diameter + width; 2], bore.map_or(0.0, |b| b.angle));
        return stated("circle", middle, size, turn, bore, PadDetails::default());
    }
    let mut corners = outer.clone();
    corners.dedup_by(|a, b| a.distance(*b) < 1.0);
    if corners.len() == 5 && corners[0].distance(corners[4]) < 1.0 {
        corners.pop();
    }
    let [a, b, c, d] = corners.as_slice() else {
        return None;
    };
    let (along, across) = (b.minus(*a), d.minus(*a));
    let (w, h) = (along.x.hypot(along.y), across.x.hypot(across.y));
    let is_square = (along.x * across.x + along.y * across.y).abs() <= w.min(h) * SAME_NM
        && b.plus(across).distance(*c) <= SAME_NM;
    if !is_square || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let angle = deg360(along.y.atan2(along.x).to_degrees());
    if let Some(b) = bore.filter(|b| !b.is_round())
        && quarter(b.angle, angle).is_none()
    {
        return None;
    }
    // The turn nearest to none, so that a pad along the axes has its width along x
    let turns = ((angle + 45.0) / 90.0).floor();
    let size = if turns % 2.0 == 0.0 { [w, h] } else { [h, w] };
    let middle = P::new((a.x + c.x) / 2.0, (a.y + c.y) / 2.0);
    let rotation = angle - turns * 90.0;
    if *width <= 0.0 {
        return stated("rect", middle, size, rotation, bore, PadDetails::default());
    }
    let size = size.map(|s| s + width);
    let details = PadDetails {
        roundrect_rratio: Some(ratio(width / 2.0, size)),
        ..PadDetails::default()
    };
    stated("roundrect", middle, size, rotation, bore, details)
}

/// A place inside an outline, and how far it is from the edge at least
fn inside(ring: &[P], wanted: P) -> Option<(P, f64)> {
    let edges = || ring.iter().zip(ring.iter().cycle().skip(1));
    let to_edge = |at: P| ring::off_edge(ring, at);
    let room = to_edge(wanted);
    // On the edge itself there is no room for an anchor
    if ring::holds(ring, wanted) && room >= ANCHOR_NM_MIN {
        return Some((wanted, room));
    }
    // Halfway between the first two edges that a line across the middle meets
    let (low, high) = (
        ring.iter().map(|p| p.y).fold(f64::INFINITY, f64::min),
        ring.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max),
    );
    // Off the middle, where a corner is less likely to lie
    let y = low + (high - low) * 0.47;
    let mut met: Vec<f64> = edges()
        .filter(|(a, b)| (a.y > y) != (b.y > y))
        .map(|(a, b)| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x))
        .collect();
    met.sort_by(f64::total_cmp);
    let [first, second, ..] = met.as_slice() else {
        return None;
    };
    let at = P::new((first + second) / 2.0, y);
    Some((at, to_edge(at)))
}

/// A pad of its own shape
fn drawn(flash: &Flash<'_>, bore: Option<Bore>, layer: &Layer) -> Option<Shaped> {
    let pieces = flash.drawing.pieces(flash.place);
    let (anchor, radius) = pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Area { outer, holes, .. } => {
                let joined: Vec<P> = ring::join(outer, holes)?
                    .iter()
                    .map(|p| P::new(p.x as f64, -p.y as f64))
                    .collect();
                inside(&joined, flash.place.at)
            }
            Piece::Line { ends, width } => Some((ends[0], width / 2.0)),
            Piece::Arc { through, width } => Some((through[0], width / 2.0)),
            Piece::Ring { .. } => None,
        })
        .find(|(_, radius)| *radius >= ANCHOR_NM_MIN)?;
    let rotation = bore.filter(|b| !b.is_round()).map_or(0.0, |b| b.angle);
    let details = PadDetails {
        anchor: Some("circle".to_owned()),
        ..PadDetails::default()
    };
    let size = [(radius * 2.0).floor(); 2];
    let mut out = stated("custom", anchor, size, rotation, bore, details)?;
    let anchor = anchor.on_board();
    let own = |p: Pt| rotate(Pt::new(p.x - anchor.x, p.y - anchor.y), -rotation);
    out.primitives = pieces
        .iter()
        .filter_map(|p| shape(p, layer))
        .map(|s| Shape {
            geom: moved(s.geom, &own),
            ..s
        })
        .collect();
    Some(out)
}

fn moved(geom: Geom, to: &dyn Fn(Pt) -> Pt) -> Geom {
    match geom {
        Geom::Line(a, b) => Geom::Line(to(a), to(b)),
        Geom::Rect(a, b) => Geom::Rect(to(a), to(b)),
        Geom::Circle { center, radius } => Geom::Circle {
            center: to(center),
            radius,
        },
        Geom::Arc { start, mid, end } => Geom::Arc {
            start: to(start),
            mid: to(mid),
            end: to(end),
        },
        Geom::Poly(points) => Geom::Poly(points.into_iter().map(to).collect()),
        Geom::Bezier(points) => Geom::Bezier(points.map(to)),
    }
}

/// A piece of a drawing as a shape of the layout; `None` for an area without an inside
pub(super) fn shape(piece: &Piece, layer: &Layer) -> Option<Shape> {
    let (geom, width, filled) = match piece {
        Piece::Line {
            ends: [a, b],
            width,
        } => (Geom::Line(a.on_board(), b.on_board()), *width, false),
        Piece::Arc {
            through: [a, b, c],
            width,
        } => {
            let (start, mid, end) = (a.on_board(), b.on_board(), c.on_board());
            (Geom::Arc { start, mid, end }, *width, false)
        }
        Piece::Ring {
            center,
            radius,
            width,
        } => {
            let (center, radius) = (center.on_board(), radius.round() as i64);
            (Geom::Circle { center, radius }, *width, false)
        }
        Piece::Area {
            outer,
            holes,
            width,
        } => (Geom::Poly(ring::join(outer, holes)?), *width, true),
    };
    Some(Shape {
        layer: layer.clone(),
        geom,
        width: width.round() as i64,
        filled,
    })
}

/// The two halves of a circle, as arcs
pub(super) fn halves(center: P, radius: f64) -> [[P; 3]; 2] {
    let start = center.plus(P::new(radius, 0.0));
    let turn = Arc {
        from: start,
        to: start,
        center,
        clockwise: false,
    };
    let at = |quarters: f64| turn.at(quarters / 4.0);
    [[at(0.0), at(1.0), at(2.0)], [at(2.0), at(3.0), at(4.0)]]
}

#[cfg(test)]
mod tests {
    use super::super::features::Owner;
    use super::super::shape::Drawing;
    use super::*;
    use erc_model::layout::{LayerKind, LayerRole, Side};
    use std::rc::Rc;

    fn flash(form: Form, place: Place) -> Flash<'static> {
        let drawing = Rc::new(Drawing {
            form,
            place: Place::SAME,
        });
        Flash {
            layer: 0,
            place,
            drawing,
            owner: Owner::default(),
            pin: None,
            title: None,
            is_via: false,
            group: None,
        }
    }

    fn read(flash: &Flash<'_>, bore: Option<Bore>) -> Shaped {
        let layer = Layer::new("TOP", LayerRole::on(LayerKind::Copper, Side::Front));
        shaped(flash, bore, &layer).unwrap()
    }

    fn area(corners: &[(f64, f64)]) -> Form {
        Form::Drawn(vec![Piece::Area {
            outer: corners
                .iter()
                .map(|(x, y)| P::new(x * 1e6, y * 1e6))
                .collect(),
            holes: Vec::new(),
            width: 0.0,
        }])
    }

    #[test]
    fn a_turned_pad_keeps_its_size() {
        let pad = read(
            &flash(Form::Rect([1e6, 2e6]), Place::turned(90.0, false)),
            None,
        );
        assert_eq!(
            (pad.shape, pad.size),
            ("rect", Pt::new(1_000_000, 2_000_000))
        );
        assert_eq!(pad.rotation, 90.0);
        // Mirrored, the cut corner on the left is on the right
        let corners = [true, false, false, false];
        let cham = Form::Cham([2e6, 1e6], 0.25e6, corners);
        let pad = read(&flash(cham, Place::turned(0.0, true)), None);
        assert_eq!(
            (pad.shape, pad.details.chamfer_ratio),
            ("chamfered_rect", Some(0.25))
        );
        assert_eq!(pad.details.chamfer, ["top_right"]);
    }

    /// A rectangle drawn by its corners is a rectangle, and another outline a pad of its own shape
    #[test]
    fn drawn_pads() {
        let corners = [(-1.5, -0.5), (1.5, -0.5), (1.5, 0.5), (-1.5, 0.5)];
        let pad = read(&flash(area(&corners), Place::turned(30.0, false)), None);
        assert_eq!(
            (pad.shape, pad.size),
            ("rect", Pt::new(3_000_000, 1_000_000))
        );
        assert!((pad.rotation - 30.0).abs() < 1e-3);
        let corner = [
            (0.0, 0.0),
            (3.0, 0.0),
            (3.0, 1.0),
            (1.0, 1.0),
            (1.0, 3.0),
            (0.0, 3.0),
        ];
        let pad = read(&flash(area(&corner), Place::moved(P::new(5e6, 5e6))), None);
        assert_eq!(
            (pad.shape, pad.details.anchor.as_deref()),
            ("custom", Some("circle"))
        );
        let [
            Shape {
                geom: Geom::Poly(points),
                ..
            },
        ] = pad.primitives.as_slice()
        else {
            panic!("one polygon, not {}", pad.primitives.len());
        };
        let far = Pt::new(8_000_000 - pad.at.x, -5_000_000 - pad.at.y);
        assert!(points.contains(&far), "{points:?} at {:?}", pad.at);
    }

    /// A pad with a hole is where its hole is
    #[test]
    fn a_hole_off_the_middle() {
        let bore = Bore {
            at: P::new(0.5e6, 0.0),
            size: [1e6, 0.5e6],
            angle: 90.0,
        };
        let pad = read(&flash(Form::Oval([3e6, 1e6]), Place::SAME), Some(bore));
        assert_eq!(pad.at, Pt::new(500_000, 0));
        assert_eq!(pad.details.drill_offset, Some(Pt::new(-500_000, 0)));
        assert_eq!(bore.drill(pad.rotation), Pt::new(500_000, 1_000_000));
    }

    #[test]
    fn openings_around_a_pad() {
        let of = |size: Size| flash(Form::Rect(size), Place::SAME);
        let pad = of([1e6, 3e6]);
        assert_eq!(margin(&pad, &of([1.1e6, 3.1e6]), 0.0), Some((50_000, true)));
        assert_eq!(
            margin(&pad, &of([1.1e6, 3.4e6]), 0.0),
            Some((50_000, false))
        );
        // -0.1 mm and -0.5 mm on a side
        let (even, share) = paste(&pad, &of([0.8e6, 2e6]), 0.0).unwrap();
        assert_eq!(even, 100_000);
        assert!((share + 0.2).abs() < 1e-9);
    }
}
