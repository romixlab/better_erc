//! Where everything of a circuit stands.
//!
//! A row for each way between two pins, in the order of the circuit; a pull or a clamp hangs on its row, up to the sign of
//! its supply or down to that of its ground. Between two columns of elements is a channel for the lines that join rows,
//! so no line runs through an element. The channels of a repeat are drawn once, under a header that names them all, or
//! once for each state that they are in.
//!
//! For a narrow place, `ladder` puts every element in a row of its own, also a pull or a clamp, and breaks the texts into
//! lines.

mod block;
mod gather;
mod ladder;
mod order;
mod pen;
mod place;
mod values;

use crate::picture::ElementState;
use circuit_model::id::ObjectId;
use erc_model::part_circuit::PartCircuit;
use paint_list::Align;
use paint_list::kurbo::{Line, Point, Rect};
use std::collections::{BTreeMap, BTreeSet};

/// The font size of the texts, millimetres
pub const FONT: f64 = 1.8;
/// From one line of text to the next
const LINE: f64 = 2.2;

/// A side of the box
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// The side of each pin by name, as the sheet's symbol has it. A pin without one goes where its circuit reads best:
/// across from the pin it is joined with.
pub type Sides = BTreeMap<String, Side>;

/// The places of a circuit's pins and elements, in millimetres with y down. The frame starts at the origin; the names
/// of the pins stand outside of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub frame: Rect,
    pub pins: Vec<PinPlace>,
    pub elements: Vec<Placed>,
    pub wires: Vec<Wire>,
    /// Where lines of one node meet
    pub dots: Vec<Point>,
    /// The signs of supplies and grounds
    pub rails: Vec<Rail>,
    /// The headers of the repeats
    pub folds: Vec<Fold>,
    pub texts: Vec<Text>,
    /// Elements that join no node, so that they have no place
    pub left_out: Vec<ObjectId>,
}

/// A pin at the edge of the box. Pins of one node, and those that a folded repeat draws once, share a place.
#[derive(Clone, Debug, PartialEq)]
pub struct PinPlace {
    pub name: String,
    pub side: Side,
    pub at: Point,
    pub node: ObjectId,
}

/// An element in the box
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Its id in [`PartCircuit::flat`]; that of the first channel where a folded repeat draws several
    pub object: ObjectId,
    /// The ids in every channel that it stands for, itself first
    pub objects: Vec<ObjectId>,
    pub rect: Rect,
    /// The nodes that its terminals join, in every channel that it stands for
    pub nodes: Vec<ObjectId>,
    pub symbol: Symbol,
    /// The first and the last point of a symbol with two terminals: a switch from `a` to `b`, a diode from its anode to
    /// its cathode
    pub ends: (Point, Point),
}

/// How an element is drawn
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Contact(Remains),
    Resistor,
    Capacitor,
    Inductor,
    Diode,
    /// Conducts against its arrow above its voltage
    Clamp,
    /// A box with its terminals by name
    Block,
}

/// What is left of a switch while it is off
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remains {
    /// Nothing passes: two opposed diodes
    Blocks,
    /// A diode from the first end to the second
    DiodeFromFirst,
    DiodeFromSecond,
    /// The datasheet does not say
    NotStated,
}

/// A straight line of a node
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wire {
    pub node: ObjectId,
    pub line: Line,
}

/// The sign of a supply or a ground at the end of a line
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rail {
    pub node: ObjectId,
    pub at: Point,
    /// Whether it is a ground; a negative supply is below as well, but has the bar of a supply
    pub is_ground: bool,
    /// Whether it stands above the line's end, as a supply above ground does
    pub is_up: bool,
}

/// The header of a repeat
#[derive(Clone, Debug, PartialEq)]
pub struct Fold {
    /// The repeat's id in [`PartCircuit::drawn`]
    pub repeat: ObjectId,
    /// Those that the part has
    pub channels: usize,
    /// How often it is drawn: once, once for each state that its channels are in, or once for each channel
    pub times: usize,
    pub rect: Rect,
    pub is_open: bool,
    /// False where something outside of the repeat joins only one of its channels, so that all of them are drawn
    pub can_fold: bool,
}

/// What a text is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    /// The name of a pin, a node or an element, or its value
    Name,
    /// A condition or a limit
    Note,
}

/// One line of text
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub text: String,
    /// On its baseline, at the end that `align` names
    pub at: Point,
    pub align: Align,
    pub role: TextRole,
    /// The room it has
    pub width: f64,
}

impl Text {
    /// The box that it stays in
    pub fn rect(&self) -> Rect {
        let left = match self.align {
            Align::Start => 0.0,
            Align::Middle => self.width / 2.0,
            Align::End => self.width,
        };
        let x = self.at.x - left;
        Rect::new(
            x,
            self.at.y - 0.8 * FONT,
            x + self.width,
            self.at.y + 0.25 * FONT,
        )
    }
}

impl Layout {
    /// The box around everything, the names outside of the frame too
    pub fn bounds(&self) -> Rect {
        let texts = self.texts.iter().map(Text::rect);
        texts.fold(self.frame, |all, r| all.union(r))
    }
}

/// About how wide a text is: a little more than most fonts need
fn width_of(text: &str) -> f64 {
    text.chars().count() as f64 * FONT * 0.62
}

fn widest(texts: &[String]) -> f64 {
    texts.iter().map(|t| width_of(t)).fold(0.0, f64::max)
}

/// Breaks a text between its words into lines of at most `width`. A single word that is wider stays whole.
fn lines_of(text: &str, width: f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if width_of(line) + width_of(" ") + width_of(word) <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// How wide the widest word of a text is
fn widest_word(text: &str) -> f64 {
    text.split_whitespace().map(width_of).fold(0.0, f64::max)
}

/// How a circuit is to be placed. The default draws all of it, as wide as it needs.
#[derive(Clone, Default)]
pub struct Look<'a> {
    pub sides: Sides,
    /// The names of the circuit's pins that the part has; `None` draws all. An entry for several packages lists the
    /// pins of each, so other pins are not drawn, and neither is a channel of a repeat whose own pins are all others.
    pub pins: Option<BTreeSet<String>>,
    /// The repeats that have every channel drawn, by their ids in [`PartCircuit::drawn`]
    pub open: BTreeSet<ObjectId>,
    /// What each element does, by its id in [`PartCircuit::flat`]: only channels that do the same are drawn as one.
    /// Without it all channels of a repeat are.
    pub state: Option<&'a dyn Fn(ObjectId) -> ElementState>,
    /// The width of the frame, for a narrow place: every element has a row of its own. The frame gets wider only where
    /// the elements between two pins have no room in it. `None` for the layout without a limit.
    pub width: Option<f64>,
}

/// Places a circuit, each repeat drawn once where that is possible. The same circuit and look always give the same
/// places.
pub fn layout(circuit: &PartCircuit, look: &Look<'_>) -> Layout {
    let gathered = gather::gather(circuit, look);
    let arranged = order::arrange(&gathered);
    match look.width {
        Some(width) => ladder::place(&gathered, arranged, width),
        None => place::place(&gathered, &order::order(&gathered, arranged)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_breaks_between_words_and_a_long_word_stays() {
        let text = "while EN is high";
        assert_eq!(lines_of(text, width_of(text)), [text]);
        assert_eq!(
            lines_of(text, width_of("while EN")),
            ["while EN", "is high"]
        );
        assert_eq!(lines_of("VCC_CORE_1V8 is", 2.0), ["VCC_CORE_1V8", "is"]);
        assert_eq!(widest_word(text), width_of("while"));
    }
}
