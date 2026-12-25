//! What is drawn: figures, texts and the points where wires meet a symbol.
//!
//! Lengths are nanometres, y points down. In an object with a [`Place`] the points are relative to it, and turned and
//! mirrored with it. In any other object they are points of the sheet.

use crate::id::ScopeId;
use crate::value::{Word, words};

/// A point: x, y.
pub type Point = [i64; 2];

/// Where a symbol is drawn, in nanometres, y down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub x: i64,
    pub y: i64,
    /// Quarter turns counterclockwise, 0 to 3.
    pub quarter_turns: u8,
    /// Mirrored left to right, before the turn.
    pub mirrored: bool,
}

/// A colour: red, green, blue, and how opaque it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour(pub [u8; 4]);

/// How a line is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pen {
    /// 0 for the viewer's own width.
    pub width: i64,
    pub dash: Dash,
    /// `None` for the viewer's own colour.
    pub colour: Option<Colour>,
}

/// What fills a figure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    #[default]
    Empty,
    /// The colour of its line.
    Line,
    /// The viewer's colour for the ground of a symbol.
    Ground,
    Colour(Colour),
}

/// A text as drawn. It reads left to right or upwards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Writing {
    /// Lines are divided by `\n`; `~{...}` is a bar above. What an empty one shows, the kind of the object says.
    pub text: String,
    pub at: Point,
    /// It reads upwards.
    pub upwards: bool,
    /// Width and height of a letter.
    pub size: Point,
    pub bold: bool,
    pub italic: bool,
    /// Which part of the text is at the point, along the reading direction and across it.
    pub along: Along,
    pub across: Across,
    pub colour: Option<Colour>,
}

/// The outline of a figure, on the middle of its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Figure {
    /// Two opposite corners.
    Rect([Point; 2]),
    Circle {
        centre: Point,
        radius: i64,
    },
    /// Its start, a point on it and its end.
    Arc([Point; 3]),
    /// Closed when it ends where it starts.
    Path(Vec<Point>),
    /// A cubic curve: its ends, and the two control points between them.
    Curve([Point; 4]),
    Text(Writing),
}

/// A figure with its look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub figure: Figure,
    /// `None` for a figure without a line. A text has no use for it.
    pub pen: Option<Pen>,
    pub fill: Fill,
}

/// Where a wire meets a terminal of a symbol.
///
/// Its name and number keep to their side of its line whatever the turn: one above a level line is left of an upright one,
/// one below it is right of it. [`Contact::on_sheet`] does so.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contact {
    /// The terminal: the name of its field in the device (`a`, `drain`, `control_plus`), or of the pin in `pins`.
    pub terminal: String,
    /// The point where a wire ends.
    pub at: Point,
    /// The other end of the pin's line, at the body.
    pub root: Point,
    /// It is not drawn, but a wire can end there.
    pub hidden: bool,
    /// The pin's name and number where they are drawn.
    pub name: Option<Writing>,
    pub number: Option<Writing>,
}

/// A sheet that an object means. Text forms name it; everywhere else it is an id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SheetRef {
    Id(ScopeId),
    Name(String),
}

impl std::fmt::Display for SheetRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SheetRef::Id(id) => write!(f, "{id}"),
            SheetRef::Name(n) => write!(f, "{n:?}"),
        }
    }
}

impl Colour {
    /// Reads `#rrggbb` or `#rrggbbaa`.
    pub fn parse(text: &str) -> Option<Colour> {
        let digits = text.strip_prefix('#')?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) || !matches!(digits.len(), 6 | 8) {
            return None;
        }
        let n = u32::from_str_radix(digits, 16).ok()?;
        let whole = if digits.len() == 6 { n << 8 | 0xff } else { n };
        Some(Colour(whole.to_be_bytes()))
    }
}

impl std::fmt::Display for Colour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b, a] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")?;
        if a < 255 {
            write!(f, "{a:02x}")
        } else {
            Ok(())
        }
    }
}

impl Place {
    /// The point of the sheet for a point relative to the place.
    pub fn on_sheet(&self, p: Point) -> Point {
        let [x, y] = self.turned(p);
        [x.saturating_add(self.x), y.saturating_add(self.y)]
    }

    /// The point relative to the place for a point of the sheet.
    pub fn from_sheet(&self, [x, y]: Point) -> Point {
        self.turned_back([x.saturating_sub(self.x), y.saturating_sub(self.y)])
    }

