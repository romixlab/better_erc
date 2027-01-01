//! The shapes of an IPC-2581 file: those a pad or a feature draws itself, and those it takes from the dictionaries of
//! `Content` by their id. Each dictionary has a unit of its own.

use super::ReadError;
use super::plane::{self, P, Place, length};
use super::ring::{self, Arc};
use super::xml::Node;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// How deep shapes name other shapes at most
const SHAPE_DEPTH_MAX: usize = 8;
/// The most corners of all shapes together, each counted where it is drawn: a small file can draw a large shape of
/// its dictionary many times
const CORNERS_MAX: usize = 60_000_000;
/// How many corners a line or an arc counts for, by the memory it needs
const CORNERS_PER_LINE: usize = 5;

/// The size of something, nm
pub(super) type Size = [f64; 2];

/// What a shape is, around its own origin
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Form {
    /// By its diameter
    Circle(f64),
    Rect(Size),
    Oval(Size),
    /// With all corners rounded by the radius
    Round(Size, f64),
    /// With a chamfer on some corners: upper left, upper right, lower left, lower right
    Cham(Size, f64, [bool; 4]),
    /// Anything else
    Drawn(Vec<Piece>),
}

/// A piece of a drawing
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    Line {
        ends: [P; 2],
        width: f64,
    },
    /// From the first place through the second to the third
    Arc {
        through: [P; 3],
        width: f64,
    },
    /// A circle that is not filled
    Ring {
        center: P,
        radius: f64,
        width: f64,
    },
    /// A filled area: its outer edge and its holes, and the width of the line along them, which makes it larger
    Area {
        outer: Vec<P>,
        holes: Vec<Vec<P>>,
        width: f64,
    },
}

/// A shape and how it is put on the thing that draws it
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Drawing {
    pub form: Form,
    pub place: Place,
}

/// A shape's line and filling
#[derive(Clone, Copy)]
struct Paint {
    width: f64,
    is_filled: bool,
}

/// An entry of a dictionary, with the unit of that dictionary
#[derive(Clone, Copy)]
struct Entry<'d> {
    node: Node<'d>,
    unit: f64,
}

/// Every shape the file can draw
pub(super) struct Shapes<'d> {
    entries: BTreeMap<&'d str, Entry<'d>>,
    lines: BTreeMap<&'d str, Entry<'d>>,
    fills: BTreeMap<&'d str, Node<'d>>,
    /// The entries that were read already
    known: RefCell<BTreeMap<&'d str, Rc<Drawing>>>,
    corners_left: Cell<usize>,
    /// The shapes that were asked for and are not read, by name
    unread: RefCell<BTreeSet<String>>,
}

const DICTIONARIES: [(&str, &str); 2] = [
    ("DictionaryStandard", "EntryStandard"),
    ("DictionaryUser", "EntryUser"),
];

/// Where an edge goes to, and the arc it takes
type Step = (P, Option<Arc>);

impl Form {
    fn corners(&self) -> usize {
        match self {
            Form::Drawn(pieces) => pieces.iter().map(Piece::corners).sum(),
            _ => 1,
        }
    }

    /// The shape as pieces around its own origin
    fn pieces(&self) -> Vec<Piece> {
        let area = |outer| vec![plain(outer)];
        match self {
            Form::Circle(diameter) => area(ring::circle(P::default(), diameter / 2.0)),
            Form::Rect(size) => area(rounded(*size, 0.0, [false; 4])),
            Form::Oval(size) => area(rounded(*size, size[0].min(size[1]) / 2.0, [true; 4])),
            Form::Round(size, radius) => area(rounded(*size, *radius, [true; 4])),
            Form::Cham(size, chamfer, corners) => area(chamfered(*size, *chamfer, *corners)),
            Form::Drawn(pieces) => pieces.clone(),
        }
    }
}

