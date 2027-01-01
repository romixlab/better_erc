//! The schematic drawing: what each sheet looks like (`NET-26`), beyond the labels and flags of the board graph.
//! Paper and title block, placed symbols with their body box, pins and fields, labels, wires, buses, junctions,
//! free text, text boxes, tables and graphics, every text with its box computed from KiCad's stroke font. One
//! [`SheetGeometry`] per sheet file: a file used twice is drawn once. Things are named, not linked by id: a sheet
//! by its file, a part by its reference, so the geometry stays valid through [`crate::Board::canonicalize`]. On boards
//! joined as one, a sheet names its linked board too.

use crate::design::{EcadPinType, LabelKind};
use crate::drawing_sheet::SheetTemplate;
use crate::layout::Pt;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub use crate::theme::{Theme, ThemeKey};
pub use draw_check::{Dir, HAlign, Rect, Segment, Shape, Text, VAlign, text_rect};

/// Every sheet file of a board
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Geometry {
    pub sheets: Vec<SheetGeometry>,
}

impl Geometry {
    /// The sheets of the board that `part` is on: all of them, unless boards are joined as one. None for a part that
    /// is not drawn.
    pub fn sheets_with(&self, part: &crate::Part) -> impl Iterator<Item = &SheetGeometry> {
        let draws = |s: &&SheetGeometry| {
            let mut symbols = s.symbols.iter();
            symbols.any(|y| part.units.iter().any(|u| u.uuid == y.uuid))
        };
        let on = self.sheets.iter().find(draws).map(|s| &s.linked_board);
        let all = self.sheets.iter();
        all.filter(move |s| on.is_some_and(|on| *on == s.linked_board))
    }
}

/// A colour as a file writes it: red, green, blue 0..255; alpha 0..1
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Colour {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Colour {
    /// A colour as KiCad's settings write it, `rgb(r, g, b)` or `rgba(r, g, b, a)`; `None` for another text and for
    /// alpha 0, KiCad's "not set"
    pub fn parse(text: &str) -> Option<Colour> {
        Colour::read(text).filter(|c| c.a > 0.0)
    }

    /// As [`Colour::parse`], with a colour of alpha 0 as it is: in a theme it says that a thing does not show
    pub fn read(text: &str) -> Option<Colour> {
        let (head, rest) = text.trim().split_once('(')?;
        let mut parts = rest.strip_suffix(')')?.split(',').map(str::trim);
        let mut byte = || parts.next()?.parse::<u8>().ok();
        let (r, g, b) = (byte()?, byte()?, byte()?);
        let a = match (head, parts.next()) {
            ("rgb", None) => 1.0,
            ("rgba", Some(a)) => a.parse().ok()?,
            _ => return None,
        };
        Some(Colour { r, g, b, a })
    }
}

impl std::fmt::Display for Colour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "rgb({}, {}, {})", self.r, self.g, self.b)
    }
}

/// A stroke as a file writes it
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    /// 0 for the theme's default
    pub width: i64,
    /// `solid`, `dash`, `dot`, `dash_dot`, `default`
    pub style: String,
    pub colour: Option<Colour>,
}

/// What fills a closed shape of a library symbol
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ShapeFill {
    #[default]
    None,
    /// The colour of its own line
    Outline,
    /// The theme's colour for the ground of a symbol
    Background,
    /// A colour of its own
    Colour(Colour),
}

/// The outline of a graphic of a library symbol, on the centreline of its stroke
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Outline {
    Rect(Rect),
    Circle {
        centre: Pt,
        radius: i64,
    },
    /// From `start` through `mid` to `end`
    Arc {
        start: Pt,
        mid: Pt,
        end: Pt,
    },
    /// Closed when it ends where it starts
    Polyline(Vec<Pt>),
    /// A cubic curve by its ends and the control points between them
    Bezier([Pt; 4]),
}

impl Outline {
    /// The outline with each point moved by `f`, a rotation, mirror or shift
    #[must_use]
    pub fn map(&self, f: impl Fn(Pt) -> Pt) -> Outline {
        match self {
            Outline::Rect(r) => Outline::Rect(Rect::of(f(r.min), f(r.max))),
            Outline::Circle { centre, radius } => Outline::Circle {
                centre: f(*centre),
                radius: *radius,
            },
            Outline::Arc { start, mid, end } => Outline::Arc {
                start: f(*start),
                mid: f(*mid),
                end: f(*end),
            },
            Outline::Polyline(points) => Outline::Polyline(points.iter().map(|p| f(*p)).collect()),
            Outline::Bezier(points) => Outline::Bezier(points.map(f)),
        }
    }
}