    fn turned(&self, [x, y]: Point) -> Point {
        let x = if self.mirrored { x.saturating_neg() } else { x };
        (0..self.quarter_turns % 4).fold([x, y], |[x, y], _| [y, x.saturating_neg()])
    }

    fn turned_back(&self, p: Point) -> Point {
        let turn = |[x, y]: Point, _| [y.saturating_neg(), x];
        let [x, y] = (0..self.quarter_turns % 4).fold(p, turn);
        [if self.mirrored { x.saturating_neg() } else { x }, y]
    }
}

impl Writing {
    /// The text with its point moved by `at`, and its direction by `turn`.
    ///
    /// A text stays readable: where a turn or a mirror would set it on its head, its alignments change sides instead.
    fn moved(&self, at: impl Fn(Point) -> Point, turn: impl Fn(Point) -> Point) -> Writing {
        let (reads, up) = if self.upwards {
            ([0, -1], [-1, 0])
        } else {
            ([1, 0], [0, -1])
        };
        let (reads, up) = (turn(reads), turn(up));
        let upwards = reads[0] == 0;
        let ahead = if upwards { [0, -1] } else { [1, 0] };
        let above = if upwards { [-1, 0] } else { [0, -1] };
        Writing {
            at: at(self.at),
            upwards,
            along: if reads == ahead {
                self.along
            } else {
                self.along.other()
            },
            across: if up == above {
                self.across
            } else {
                self.across.other()
            },
            ..self.clone()
        }
    }

    /// The text of an object with a place, as it is on the sheet.
    pub fn on_sheet(&self, place: &Place) -> Writing {
        self.moved(|p| place.on_sheet(p), |p| place.turned(p))
    }

    /// A text of the sheet, as an object with a place has it.
    pub fn from_sheet(&self, place: &Place) -> Writing {
        self.moved(|p| place.from_sheet(p), |p| place.turned_back(p))
    }
}

impl Contact {
    /// Moves a text with `moved` and leaves it on its side of the line through `at`, which gets to `to`.
    fn beside(at: Point, to: Point, w: &Writing, moved: Writing) -> Writing {
        let side = |w: &Writing| if w.upwards { 0 } else { 1 };
        let off = w.at[side(w)].saturating_sub(at[side(w)]);
        let mut out = Writing {
            across: w.across,
            ..moved
        };
        let across = side(&out);
        out.at[across] = to[across].saturating_add(off);
        out
    }

    fn moved(&self, at: impl Fn(Point) -> Point, writing: impl Fn(&Writing) -> Writing) -> Contact {
        let to = at(self.at);
        let text = |w: &Option<Writing>| {
            let w = w.as_ref()?;
            Some(Contact::beside(self.at, to, w, writing(w)))
        };
        Contact {
            terminal: self.terminal.clone(),
            at: to,
            root: at(self.root),
            hidden: self.hidden,
            name: text(&self.name),
            number: text(&self.number),
        }
    }

    /// The contact of a symbol that stands at this place, as it is on the sheet.
    pub fn on_sheet(&self, place: &Place) -> Contact {
        self.moved(|p| place.on_sheet(p), |w| w.on_sheet(place))
    }

    /// A contact of the sheet, as the symbol at this place has it.
    pub fn from_sheet(&self, place: &Place) -> Contact {
        self.moved(|p| place.from_sheet(p), |w| w.from_sheet(place))
    }
}

impl Along {
    fn other(self) -> Along {
        match self {
            Along::Left => Along::Right,
            Along::Middle => Along::Middle,
            Along::Right => Along::Left,
        }
    }
}

impl Across {
    fn other(self) -> Across {
        match self {
            Across::Top => Across::Bottom,
            Across::Middle => Across::Middle,
            Across::Bottom => Across::Top,
        }
    }
}

impl Figure {
    fn moved(&self, at: impl Fn(Point) -> Point, writing: impl Fn(&Writing) -> Writing) -> Figure {
        match self {
            // The same two corners whatever the turn: least x and y first
            Figure::Rect(corners) => {
                let [[a, b], [c, d]] = corners.map(at);
                Figure::Rect([[a.min(c), b.min(d)], [a.max(c), b.max(d)]])
            }
            Figure::Circle { centre, radius } => Figure::Circle {
                centre: at(*centre),
                radius: *radius,
            },
            Figure::Arc(p) => Figure::Arc(p.map(at)),
            Figure::Path(p) => Figure::Path(p.iter().map(|p| at(*p)).collect()),
            Figure::Curve(p) => Figure::Curve(p.map(at)),
            Figure::Text(w) => Figure::Text(writing(w)),
        }
    }