/// A rectangle with some corners (upper left, upper right, lower left, lower right) rounded
fn rounded([w, h]: Size, radius: f64, corners: [bool; 4]) -> Vec<P> {
    let (x, y) = (w / 2.0, h / 2.0);
    let radius = radius.clamp(0.0, x.min(y).max(0.0));
    let [upper_left, upper_right, lower_left, lower_right] = corners;
    let mut out = Vec::new();
    // Counter-clockwise from the lower right
    for (is_round, sx, sy) in [
        (lower_right, 1.0, -1.0),
        (upper_right, 1.0, 1.0),
        (upper_left, -1.0, 1.0),
        (lower_left, -1.0, -1.0),
    ] {
        let corner = P::new(sx * x, sy * y);
        if !is_round || radius <= 0.0 {
            out.push(corner);
            continue;
        }
        let center = P::new(sx * (x - radius), sy * (y - radius));
        let (down, up) = (P::new(center.x, corner.y), P::new(corner.x, center.y));
        let (from, to) = if sx * sy < 0.0 {
            (down, up)
        } else {
            (up, down)
        };
        out.push(from);
        Arc {
            from,
            to,
            center,
            clockwise: false,
        }
        .corners(&mut out);
    }
    out
}

/// A rectangle with some corners cut
fn chamfered([w, h]: Size, chamfer: f64, corners: [bool; 4]) -> Vec<P> {
    let (x, y) = (w / 2.0, h / 2.0);
    let cut = chamfer.clamp(0.0, x.min(y).max(0.0) * 2.0);
    let [upper_left, upper_right, lower_left, lower_right] = corners;
    let mut out = Vec::new();
    for (is_cut, sx, sy) in [
        (lower_right, 1.0, -1.0),
        (upper_right, 1.0, 1.0),
        (upper_left, -1.0, 1.0),
        (lower_left, -1.0, -1.0),
    ] {
        if !is_cut {
            out.push(P::new(sx * x, sy * y));
            continue;
        }
        let (flat, steep) = (
            P::new(sx * (x - cut), sy * y),
            P::new(sx * x, sy * (y - cut)),
        );
        out.extend(if sx * sy < 0.0 {
            [flat, steep]
        } else {
            [steep, flat]
        });
    }
    out
}

impl Piece {
    fn corners(&self) -> usize {
        match self {
            Piece::Area { outer, holes, .. } => {
                outer.len() + holes.iter().map(Vec::len).sum::<usize>()
            }
            _ => CORNERS_PER_LINE,
        }
    }

    /// The piece as `place` puts it
    fn placed(&self, place: Place) -> Piece {
        let all = |ring: &Vec<P>| -> Vec<P> { ring.iter().map(|p| place.to(*p)).collect() };
        let scale = place.scale();
        match self {
            Piece::Line { ends, width } => Piece::Line {
                ends: ends.map(|p| place.to(p)),
                width: width * scale,
            },
            Piece::Arc { through, width } => Piece::Arc {
                through: through.map(|p| place.to(p)),
                width: width * scale,
            },
            Piece::Ring {
                center,
                radius,
                width,
            } => Piece::Ring {
                center: place.to(*center),
                radius: radius * scale,
                width: width * scale,
            },
            Piece::Area {
                outer,
                holes,
                width,
            } => Piece::Area {
                outer: all(outer),
                holes: holes.iter().map(all).collect(),
                width: width * scale,
            },
        }
    }

    /// Whether it covers a place
    pub fn holds(&self, at: P) -> bool {
        match self {
            Piece::Line {
                ends: [a, b],
                width,
            } => ring::off_line(*a, *b, at) <= width / 2.0,
            // Pads and openings are areas; a curved line in one decides nothing
            Piece::Arc { .. } => false,
            Piece::Ring {
                center,
                radius,
                width,
            } => (center.distance(at) - radius).abs() <= width / 2.0,
            Piece::Area {
                outer,
                holes,
                width,
            } => {
                let is_inside = ring::holds(outer, at) && !holes.iter().any(|h| ring::holds(h, at));
                let mut edges = std::iter::once(outer).chain(holes);
                is_inside || *width > 0.0 && edges.any(|e| ring::off_edge(e, at) <= width / 2.0)
            }
        }
    }

    /// Whether it covers a place or lies around it, as a pad with an opening does with its drill
    pub fn surrounds(&self, at: P) -> bool {
        match self {
            Piece::Area { outer, .. } => ring::holds(outer, at) || self.holds(at),
            Piece::Ring {
                center,
                radius,
                width,
            } => center.distance(at) <= radius + width / 2.0,
            _ => self.holds(at),
        }
    }