/// A graphic of a library symbol as placed, whole and with its look
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnShape {
    pub outline: Outline,
    /// A negative width is a shape without a line
    pub stroke: Stroke,
    pub fill: ShapeFill,
}

/// A pin of a placed symbol
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnPin {
    pub number: String,
    pub name: String,
    pub etype: EcadPinType,
    /// The connection point
    pub at: Pt,
    /// Which way a wire leaves the pin: from the body out past the connection point
    pub outward: Dir,
    pub length: i64,
    pub hidden: bool,
    /// The pin name as drawn, when shown
    pub name_box: Option<Rect>,
    /// The pin number as drawn, when shown
    pub number_box: Option<Rect>,
    /// The name with its size, alignment and markup, in `name_box`
    #[serde(default)]
    pub name_text: Option<Text>,
    /// The number with its size and alignment, in `number_box`
    #[serde(default)]
    pub number_text: Option<Text>,
    /// The pads a pin map gives it; empty for a pin that goes to the pad of its number
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pads: Vec<String>,
}

impl DrawnPin {
    /// The end of the pin at the body
    pub fn root(&self) -> Pt {
        let (dx, dy) = self.outward.step();
        Pt::new(self.at.x - dx * self.length, self.at.y - dy * self.length)
    }

    /// The numbers of the board's pins it stands for: its pads by the pin map, else its number, several for a stacked
    /// pin (`[1,3-5]`)
    pub fn numbers(&self) -> Vec<String> {
        if self.pads.is_empty() {
            stacked_numbers(&self.number)
        } else {
            self.pads.clone()
        }
    }
}

/// Pin numbers of a stacked pin (`[1,2,5-7]`), or the number itself
pub fn stacked_numbers(number: &str) -> Vec<String> {
    let Some(inner) = number.strip_prefix('[').and_then(|n| n.strip_suffix(']')) else {
        return vec![number.to_string()];
    };
    let mut out = Vec::new();
    for part in inner.split(',') {
        let part = part.trim();
        if let Some((a, b)) = part.split_once('-')
            && let (Ok(a), Ok(b)) = (a.parse::<u64>(), b.parse::<u64>())
            && a <= b
            && b - a < 10_000
        {
            out.extend((a..=b).map(|n| n.to_string()));
        } else if !part.is_empty() {
            out.push(part.to_string());
        }
    }
    if out.is_empty() {
        vec![number.to_string()]
    } else {
        out
    }
}

/// A field of a placed symbol
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnField {
    pub name: String,
    pub text: Text,
    /// The text's own colour; `None` for the theme's
    pub text_colour: Option<Colour>,
    pub hidden: bool,
}

/// A placed symbol: one unit of a part, or a power symbol
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnSymbol {
    /// The reference without a unit letter
    pub reference: String,
    pub lib_id: String,
    pub unit: u32,
    /// A power or ground symbol; `value` names its net
    pub power: bool,
    /// The Value field
    pub value: String,
    pub at: Pt,
    /// Degrees, counter-clockwise as KiCad writes it
    pub rotation: i32,
    pub mirror: Option<char>,
    /// The library graphics as placed, pins left out; `None` for a symbol drawn with pins alone
    pub body: Option<Rect>,
    /// The room the library graphics take, for the checks: a curve in straight pieces, a Bezier curve as its box
    #[serde(default)]
    pub shapes: Vec<Shape>,
    /// The library graphics as placed, one for each in the file's order, to draw them
    #[serde(default)]
    pub graphics: Vec<DrawnShape>,
    /// The texts among the library graphics
    #[serde(default)]
    pub texts: Vec<DrawnText>,
    /// The stroke colour the library graphics set; `None` for the theme's
    pub colour: Option<Colour>,
    pub pins: Vec<DrawnPin>,
    pub fields: Vec<DrawnField>,
    pub uuid: String,
    /// The line of `(symbol` in the file
    pub line: Option<u32>,
}

impl DrawnSymbol {
    /// The body with its pins
    pub fn outline(&self) -> Rect {
        let pins = self.pins.iter().filter(|p| !p.hidden).map(|p| p.at);
        let around = Rect::around(pins.chain([self.at])).unwrap_or_default();
        self.body.map_or(around, |b| {
            if self.pins.iter().any(|p| !p.hidden) {
                b.union(Rect::around(self.pins.iter().map(|p| p.at)).unwrap_or(b))
            } else {
                b
            }
        })
    }
}

/// A label, as drawn
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnLabel {
    pub kind: LabelKind,
    /// The connection point
    pub at: Pt,
    /// `input`, `output`, ... for a global or hierarchical label
    pub shape: Option<String>,
    /// The name; [`Text::at`] is where it starts to be drawn, not the connection point
    pub text: Text,
    /// The text's own colour; `None` for the theme's
    pub text_colour: Option<Colour>,
    /// Everything drawn: the name and, for a global or hierarchical label, its flag
    pub bbox: Rect,
    /// The direction the text runs from the connection point
    pub runs: Dir,
    pub uuid: String,
    pub line: Option<u32>,
}