    /// The figure of an object with a place, as it is on the sheet.
    pub fn on_sheet(&self, place: &Place) -> Figure {
        self.moved(|p| place.on_sheet(p), |w| w.on_sheet(place))
    }

    /// A figure of the sheet, as an object with a place has it.
    pub fn from_sheet(&self, place: &Place) -> Figure {
        self.moved(|p| place.from_sheet(p), |w| w.from_sheet(place))
    }

    /// Its points and texts, to tell one from another.
    pub(crate) fn traits(&self, out: &mut Vec<String>) {
        let mut points = |p: &[Point]| out.extend(p.iter().map(|[x, y]| format!("{x} {y}")));
        match self {
            Figure::Rect(p) => points(p),
            Figure::Circle { centre, radius } => points(&[*centre, [*radius, 0]]),
            Figure::Arc(p) => points(p),
            Figure::Path(p) => points(p),
            Figure::Curve(p) => points(p),
            Figure::Text(w) => {
                points(&[w.at]);
                out.push(w.text.clone());
            }
        }
    }
}

words! {
    /// How a line is broken.
    Dash {
        Plain = "default", Solid = "solid", Dash = "dash", Dot = "dot", DashDot = "dash_dot",
        DashDotDot = "dash_dot_dot",
    }
    /// The part of a text that is at its point, along the reading direction.
    Along { Middle = "middle", Left = "left", Right = "right" }
    /// The part of a text that is at its point, across the reading direction.
    Across { Middle = "middle", Top = "top", Bottom = "bottom" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> impl Iterator<Item = Place> {
        [false, true].into_iter().flat_map(|mirrored| {
            (0..4).map(move |quarter_turns| Place {
                x: 1000,
                y: -500,
                quarter_turns,
                mirrored,
            })
        })
    }

    #[test]
    fn a_quarter_turn_takes_right_to_up_and_a_mirror_comes_first() {
        let turned = Place {
            quarter_turns: 1,
            ..Place::default()
        };
        assert_eq!(turned.on_sheet([10, 0]), [0, -10]);
        let both = Place {
            mirrored: true,
            ..turned
        };
        assert_eq!(both.on_sheet([10, 0]), [0, 10]);
    }

    #[test]
    fn every_place_gives_back_what_it_was_given() {
        for place in places() {
            for upwards in [false, true] {
                let writing = Writing {
                    text: "R1".into(),
                    at: [30, 70],
                    upwards,
                    along: Along::Left,
                    across: Across::Bottom,
                    ..Writing::default()
                };
                assert_eq!(
                    writing.on_sheet(&place).from_sheet(&place),
                    writing,
                    "{place:?}"
                );
                let figures = [
                    Figure::Rect([[-10, -20], [30, 40]]),
                    Figure::Arc([[0, 0], [5, 5], [10, 0]]),
                    Figure::Text(writing),
                ];
                for f in figures {
                    assert_eq!(f.on_sheet(&place).from_sheet(&place), f, "{place:?}");
                }
            }
        }
    }

    #[test]
    fn the_number_of_a_pin_stays_above_its_line_or_left_of_it() {
        let number = Writing {
            at: [50, -10],
            across: Across::Bottom,
            ..Writing::default()
        };
        let contact = Contact {
            at: [100, 0],
            number: Some(number),
            ..Contact::default()
        };
        for place in places() {
            let there = contact.on_sheet(&place);
            let number = there.number.as_ref().unwrap();
            let off = [number.at[0] - there.at[0], number.at[1] - there.at[1]];
            assert_eq!(off[usize::from(!number.upwards)], -10, "{place:?}");
            assert_eq!(number.across, Across::Bottom);
            assert_eq!(there.from_sheet(&place), contact, "{place:?}");
        }
    }

    #[test]
    fn a_text_turned_on_its_head_stays_readable_and_covers_the_same_place() {
        let writing = Writing {
            at: [10, 0],
            along: Along::Left,
            across: Across::Bottom,
            ..Writing::default()
        };
        let place = Place {
            quarter_turns: 2,
            ..Place::default()
        };
        let there = writing.on_sheet(&place);
        assert_eq!(there.at, [-10, 0]);
        assert!(!there.upwards);
        assert_eq!((there.along, there.across), (Along::Right, Across::Top));
    }
}
