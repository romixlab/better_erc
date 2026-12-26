//! A layout as a layer of a display list: lines, signs and the symbol of each element, solid while it conducts, with a
//! gap while it does not, and dashed with a question mark where that is not known.

mod symbols;

use crate::layout::{Fold, Layout, Placed, Rail};
use circuit_model::id::ObjectId;
use paint_list::kurbo::{Affine, BezPath, Circle};
use paint_list::{Color, Item, Layer, Stroke};

/// What an element does in the state shown
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementState {
    Conducts,
    Open,
    NotKnown,
}

/// The colours of the picture
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    /// Of the frame, the lines and the names
    pub frame: Color,
    pub conducts: Color,
    /// Of what is open or not known, and of notes
    pub quiet: Color,
}

const LINE: f64 = 0.254;
/// Dash and gap, in line widths
const DASHES: [f64; 2] = [4.0, 3.0];
/// The radius of a dot where lines meet
const DOT: f64 = 0.45;

/// What an element shows: the state of all channels it stands for, or that some conduct and others are open
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    All(ElementState),
    Differs,
}

fn shown(element: &Placed, state: &dyn Fn(ObjectId) -> ElementState) -> Shown {
    let first = state(element.object);
    let mut states = element.objects.iter().map(|o| state(*o));
    // One that is not known may be the same as the others
    if states.clone().any(|s| s == ElementState::NotKnown) {
        Shown::All(ElementState::NotKnown)
    } else if states.all(|s| s == first) {
        Shown::All(first)
    } else {
        Shown::Differs
    }
}

/// The picture of a circuit in one state, without its texts: [`crate::words`] has those. `state` is asked for every
/// channel that a folded element stands for. Where one is not known, the element is not known; where some conduct and
/// others are open, it is dashed with an unequal sign.
pub fn picture(
    layout: &Layout,
    state: &dyn Fn(ObjectId) -> ElementState,
    colours: &Colours,
) -> Layer {
    let solid = |path: BezPath, colour| Item::stroke(path, Stroke::new(LINE), colour);
    let mut items = vec![Item::stroke(layout.frame, Stroke::new(LINE), colours.frame)];
    for wire in &layout.wires {
        items.push(Item::stroke(wire.line, Stroke::new(LINE), colours.frame));
    }
    for dot in &layout.dots {
        items.push(Item::fill(Circle::new(*dot, DOT), colours.frame));
    }
    for rail in &layout.rails {
        items.push(solid(sign(rail), colours.frame));
    }
    for fold in layout.folds.iter().filter(|f| f.can_fold) {
        items.push(Item::fill(arrow(fold), colours.frame));
    }
    for element in &layout.elements {
        let shown = shown(element, state);
        let (stroke, colour) = match shown {
            Shown::All(ElementState::Conducts) => (Stroke::new(LINE), colours.conducts),
            Shown::All(ElementState::Open) => (Stroke::new(LINE), colours.quiet),
            Shown::All(ElementState::NotKnown) | Shown::Differs => {
                (Stroke::new(LINE).dashed(DASHES), colours.quiet)
            }
        };
        let is_open = shown == Shown::All(ElementState::Open);
        let drawn = symbols::symbol(element, is_open);
        items.push(Item::stroke(drawn.own, stroke, colour));
        // The diode beside a contact is there in every state
        if !drawn.beside.elements().is_empty() {
            items.push(solid(drawn.beside, colours.frame));
        }
        let mark = match shown {
            Shown::All(ElementState::NotKnown) => symbols::question(),
            Shown::Differs => symbols::unequal(),
            Shown::All(ElementState::Conducts | ElementState::Open) => continue,
        };
        items.push(solid(Affine::translate(drawn.mark) * mark, colours.quiet));
    }
    Layer::new(items)
}

/// The bar of a supply or the three lines of a ground
fn sign(rail: &Rail) -> BezPath {
    let bars: &[(f64, f64)] = match rail.is_ground {
        true => &[(0.0, 1.2), (0.5, 0.75), (1.0, 0.3)],
        false => &[(0.0, 1.2)],
    };
    let away = if rail.is_up { -1.0 } else { 1.0 };
    let mut out = BezPath::new();
    for (far, half) in bars {
        let y = rail.at.y + away * far;
        out.move_to((rail.at.x - half, y));
        out.line_to((rail.at.x + half, y));
    }
    out
}