    fn width(&self) -> f64 {
        match self {
            Piece::Line { width, .. }
            | Piece::Arc { width, .. }
            | Piece::Ring { width, .. }
            | Piece::Area { width, .. } => *width,
        }
    }

    /// The places that decide how far it reaches, its line width left out
    fn spine(&self) -> Vec<P> {
        match self {
            Piece::Line { ends, .. } => ends.to_vec(),
            Piece::Arc { through, .. } => through.to_vec(),
            Piece::Ring { center, radius, .. } => vec![
                center.plus(P::new(*radius, *radius)),
                center.minus(P::new(*radius, *radius)),
            ],
            Piece::Area { outer, .. } => outer.clone(),
        }
    }
}

/// The box around some pieces, by its lower left and upper right corner
pub(super) fn extent(pieces: &[Piece]) -> Option<[P; 2]> {
    around(pieces, |p| p.width() / 2.0)
}

/// The box around the middle of the lines of some pieces: a letter is as high as the way of its pen
pub(super) fn spine(pieces: &[Piece]) -> Option<[P; 2]> {
    around(pieces, |_| 0.0)
}

/// The box around some pieces, each larger by `more` on every side
fn around(pieces: &[Piece], more: impl Fn(&Piece) -> f64) -> Option<[P; 2]> {
    let boxes = pieces.iter().flat_map(|piece| {
        let more = P::new(more(piece), more(piece));
        let places = piece.spine().into_iter();
        places.map(move |p| [p.minus(more), p.plus(more)])
    });
    boxes.reduce(|[low, high], [from, to]| {
        [
            P::new(low.x.min(from.x), low.y.min(from.y)),
            P::new(high.x.max(to.x), high.y.max(to.y)),
        ]
    })
}

impl Drawing {
    /// The pieces as `place` puts the drawing
    pub fn pieces(&self, place: Place) -> Vec<Piece> {
        let place = place.of(self.place);
        let own = self.form.pieces();
        own.iter().map(|p| p.placed(place)).collect()
    }

    /// The middle of the drawing as `place` puts it: of a standard shape its own, else that of the box around it
    pub fn middle(&self, place: Place) -> Option<P> {
        if !matches!(self.form, Form::Drawn(_)) {
            return Some(place.of(self.place).at);
        }
        let [low, high] = extent(&self.pieces(place))?;
        Some(P::new((low.x + high.x) / 2.0, (low.y + high.y) / 2.0))
    }
}

/// Whether a corner has the word of an attribute. A shape that names none of its corners means all of them.
fn corners(node: Node<'_>) -> [bool; 4] {
    let names = ["upperLeft", "upperRight", "lowerLeft", "lowerRight"];
    if names.iter().all(|n| node.attr(n).is_none()) {
        return [true; 4];
    }
    names.map(|n| plane::is_true(node, n))
}

/// A regular outline whose corners lie on a circle, the first at the angle `first`, in turns
fn regular(corners: u32, diameter: f64, first: f64) -> Vec<P> {
    let corner = |i: u32| {
        let turn = 360.0 * (f64::from(i) + first) / f64::from(corners);
        Place::turned(turn, false).along(P::new(diameter / 2.0, 0.0))
    };
    (0..corners).map(corner).collect()
}

fn ellipse([w, h]: Size) -> Vec<P> {
    let largest = w.max(h);
    if largest <= 0.0 {
        return Vec::new();
    }
    let round = ring::circle(P::default(), largest / 2.0);
    let flat = |p: P| P::new(p.x * w / largest, p.y * h / largest);
    round.into_iter().map(flat).collect()
}

