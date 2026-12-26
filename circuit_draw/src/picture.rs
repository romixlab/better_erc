//! A layout as a layer of a display list: the box, each element with a line to every pin that it joins, solid while it
//! conducts, with an open middle while it does not, and dashed where that is not known.

use crate::layout::Layout;
use circuit_model::id::ObjectId;
use paint_list::kurbo::{Line, Point};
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
    pub frame: Color,
    pub conducts: Color,
    /// Of what is open or not known
    pub quiet: Color,
}

const LINE: f64 = 0.254;
/// Dash and gap, in line widths
const DASHES: [f64; 2] = [4.0, 3.0];

/// The picture of a circuit in one state
pub fn picture(
    layout: &Layout,
    state: &dyn Fn(ObjectId) -> ElementState,
    colours: &Colours,
) -> Layer {
    let mut items = vec![Item::stroke(layout.frame, Stroke::new(LINE), colours.frame)];
    for element in &layout.elements {
        let does = state(element.object);
        let (stroke, colour) = match does {
            ElementState::Conducts => (Stroke::new(LINE), colours.conducts),
            ElementState::Open => (Stroke::new(LINE), colours.quiet),
            ElementState::NotKnown => (Stroke::new(LINE).dashed(DASHES), colours.quiet),
        };
        let rect = element.rect;
        let (left, right) = (rect.x0, rect.x1);
        let y = rect.center().y;
        let third = rect.width() / 3.0;
        items.push(Item::stroke(rect, stroke.clone(), colour));
        // The contact: whole, or with its middle third open
        let parts = match does {
            ElementState::Open => vec![(left, left + third), (right - third, right)],
            ElementState::Conducts | ElementState::NotKnown => vec![(left, right)],
        };
        for (from, to) in parts {
            let line = Line::new((from, y), (to, y));
            items.push(Item::stroke(line, stroke.clone(), colour));
        }
        for pin in layout
            .pins
            .iter()
            .filter(|p| element.nodes.contains(&p.node))
        {
            let is_left = pin.at.x < rect.center().x;
            let end = Point::new(if is_left { left } else { right }, y);
            items.push(Item::stroke(
                Line::new(pin.at, end),
                Stroke::new(LINE),
                colours.frame,
            ));
        }
    }
    Layer::new(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{PinPlace, Placed, Side};
    use paint_list::Op;
    use paint_list::kurbo::Rect;

    #[test]
    fn a_state_that_is_not_known_is_dashed_and_an_open_contact_has_a_gap() {
        let layout = Layout {
            frame: Rect::new(0.0, 0.0, 50.0, 20.0),
            pins: vec![PinPlace {
                name: "A".to_owned(),
                side: Side::Left,
                at: Point::new(0.0, 10.0),
                node: ObjectId(1),
            }],
            elements: vec![Placed {
                object: ObjectId(7),
                rect: Rect::new(20.0, 8.0, 30.0, 12.0),
                nodes: vec![ObjectId(1)],
            }],
        };
        let colours = Colours {
            frame: Color::BLACK,
            conducts: Color::BLACK,
            quiet: Color::WHITE,
        };
        let drawn = |state| {
            let layer = picture(&layout, &|_| state, &colours);
            let is_dashed = |item: &&Item| matches!(item.op(), Op::Stroke { stroke, .. } if !stroke.dashes.is_empty());
            (
                layer.items().len(),
                layer.items().iter().filter(is_dashed).count(),
            )
        };
        assert_eq!(drawn(ElementState::Conducts), (4, 0));
        assert_eq!(drawn(ElementState::Open), (5, 0));
        assert_eq!(drawn(ElementState::NotKnown), (4, 2));
    }
}