/// The arrow of a header: down while the repeat is open, else to the right
fn arrow(fold: &Fold) -> BezPath {
    let corners = match fold.is_open {
        true => [(0.0, 0.2), (1.4, 0.2), (0.7, 1.3)],
        false => [(0.2, 0.0), (1.3, 0.7), (0.2, 1.4)],
    };
    let mut out = BezPath::new();
    for (i, corner) in corners.into_iter().enumerate() {
        match i {
            0 => out.move_to(corner),
            _ => out.line_to(corner),
        }
    }
    out.close_path();
    Affine::translate(fold.rect.origin().to_vec2()) * out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Remains, Symbol};
    use paint_list::Op;
    use paint_list::kurbo::{Point, Rect};

    const COLOURS: Colours = Colours {
        frame: Color::BLACK,
        conducts: Color::from_rgb8(0, 120, 0),
        quiet: Color::from_rgb8(128, 128, 128),
    };

    fn one(symbol: Symbol, objects: &[u64]) -> Layout {
        Layout {
            frame: Rect::new(0.0, 0.0, 50.0, 20.0),
            elements: vec![Placed {
                object: ObjectId(objects[0]),
                objects: objects.iter().map(|o| ObjectId(*o)).collect(),
                rect: Rect::new(20.0, 6.0, 27.62, 13.0),
                nodes: Vec::new(),
                symbol,
                ends: (Point::new(20.0, 9.5), Point::new(27.62, 9.5)),
            }],
            ..Layout::default()
        }
    }

    /// The items after the frame: whether each is dashed, and its colour
    fn drawn(layout: &Layout, state: &dyn Fn(ObjectId) -> ElementState) -> Vec<(bool, Color)> {
        let layer = picture(layout, state, &COLOURS);
        let strokes = layer.items().iter().skip(1).filter_map(|i| match i.op() {
            Op::Stroke { stroke, colour, .. } => Some((!stroke.dashes.is_empty(), *colour)),
            _ => None,
        });
        strokes.collect()
    }

    #[test]
    fn each_state_has_its_line_and_what_is_not_known_a_mark() {
        let layout = one(Symbol::Resistor, &[7]);
        let of = |state| drawn(&layout, &|_| state);
        assert_eq!(of(ElementState::Conducts), [(false, COLOURS.conducts)]);
        assert_eq!(of(ElementState::Open), [(false, COLOURS.quiet)]);
        let marked = [(true, COLOURS.quiet), (false, COLOURS.quiet)];
        assert_eq!(of(ElementState::NotKnown), marked);
    }

    #[test]
    fn the_diode_of_a_switch_stays_while_it_is_open() {
        let of = |remains| {
            let layout = one(Symbol::Contact(remains), &[7]);
            drawn(&layout, &|_| ElementState::Open)
        };
        let with_diode = [(false, COLOURS.quiet), (false, COLOURS.frame)];
        assert_eq!(of(Remains::DiodeFromFirst), with_diode);
        assert_eq!(of(Remains::Blocks), with_diode);
        assert_eq!(of(Remains::NotStated), [(false, COLOURS.quiet)]);
    }

    #[test]
    fn channels_that_differ_are_no_common_state() {
        let layout = one(Symbol::Resistor, &[7, 8]);
        let first_only = |o| match o {
            ObjectId(7) => ElementState::Conducts,
            _ => ElementState::Open,
        };
        let marked = [(true, COLOURS.quiet), (false, COLOURS.quiet)];
        assert_eq!(drawn(&layout, &first_only), marked);
        let mark = |state: &dyn Fn(ObjectId) -> ElementState| {
            let layer = picture(&layout, state, &COLOURS);
            layer.items().last().map(|i| format!("{:?}", i.op()))
        };
        let not_known = mark(&|_| ElementState::NotKnown);
        assert_ne!(mark(&first_only), not_known);
        // Nobody knows whether these differ
        for other in [ElementState::Conducts, ElementState::Open] {
            let one_known = |o| match o {
                ObjectId(7) => other,
                _ => ElementState::NotKnown,
            };
            assert_eq!(mark(&one_known), not_known);
        }
        let both = drawn(&layout, &|_| ElementState::Conducts);
        assert_eq!(both, [(false, COLOURS.conducts)]);
    }
}