/// A free text item
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnText {
    pub text: Text,
    /// The text's own colour; `None` for the theme's
    pub text_colour: Option<Colour>,
    pub uuid: String,
    pub line: Option<u32>,
}

/// A text box or a table cell
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnTextBox {
    pub rect: Rect,
    pub stroke: Stroke,
    pub fill: Option<Colour>,
    /// The text inside, as shown; its box is the text's extent, inside `rect` when it fits
    pub text: Text,
    /// The text's own colour; `None` for the theme's
    pub text_colour: Option<Colour>,
    pub uuid: String,
    pub line: Option<u32>,
}

/// A table
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnTable {
    pub rect: Rect,
    pub cells: Vec<DrawnTextBox>,
    pub uuid: String,
    pub line: Option<u32>,
}

/// A graphic line or shape on the sheet
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnGraphic {
    /// `polyline`, `rectangle`, `circle`, `arc`, `bezier`
    pub kind: String,
    /// The points as written; a rectangle by its two corners
    pub points: Vec<Pt>,
    pub bbox: Rect,
    pub stroke: Stroke,
    pub fill: Option<Colour>,
    pub uuid: String,
    pub line: Option<u32>,
}

/// A wire or a bus segment
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnWire {
    pub a: Pt,
    pub b: Pt,
    pub stroke: Stroke,
    pub uuid: String,
    pub line: Option<u32>,
}

impl DrawnWire {
    /// The straight segment the wire runs along
    pub fn segment(&self) -> Segment {
        Segment::new(self.a, self.b)
    }

    pub fn bbox(&self) -> Rect {
        self.segment().bbox()
    }
}

/// A pin of a sheet symbol
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnSheetPin {
    pub name: String,
    pub shape: String,
    pub at: Pt,
    /// The side of the sheet box it sits on
    pub side: Dir,
    pub text: Text,
    /// The text's own colour; `None` for the theme's
    pub text_colour: Option<Colour>,
}

/// A sheet symbol: a box in the parent sheet
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrawnSheet {
    pub rect: Rect,
    pub name: String,
    pub file: String,
    pub pins: Vec<DrawnSheetPin>,
    pub fields: Vec<DrawnField>,
    pub uuid: String,
}

/// A group of items, by the items' UUIDs
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DrawnGroup {
    pub name: String,
    pub members: Vec<String>,
    pub uuid: String,
}

/// The title block of a sheet
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TitleBlock {
    pub title: String,
    pub date: String,
    pub rev: String,
    pub company: String,
    /// Comment number and text
    pub comments: Vec<(u32, String)>,
}

/// One sheet file as drawn
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SheetGeometry {
    /// The sheet file, relative to the project directory, as [`crate::Sheet::file`] says it
    pub file: String,
    /// The linked board it is a sheet of, on boards joined as one ([`crate::system::flatten`]); empty on the host's
    /// sheets and on a board by itself
    #[serde(default)]
    pub linked_board: String,
    /// `A4`, `A3`, `User`
    pub paper: String,
    /// Width and height of the sheet in nanometres, as turned
    pub paper_size: (i64, i64),
    pub title_block: TitleBlock,
    pub symbols: Vec<DrawnSymbol>,
    pub wires: Vec<DrawnWire>,
    pub buses: Vec<DrawnWire>,
    /// Wire-to-bus entries, from their position to the far corner of their size
    #[serde(default)]
    pub bus_entries: Vec<DrawnWire>,
    pub junctions: Vec<Pt>,
    pub no_connects: Vec<Pt>,
    pub labels: Vec<DrawnLabel>,
    pub texts: Vec<DrawnText>,
    pub text_boxes: Vec<DrawnTextBox>,
    pub tables: Vec<DrawnTable>,
    pub graphics: Vec<DrawnGraphic>,
    /// The closed outlines of the rule areas
    #[serde(default)]
    pub rule_areas: Vec<DrawnGraphic>,
    pub sheets: Vec<DrawnSheet>,
    pub groups: Vec<DrawnGroup>,
    /// The bus aliases its bus labels may name, sorted by name, with their members
    #[serde(default)]
    pub bus_aliases: Vec<(String, Vec<String>)>,
    /// The drawing sheet it is drawn with, the same for all sheets of a board; `None` where the source has none (a
    /// netlist). It is shared and can hold pictures, so it is not written out with the rest.
    #[serde(skip)]
    pub template: Option<Arc<SheetTemplate>>,
}
