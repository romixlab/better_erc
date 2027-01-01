//! A KiCad schematic SVG made small enough to commit. kicad-cli draws every text in KiCad's stroke font, one
//! `<path>` per stroke with four decimals, beside an invisible `<text>` copy, and repeats every power symbol and
//! pin in full. The shrunk picture keeps only what is seen:
//!
//! - lengths are whole hundredths of a millimetre: the `viewBox` is in 0.01 mm, so no number has a decimal point;
//! - each text is a `<text>` in a system face, its colour, anchor and size a class; the turned texts sit in one
//!   `<g transform="rotate(-90)">`, their places mapped into it;
//! - the strokes of one style are one path of relative steps, zero-length strokes left out;
//! - a group of strokes and texts drawn more than once the same way (a power symbol, a pin with its name) is
//!   defined once and placed with `<use>`.

mod parse;
mod write;

use std::fmt;

/// A point in hundredths of a millimetre
type Point = (i64, i64);

/// A shape's style in hundredths, as CSS properties: `fill:none;stroke:#966C00;stroke-width:15.24`
#[derive(Clone, PartialEq, Eq, Debug)]
struct Paint(String);

impl Paint {
    /// Whether the shape is filled: a filled shape is drawn under the strokes and never joins another
    fn filled(&self) -> bool {
        !self.0.split(';').any(|p| p == "fill:none")
    }
}

/// How a text looks: its colour, its anchor other than `start`, its size in hundredths
#[derive(Clone, PartialEq, Eq, Debug)]
struct Look {
    fill: String,
    anchor: Option<String>,
    size: i64,
}

/// A turn by a whole number of quarters (90 degrees each, clockwise as SVG counts) about a centre
#[derive(Clone, Copy, Debug)]
struct Turn {
    quarters: i64,
    centre: Point,
}

/// One text as kicad-cli places it: at `at`, turned about the turn's centre
#[derive(Debug)]
struct Text {
    look: Look,
    at: Point,
    turn: Option<Turn>,
    /// As written in the SVG, entities escaped, KiCad's `~{...}` overbars unchanged
    content: String,
    /// The width of KiCad's stroke-font text
    length: Option<i64>,
}

#[derive(Debug)]
enum Shape {
    /// Runs of straight strokes, each from its first point
    Lines {
        runs: Vec<Vec<Point>>,
        closed: bool,
    },
    Circle {
        centre: Point,
        r: i64,
    },
}

/// One drawn thing, in paint order
#[derive(Debug)]
enum Item {
    Shape { paint: Paint, shape: Shape },
    Text(Text),
}

/// What stops a picture from being shrunk: something kicad-cli does not write today
#[derive(Debug)]
pub enum ShrinkError {
    /// A number that is not one, or far off any sheet
    Number(String),
    /// A path command other than `M`, `L`, `A` and `Z`, or an arc of an ellipse
    Path(String),
    /// A transform other than a turn by quarters
    Transform(String),
    /// An element without an attribute it needs
    Missing(&'static str, String),
}

impl fmt::Display for ShrinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(n) => write!(f, "not a length: {n}"),
            Self::Path(d) => write!(f, "path with an unknown command: {d}"),
            Self::Transform(t) => write!(f, "transform other than quarter turns: {t}"),
            Self::Missing(name, tag) => write!(f, "no {name} in {tag}"),
        }
    }
}

impl std::error::Error for ShrinkError {}

/// The SVG with only what is seen, in the shortest form this module knows
pub fn shrink(svg: &str) -> Result<String, ShrinkError> {
    let (root, items) = parse::parse(svg)?;
    write::document(root.unwrap_or("<svg>"), &items)
}
