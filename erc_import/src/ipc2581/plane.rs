//! Lengths, places and turns of an IPC-2581 file. A file states lengths in its own unit with y upwards; the reader
//! counts in nanometres and keeps y upwards until [`P::on_board`], where the layout's y points down.

use super::xml::Node;
use erc_model::footprint::deg360;
use erc_model::layout::Pt;

/// How far from the origin anything may lie, nm: what the 32 bits of a fill corner hold
const PLACE_NM_MAX: f64 = i32::MAX as f64;
/// The largest factor of an `Xform`, and one by it the smallest
const SCALE_MAX: f64 = 1_000.0;

const NM_PER_MM: f64 = 1e6;
const NM_PER_INCH: f64 = 25.4e6;
const NM_PER_MICRON: f64 = 1e3;

/// Nanometres in the unit that a `units` attribute names
pub(super) fn unit(name: &str) -> Option<f64> {
    match name.to_ascii_uppercase().as_str() {
        "MILLIMETER" | "MM" => Some(NM_PER_MM),
        "INCH" => Some(NM_PER_INCH),
        "MICRON" => Some(NM_PER_MICRON),
        _ => None,
    }
}

/// A number of an attribute
pub(super) fn number(node: Node<'_>, name: &str) -> Option<f64> {
    node.attr(name)?
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
}

/// A length of an attribute, nm; `None` too for one that no board has
pub(super) fn length(node: Node<'_>, name: &str, unit: f64) -> Option<f64> {
    Some(number(node, name)? * unit).filter(|v| v.abs() <= PLACE_NM_MAX)
}

/// Whether an attribute says true; the revisions before B write it in capitals
pub(super) fn is_true(node: Node<'_>, name: &str) -> bool {
    node.attr(name)
        .is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1")
}

/// A place in nm with y upwards
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct P {
    pub x: f64,
    pub y: f64,
}

impl P {
    pub const fn new(x: f64, y: f64) -> P {
        P { x, y }
    }

    /// The place that two attributes give
    pub fn read(node: Node<'_>, names: [&str; 2], unit: f64) -> Option<P> {
        let [x, y] = names;
        Some(P::new(length(node, x, unit)?, length(node, y, unit)?))
    }

    pub fn plus(self, other: P) -> P {
        P::new(self.x + other.x, self.y + other.y)
    }

    pub fn minus(self, other: P) -> P {
        P::new(self.x - other.x, self.y - other.y)
    }

    pub fn distance(self, other: P) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// The same place in the layout, whose y points down. Every length of a file is inside the limit; only scaled
    /// shapes inside each other could leave it, and they stop there.
    pub fn on_board(self) -> Pt {
        let whole = |v: f64| v.clamp(-PLACE_NM_MAX, PLACE_NM_MAX).round() as i64;
        Pt::new(whole(self.x), whole(-self.y))
    }
}

/// The sine and the cosine of an angle in degrees, exact at right angles
fn sin_cos(degrees: f64) -> (f64, f64) {
    match deg360(degrees) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        other => other.to_radians().sin_cos(),
    }
}

/// How something is put on something else: turned, mirrored, scaled and moved
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    /// Where the unit vectors along x and y go
    x: P,
    y: P,
    pub at: P,
}

impl Place {
    pub const SAME: Place = Place {
        x: P::new(1.0, 0.0),
        y: P::new(0.0, 1.0),
        at: P::new(0.0, 0.0),
    };

    pub fn moved(at: P) -> Place {
        Place { at, ..Place::SAME }
    }

    /// Turned counter-clockwise, then mirrored left to right where asked: the order that the `Xform` of a part on the
    /// back has in the files of Allegro and KiCad
    pub fn turned(degrees: f64, mirrored: bool) -> Place {
        let (s, c) = sin_cos(degrees);
        let side = if mirrored { -1.0 } else { 1.0 };
        Place {
            x: P::new(side * c, s),
            y: P::new(-side * s, c),
            at: P::default(),
        }
    }

    /// The `Xform` of an element, or [`Place::SAME`]: the shape is moved by its offset, scaled, turned, mirrored
    pub fn xform(node: Node<'_>, unit: f64) -> Place {
        let Some(x) = node.child("Xform") else {
            return Place::SAME;
        };
        let turned = Place::turned(number(x, "rotation").unwrap_or(0.0), is_true(x, "mirror"));
        let scale = number(x, "scale")
            .filter(|s| (1.0 / SCALE_MAX..=SCALE_MAX).contains(s))
            .unwrap_or(1.0);
        let offset = P::new(
            length(x, "xOffset", unit).unwrap_or(0.0),
            length(x, "yOffset", unit).unwrap_or(0.0),
        );
        let scaled = Place {
            x: P::new(turned.x.x * scale, turned.x.y * scale),
            y: P::new(turned.y.x * scale, turned.y.y * scale),
            at: P::default(),
        };
        scaled.of(Place::moved(offset))
    }