impl<'d> Shapes<'d> {
    /// The dictionaries of `Content`; `unit` counts for one that names none
    pub fn read(content: Option<Node<'d>>, unit: f64) -> Shapes<'d> {
        let mut out = Shapes {
            entries: BTreeMap::new(),
            lines: BTreeMap::new(),
            fills: BTreeMap::new(),
            known: RefCell::default(),
            corners_left: Cell::new(CORNERS_MAX),
            unread: RefCell::default(),
        };
        let Some(content) = content else {
            return out;
        };
        let unit_of = |n: Node<'_>| n.attr("units").and_then(plane::unit).unwrap_or(unit);
        for (dictionary, entry) in DICTIONARIES {
            for dictionary in content.all(dictionary) {
                let unit = unit_of(dictionary);
                for entry in dictionary.all(entry) {
                    if let (Some(id), Some(node)) = (entry.attr("id"), entry.children().next()) {
                        out.entries.insert(id, Entry { node, unit });
                    }
                }
            }
        }
        for dictionary in content.all("DictionaryLineDesc") {
            let unit = unit_of(dictionary);
            for entry in dictionary.all("EntryLineDesc") {
                if let (Some(id), Some(node)) = (entry.attr("id"), entry.child("LineDesc")) {
                    out.lines.insert(id, Entry { node, unit });
                }
            }
        }
        for dictionary in content.all("DictionaryFillDesc") {
            for entry in dictionary.all("EntryFillDesc") {
                if let (Some(id), Some(node)) = (entry.attr("id"), entry.child("FillDesc")) {
                    out.fills.insert(id, node);
                }
            }
        }
        out
    }

    /// The shapes that were asked for and are not read
    pub fn unread(&self) -> Vec<String> {
        self.unread.borrow().iter().cloned().collect()
    }

    /// The first shape that an element draws, its `Xform` and `Location` left out
    pub fn of(&self, node: Node<'d>, unit: f64) -> Result<Option<Rc<Drawing>>, ReadError> {
        for child in node.children() {
            if let Some(drawing) = self.shape(child, unit, 0)? {
                return Ok(Some(drawing));
            }
        }
        Ok(None)
    }

    fn take(&self, corners: usize) -> Result<(), ReadError> {
        let left = self.corners_left.get();
        let left = left
            .checked_sub(corners)
            .ok_or(ReadError::Corners(CORNERS_MAX))?;
        self.corners_left.set(left);
        Ok(())
    }

    /// The line width of a shape, nm; `None` where it states no line
    fn line(&self, node: Node<'d>, unit: f64) -> Option<f64> {
        if let Some(line) = node.child("LineDesc") {
            return length(line, "lineWidth", unit);
        }
        let entry = self.lines.get(node.child("LineDescRef")?.attr("id")?)?;
        length(entry.node, "lineWidth", entry.unit)
    }

    fn paint(&self, node: Node<'d>, unit: f64) -> Paint {
        let line = self.line(node, unit);
        let named = || {
            let id = node.child("FillDescRef")?.attr("id")?;
            self.fills.get(id).copied()
        };
        let fill = node.child("FillDesc").or_else(named);
        let width = line.unwrap_or(0.0).max(0.0);
        let is_filled = match fill.and_then(|f| f.attr("fillProperty")) {
            Some("HOLLOW" | "VOID") => false,
            Some(_) => true,
            None => width == 0.0,
        };
        Paint { width, is_filled }
    }

    /// A shape by its element; `None` for an element that is none or is not read
    fn shape(
        &self,
        node: Node<'d>,
        unit: f64,
        depth: usize,
    ) -> Result<Option<Rc<Drawing>>, ReadError> {
        if depth > SHAPE_DEPTH_MAX {
            return Err(ReadError::ShapeDepth(SHAPE_DEPTH_MAX));
        }
        let form = match node.name() {
            "StandardPrimitiveRef" | "UserPrimitiveRef" => return self.named(node, depth),
            "UserSpecial" => {
                let mut pieces = Vec::new();
                for child in node.children() {
                    if let Some(drawing) = self.shape(child, unit, depth)? {
                        pieces.extend(drawing.pieces(Place::SAME));
                    }
                }
                Some(Form::Drawn(pieces))
            }
            _ => self.form(node, unit),
        };
        let Some(form) = form else {
            return Ok(None);
        };
        self.take(form.corners())?;
        let place = Place::xform(node, unit);
        Ok(Some(Rc::new(Drawing { form, place })))
    }

    /// The shape of a dictionary that an element names
    fn named(&self, node: Node<'d>, depth: usize) -> Result<Option<Rc<Drawing>>, ReadError> {
        let Some(id) = node.attr("id") else {
            return Ok(None);
        };
        let known = self.known.borrow().get(id).cloned();
        if let Some(drawing) = known {
            self.take(drawing.form.corners())?;
            return Ok(Some(drawing));
        }
        let Some(entry) = self.entries.get(id) else {
            self.unread
                .borrow_mut()
                .insert("one that its dictionaries do not have".to_owned());
            return Ok(None);
        };
        let drawing = self.shape(entry.node, entry.unit, depth + 1)?;
        if let Some(drawing) = &drawing {
            self.known.borrow_mut().insert(id, drawing.clone());
        }
        Ok(drawing)
    }

    fn form(&self, node: Node<'d>, unit: f64) -> Option<Form> {
        let of = |name: &str| length(node, name, unit).filter(|v| *v >= 0.0);
        let size = || Some([of("width")?, of("height")?]);
        let all = [true; 4];
        // Each with the outline that its line follows
        let (form, edge) = match node.name() {
            "Circle" => {
                let diameter = of("diameter")?;
                return Some(self.circle(node, unit, diameter));
            }
            "RectCenter" => (Form::Rect(size()?), rounded(size()?, 0.0, all)),
            "Oval" => {
                let size = size()?;
                let radius = size[0].min(size[1]) / 2.0;
                (Form::Oval(size), rounded(size, radius, all))
            }
            "RectRound" => {
                let (size, radius, corners) = (size()?, of("radius")?, corners(node));
                let edge = rounded(size, radius, corners);
                let form = if radius == 0.0 || corners == [false; 4] {
                    Form::Rect(size)
                } else if corners == all {
                    Form::Round(size, radius)
                } else {
                    filled(edge.clone())
                };
                (form, edge)
            }
            "RectCham" => {
                let (size, chamfer, corners) = (size()?, of("chamfer")?, corners(node));
                let edge = chamfered(size, chamfer, corners);
                (Form::Cham(size, chamfer, corners), edge)
            }
            "Line" | "Polyline" | "Arc" => return self.stroke(node, unit),
            "Contour" => return self.contour(node, unit),
            "Donut" => return self.donut(node, unit),
            "Outline" => {
                let polygon = node.child("Polygon")?;
                let edge = self.ring(polygon, unit)?;
                (filled(edge.clone()), edge)
            }
            name => {
                let edge = self.outline(node, name, unit)?;
                (filled(edge.clone()), edge)
            }
        };
        let paint = self.paint(node, unit);
        Some(match (paint.is_filled, paint.width > 0.0) {
            (true, false) => form,
            (true, true) => lined(form, edge, paint.width),
            (false, _) => Form::Drawn(closed(&edge, paint.width)),
        })
    }

    /// The corners of the less common outlines
    fn outline(&self, node: Node<'d>, name: &str, unit: f64) -> Option<Vec<P>> {
        let of = |name: &str| length(node, name, unit).filter(|v| *v >= 0.0);
        let size = || Some([of("width")?, of("height")?]);
        match name {
            "Polygon" => self.ring(node, unit),
            "RectCorner" => {
                let low = P::read(node, ["lowerLeftX", "lowerLeftY"], unit)?;
                let high = P::read(node, ["upperRightX", "upperRightY"], unit)?;
                let (other, last) = (P::new(high.x, low.y), P::new(low.x, high.y));
                Some(vec![low, other, high, last])
            }
            "Diamond" => {
                let [w, h] = size()?;
                let corners = [(w, 0.0), (0.0, h), (-w, 0.0), (0.0, -h)];
                Some(corners.map(|(x, y)| P::new(x / 2.0, y / 2.0)).to_vec())
            }
            "Ellipse" => Some(ellipse(size()?)),
            "Hexagon" => Some(regular(6, of("length")?, 0.0)),
            "Octagon" => Some(regular(8, of("length")?, 0.0)),
            "Triangle" => {
                let (base, height) = (of("base")? / 2.0, of("height")? / 2.0);
                let corners = [(-base, -height), (base, -height), (0.0, height)];
                Some(corners.map(|(x, y)| P::new(x, y)).to_vec())
            }
            "Butterfly" | "Moire" | "Thermal" | "Text" => {
                self.unread.borrow_mut().insert(name.to_owned());
                None
            }
            _ => None,
        }
    }

    fn circle(&self, node: Node<'d>, unit: f64, diameter: f64) -> Form {
        let paint = self.paint(node, unit);
        if paint.is_filled {
            // A line around it makes it larger
            return Form::Circle(diameter + paint.width);
        }
        Form::Drawn(vec![Piece::Ring {
            center: P::default(),
            radius: diameter / 2.0,
            width: paint.width,
        }])
    }

    fn donut(&self, node: Node<'d>, unit: f64) -> Option<Form> {
        let of = |name: &str| length(node, name, unit).filter(|v| *v >= 0.0);
        let (outer, inner) = (of("outerDiameter")?, of("innerDiameter")?);
        let ring = |diameter: f64| match node.attr("shape") {
            Some("SQUARE") => rounded([diameter; 2], 0.0, [false; 4]),
            Some("HEXAGON") => regular(6, diameter, 0.0),
            Some("OCTAGON") => regular(8, diameter, 0.0),
            _ => ring::circle(P::default(), diameter / 2.0),
        };
        let holes = if inner > 0.0 {
            vec![ring(inner)]
        } else {
            Vec::new()
        };
        let outer = ring(outer);
        let width = self.paint(node, unit).width;
        Some(Form::Drawn(vec![Piece::Area {
            outer,
            holes,
            width,
        }]))
    }

    /// A polygon with its cutouts
    fn contour(&self, node: Node<'d>, unit: f64) -> Option<Form> {
        let polygon = node.child("Polygon")?;
        let paint = self.paint(polygon, unit);
        let outer = self.ring(polygon, unit)?;
        let holes: Vec<Vec<P>> = node
            .all("Cutout")
            .filter_map(|c| self.ring(c, unit))
            .collect();
        let width = paint.width;
        Some(Form::Drawn(if paint.is_filled {
            vec![Piece::Area {
                outer,
                holes,
                width,
            }]
        } else {
            let edges = std::iter::once(&outer).chain(&holes);
            edges.flat_map(|edge| closed(edge, width)).collect()
        }))
    }

    /// The steps of a polyline or a polygon after its beginning, as straight lines and arcs
    fn steps(&self, node: Node<'d>, unit: f64) -> Option<(P, Vec<Step>)> {
        let begin = P::read(node.child("PolyBegin")?, ["x", "y"], unit)?;
        let mut from = begin;
        let mut steps = Vec::new();
        for step in node.children() {
            let is_curve = match step.name() {
                "PolyStepSegment" => false,
                "PolyStepCurve" => true,
                _ => continue,
            };
            let to = P::read(step, ["x", "y"], unit)?;
            let arc = match is_curve {
                true => Some(Arc {
                    from,
                    to,
                    center: P::read(step, ["centerX", "centerY"], unit)?,
                    clockwise: plane::is_true(step, "clockwise"),
                }),
                false => None,
            };
            steps.push((to, arc));
            from = to;
        }
        Some((begin, steps))
    }

    /// The corners of a closed outline
    pub fn ring(&self, node: Node<'d>, unit: f64) -> Option<Vec<P>> {
        let (begin, steps) = self.steps(node, unit)?;
        let mut out = vec![begin];
        for (to, arc) in steps {
            match arc {
                Some(arc) => arc.corners(&mut out),
                None => out.push(to),
            }
        }
        Some(out)
    }

    /// A line, an arc or several of them
    fn stroke(&self, node: Node<'d>, unit: f64) -> Option<Form> {
        let width = self.line(node, unit).unwrap_or(0.0).max(0.0);
        let ends = || {
            let from = P::read(node, ["startX", "startY"], unit)?;
            Some((from, P::read(node, ["endX", "endY"], unit)?))
        };
        let pieces = match node.name() {
            "Line" => {
                let (from, to) = ends()?;
                vec![Piece::Line {
                    ends: [from, to],
                    width,
                }]
            }
            "Arc" => {
                let (from, to) = ends()?;
                vec![arc_piece(
                    Arc {
                        from,
                        to,
                        center: P::read(node, ["centerX", "centerY"], unit)?,
                        clockwise: plane::is_true(node, "clockwise"),
                    },
                    width,
                )]
            }
            _ => self.edge(node, unit, width)?,
        };
        Some(Form::Drawn(pieces))
    }

    /// The lines and arcs along an outline, arcs kept as such
    pub fn edge(&self, node: Node<'d>, unit: f64, width: f64) -> Option<Vec<Piece>> {
        let (mut from, steps) = self.steps(node, unit)?;
        let mut out = Vec::with_capacity(steps.len());
        for (to, arc) in steps {
            out.push(match arc {
                Some(arc) => arc_piece(arc, width),
                None => Piece::Line {
                    ends: [from, to],
                    width,
                },
            });
            from = to;
        }
        Some(out)
    }
}

/// An area without holes and without a line along its edge
fn plain(outer: Vec<P>) -> Piece {
    Piece::Area {
        outer,
        holes: Vec::new(),
        width: 0.0,
    }
}

fn filled(outer: Vec<P>) -> Form {
    Form::Drawn(vec![plain(outer)])
}

/// A filled shape with a line along its edge, whose round ends round the corners
fn lined(form: Form, edge: Vec<P>, width: f64) -> Form {
    let larger = |[w, h]: Size| [w + width, h + width];
    match form {
        Form::Circle(diameter) => Form::Circle(diameter + width),
        Form::Rect(size) => Form::Round(larger(size), width / 2.0),
        Form::Oval(size) => Form::Oval(larger(size)),
        Form::Round(size, radius) => Form::Round(larger(size), radius + width / 2.0),
        Form::Cham(..) | Form::Drawn(_) => Form::Drawn(vec![Piece::Area {
            outer: edge,
            holes: Vec::new(),
            width,
        }]),
    }
}

fn arc_piece(arc: Arc, width: f64) -> Piece {
    if arc.is_full() {
        return Piece::Ring {
            center: arc.center,
            radius: arc.radius(),
            width,
        };
    }
    Piece::Arc {
        through: [arc.from, arc.at(0.5), arc.to],
        width,
    }
}

/// Lines along a closed outline
fn closed(ring: &[P], width: f64) -> Vec<Piece> {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .filter(|(a, b)| a != b)
        .map(|(a, b)| Piece::Line {
            ends: [*a, *b],
            width,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::xml::Document;
    use super::*;

    const MM: f64 = 1e6;

    /// The shape that `<a>` draws with these dictionaries
    fn drawn(dictionaries: &str, shape: &str) -> Result<Option<Drawing>, ReadError> {
        let text = format!("<r><c>{dictionaries}</c><a>{shape}</a></r>");
        let doc = Document::parse(&text).unwrap();
        let shapes = Shapes::read(doc.root().child("c"), MM);
        let drawing = shapes.of(doc.root().child("a").unwrap(), MM)?;
        Ok(drawing.map(|d| (*d).clone()))
    }

    fn form(shape: &str) -> Form {
        drawn("", shape).unwrap().unwrap().form
    }

    #[test]
    fn standard_shapes() {
        assert_eq!(form(r#"<Circle diameter="1"/>"#), Form::Circle(1e6));
        let size = [2e6, 1e6];
        assert_eq!(
            form(r#"<RectCenter width="2" height="1"/>"#),
            Form::Rect(size)
        );
        assert_eq!(form(r#"<Oval width="2" height="1"/>"#), Form::Oval(size));
        let round = r#"<RectRound width="2" height="1" radius="0.25"/>"#;
        assert_eq!(form(round), Form::Round(size, 0.25e6));
        let cham = r#"<RectCham width="2" height="1" chamfer="0.25" upperLeft="true"/>"#;
        let corners = [true, false, false, false];
        assert_eq!(form(cham), Form::Cham(size, 0.25e6, corners));
        let low = P::new(-1e6, -0.5e6);
        for (shape, high) in [
            (r#"<Diamond width="2" height="1"/>"#, P::new(1e6, 0.5e6)),
            (r#"<Ellipse width="2" height="1"/>"#, P::new(1e6, 0.5e6)),
            (r#"<Triangle base="2" height="1"/>"#, P::new(1e6, 0.5e6)),
            (round, P::new(1e6, 0.5e6)),
            (cham, P::new(1e6, 0.5e6)),
        ] {
            let [a, b] = extent(&form(shape).pieces()).unwrap();
            assert!(a.distance(low) < 2e3 && b.distance(high) < 2e3, "{shape}");
        }
        assert_eq!(drawn("", r#"<Moire diameter="1"/>"#).unwrap(), None);
    }

    /// A dictionary has a unit of its own
    #[test]
    fn shapes_by_name() {
        let dictionaries = r#"
            <DictionaryStandard units="INCH"><EntryStandard id="C"><Circle diameter="0.1"/></EntryStandard></DictionaryStandard>
            <DictionaryLineDesc units="MICRON"><EntryLineDesc id="L"><LineDesc lineWidth="150"/></EntryLineDesc></DictionaryLineDesc>
            <DictionaryUser units="MILLIMETER"><EntryUser id="U"><UserSpecial><StandardPrimitiveRef id="C"/>
                <Line startX="0" startY="0" endX="1" endY="0"><LineDescRef id="L"/></Line></UserSpecial></EntryUser></DictionaryUser>"#;
        let circle = drawn(dictionaries, r#"<StandardPrimitiveRef id="C"/>"#).unwrap();
        assert_eq!(circle.unwrap().form, Form::Circle(0.1 * 25.4e6));
        let user = drawn(dictionaries, r#"<UserPrimitiveRef id="U"/>"#).unwrap();
        let Form::Drawn(pieces) = user.unwrap().form else {
            panic!("pieces");
        };
        assert_eq!(pieces.len(), 2);
        assert!(matches!(pieces[1], Piece::Line { width, .. } if width == 150e3));
        assert_eq!(
            drawn(dictionaries, r#"<UserPrimitiveRef id="X"/>"#).unwrap(),
            None
        );
    }

    #[test]
    fn a_contour_with_an_arc_and_a_cutout() {
        let shape = r#"<Contour><Polygon><PolyBegin x="0" y="0"/><PolyStepSegment x="4" y="0"/>
            <PolyStepCurve x="0" y="4" centerX="0" centerY="0" clockwise="false"/><PolyStepSegment x="0" y="0"/></Polygon>
            <Cutout><PolyBegin x="1" y="1"/><PolyStepSegment x="2" y="1"/><PolyStepSegment x="1" y="2"/></Cutout></Contour>"#;
        let Form::Drawn(pieces) = form(shape) else {
            panic!("pieces");
        };
        let [Piece::Area { outer, holes, .. }] = pieces.as_slice() else {
            panic!("one area, not {} pieces", pieces.len());
        };
        assert!(outer.len() > 20 && holes.len() == 1 && holes[0].len() == 3);
        let far = outer.iter().map(|p| p.x.hypot(p.y)).fold(0.0, f64::max);
        assert!((far - 4e6).abs() < 1.0);
    }

    #[test]
    fn hollow_shapes_are_lines() {
        let line =
            r#"<LineDesc lineWidth="0.1" lineEnd="ROUND"/><FillDesc fillProperty="HOLLOW"/>"#;
        let ring = form(&format!(r#"<Circle diameter="2">{line}</Circle>"#));
        let radius = 1e6;
        let center = P::default();
        let width = 0.1 * MM;
        assert_eq!(
            ring,
            Form::Drawn(vec![Piece::Ring {
                center,
                radius,
                width
            }])
        );
        let rect = form(&format!(
            r#"<RectCenter width="2" height="1">{line}</RectCenter>"#
        ));
        assert!(matches!(rect, Form::Drawn(p) if p.len() == 4));
    }

    /// Shapes that name each other, and a small file that would draw without end
    #[test]
    fn shapes_have_a_limit() {
        let entry = |id: &str, inner: &str| {
            format!(r#"<EntryUser id="{id}"><UserSpecial>{inner}</UserSpecial></EntryUser>"#)
        };
        let of = |id: &str| format!(r#"<UserPrimitiveRef id="{id}"/>"#);
        let dictionary = |entries: String| format!("<DictionaryUser>{entries}</DictionaryUser>");
        let own = dictionary(entry("A", &of("A")));
        assert!(matches!(
            drawn(&own, &of("A")),
            Err(ReadError::ShapeDepth(_))
        ));
        let line = r#"<Line startX="0" startY="0" endX="1" endY="0"/>"#;
        let mut entries = entry("0", &line.repeat(50));
        for i in 1..5 {
            entries += &entry(&i.to_string(), &of(&(i - 1).to_string()).repeat(50));
        }
        let text = format!("<r>{}<a>{}</a></r>", dictionary(entries), of("4"));
        let doc = Document::parse(&text).unwrap();
        let shapes = Shapes::read(Some(doc.root()), MM);
        shapes.corners_left.set(100_000);
        let many = shapes.of(doc.root().child("a").unwrap(), MM);
        assert!(matches!(many, Err(ReadError::Corners(_))));
    }
}