    /// The `Xform` and the `Location` of an element; without a location it stays at the origin
    pub fn read(node: Node<'_>, unit: f64) -> Place {
        let at = node
            .child("Location")
            .and_then(|l| P::read(l, ["x", "y"], unit));
        Place::moved(at.unwrap_or_default()).of(Place::xform(node, unit))
    }

    /// Where a place of the thing goes
    pub fn to(self, p: P) -> P {
        self.at.plus(self.along(p))
    }

    /// Where a step goes: turned and mirrored, not moved
    pub fn along(self, p: P) -> P {
        P::new(
            self.x.x * p.x + self.y.x * p.y,
            self.x.y * p.x + self.y.y * p.y,
        )
    }

    /// First `inner`, then this
    pub fn of(self, inner: Place) -> Place {
        Place {
            x: self.along(inner.x),
            y: self.along(inner.y),
            at: self.to(inner.at),
        }
    }

    pub fn is_mirrored(self) -> bool {
        self.x.x * self.y.y - self.x.y * self.y.x < 0.0
    }

    /// How much larger it makes things
    pub fn scale(self) -> f64 {
        self.x.x.hypot(self.x.y)
    }

    /// The angle, degrees counter-clockwise, of a shape that is the same mirrored left to right
    pub fn angle(self) -> f64 {
        let along = self.x.y.atan2(self.x.x).to_degrees();
        deg360(if self.is_mirrored() {
            along - 180.0
        } else {
            along
        })
    }

    /// The rotation of a part in the layout, in degrees from -180 (left out) to 180. On the back it is that of the part
    /// flipped over its x axis and then turned, where the file turns first and mirrors left to right.
    pub fn part_rotation(self) -> f64 {
        let angle = deg360(if self.is_mirrored() {
            self.angle() + 180.0
        } else {
            self.angle()
        });
        if angle > 180.0 { angle - 360.0 } else { angle }
    }
}

#[cfg(test)]
mod tests {
    use super::super::xml::Document;
    use super::*;
    use erc_model::layout::pt_mm;

    #[test]
    fn units() {
        let doc = Document::parse(r#"<a x="0.1" y="-2" big="1e9" bad="x"/>"#).unwrap();
        let at = |u: &str| P::read(doc.root(), ["x", "y"], unit(u).unwrap()).map(P::on_board);
        assert_eq!(at("MILLIMETER"), Some(pt_mm(0.1, 2.0)));
        assert_eq!(at("INCH"), Some(pt_mm(2.54, 50.8)));
        assert_eq!(at("MICRON"), Some(pt_mm(0.0001, 0.002)));
        assert_eq!(unit("FURLONG"), None);
        for name in ["big", "bad", "none"] {
            assert_eq!(length(doc.root(), name, NM_PER_MM), None, "{name}");
        }
    }

    /// The layout's y points down, and a turn stays counter-clockwise for who looks at it
    #[test]
    fn y_points_down_on_the_board() {
        let up = Place::turned(90.0, false).to(P::new(1e6, 0.0));
        assert_eq!(up.on_board(), pt_mm(0.0, -1.0));
        assert_eq!(
            erc_model::footprint::rotate(pt_mm(1.0, 0.0), 90.0),
            pt_mm(0.0, -1.0)
        );
    }

    /// An `Xform` turns first and mirrors then
    #[test]
    fn turned_then_mirrored() {
        let text =
            r#"<a><Xform rotation="90" mirror="TRUE" xOffset="1"/><Location x="10" y="20"/></a>"#;
        let doc = Document::parse(text).unwrap();
        let place = Place::read(doc.root(), NM_PER_MM);
        assert_eq!(place.at.on_board(), pt_mm(10.0, -21.0));
        assert_eq!(place.along(P::new(0.0, 1e6)).on_board(), pt_mm(1.0, 0.0));
        assert!(place.is_mirrored());
    }

    #[test]
    fn angles() {
        for degrees in [0.0, 30.0, 90.0, 225.0] {
            assert_eq!(Place::turned(degrees, false).angle(), degrees);
            let mirrored = Place::turned(degrees, true);
            assert_eq!(mirrored.angle(), deg360(-degrees));
        }
        assert_eq!(Place::turned(0.0, true).part_rotation(), 180.0);
        assert_eq!(Place::turned(180.0, true).part_rotation(), 0.0);
        assert_eq!(Place::turned(270.0, false).part_rotation(), -90.0);
        // On the back: flipped over the x axis and turned gives the same as turned and mirrored left to right
        let (pin, place) = (P::new(3e6, 1e6), Place::turned(35.0, true));
        let flipped = P::new(pin.x, -pin.y).on_board();
        let turned = erc_model::footprint::rotate(flipped, place.part_rotation());
        let other = place.to(pin).on_board();
        assert!((turned.x - other.x).abs() <= 1 && (turned.y - other.y).abs() <= 1);
    }
}
