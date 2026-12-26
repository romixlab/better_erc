//! Where each pin and element stands. A row for each element, from the top in the order of the circuit; a pin is at its
//! side of the box, and at the height of the first element it joins.

use circuit_model::circuit::Object;
use circuit_model::id::{ObjectId, Ref};
use circuit_model::kinds::{Body, Target};
use erc_model::part_circuit::PartCircuit;
use paint_list::kurbo::{Point, Rect, Size};
use std::collections::BTreeMap;

/// The height of a row, in the units of a sheet: millimetres
const ROW: f64 = 5.08;
/// The width of the box
const WIDTH: f64 = 50.8;
/// The size of an element
const ELEMENT: Size = Size::new(7.62, 2.54);

/// A side of the box
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// The side of each pin by name, as the sheet's symbol has it. One without a side goes left.
pub type Sides = BTreeMap<String, Side>;

/// The places of a circuit's pins and elements
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub frame: Rect,
    pub pins: Vec<PinPlace>,
    pub elements: Vec<Placed>,
}

/// A pin at the edge of the box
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
    /// Its id in [`PartCircuit::flat`]
    pub object: ObjectId,
    pub rect: Rect,
    /// The nodes that its terminals join
    pub nodes: Vec<ObjectId>,
}

/// The nodes of an element; none for what is no element
fn nodes(object: &Object) -> Vec<ObjectId> {
    let is_element = !object.body.is_drawing()
        && !matches!(
            object.body,
            Body::Pin(_) | Body::Node(_) | Body::Parameter(_)
        );
    let mut out = Vec::new();
    if is_element {
        object.body.clone().refs(&mut |target, r| {
            if matches!(target, Target::Terminal(_)) {
                out.extend(Ref::id(r));
            }
        });
    }
    out
}

/// Places a circuit. The same circuit and sides always give the same places.
pub fn layout(circuit: &PartCircuit, sides: &Sides) -> Layout {
    let objects = circuit.flat().objects.iter();
    let rows = objects
        .map(|o| (o.id, nodes(o)))
        .filter(|(_, n)| !n.is_empty());
    let elements: Vec<Placed> = rows
        .enumerate()
        .map(|(row, (object, nodes))| Placed {
            object,
            rect: Rect::from_center_size((WIDTH / 2.0, ROW * (row as f64 + 1.0)), ELEMENT),
            nodes,
        })
        .collect();
    let mut taken: BTreeMap<Side, usize> = BTreeMap::new();
    let mut pins = Vec::new();
    for (object, pin) in circuit.flat().pins() {
        let Some(node) = pin.node.id() else { continue };
        let side = sides.get(&object.name).copied().unwrap_or(Side::Left);
        let nth = taken.entry(side).or_default();
        *nth += 1;
        pins.push((object.name.clone(), side, *nth as f64 * ROW, node));
    }
    let upright = |side: &Side| matches!(side, Side::Left | Side::Right);
    let most = |test: &dyn Fn(&Side) -> bool| {
        let counts = taken.iter().filter(|(side, _)| test(side));
        counts.map(|(_, n)| *n).max().unwrap_or_default()
    };
    let height = (elements.len().max(most(&upright)) as f64 + 1.0) * ROW;
    let width = WIDTH.max((most(&|s| !upright(s)) as f64 + 1.0) * ROW);
    let at = |side, along| match side {
        Side::Left => Point::new(0.0, along),
        Side::Right => Point::new(width, along),
        Side::Top => Point::new(along, 0.0),
        Side::Bottom => Point::new(along, height),
    };
    Layout {
        frame: Rect::new(0.0, 0.0, width, height),
        pins: pins
            .into_iter()
            .map(|(name, side, along, node)| PinPlace {
                name,
                side,
                at: at(side, along),
                node,
            })
            .collect(),
        elements,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use circuit_model::text;

    fn load_switch() -> PartCircuit {
        let text = "[[part]]\nname = \"X\"\n[[part.circuit.switch]]\nbetween = [\"IN\", \"OUT\"]\non = { high = [\"EN\"] }\n\
                    off = \"blocks\"\ndoc = \"D p. 1\"\n[[part.circuit.resistor]]\nbetween = [\"OUT\", \"GND\"]\n\
                    ohms = { typ = 100.0 }\ndoc = \"D p. 1\"\n";
        let library = text::read(text).unwrap().library;
        let circuit = library.circuits.into_iter().next().unwrap();
        PartCircuit::new(circuit, BTreeMap::new()).unwrap()
    }

    #[test]
    fn every_pin_and_element_has_a_place_of_its_own() {
        let sides = Sides::from([
            ("OUT".to_owned(), Side::Right),
            ("GND".to_owned(), Side::Bottom),
        ]);
        let found = layout(&load_switch(), &sides);
        assert_eq!(found, layout(&load_switch(), &sides));
        assert_eq!(found.elements.len(), 2);
        assert!(
            found
                .elements
                .iter()
                .all(|e| found.frame.contains_rect(e.rect))
        );
        assert_eq!(
            found.elements[0]
                .rect
                .intersect(found.elements[1].rect)
                .area(),
            0.0
        );
        let mut places: Vec<(String, Side)> = found
            .pins
            .iter()
            .map(|p| (p.name.clone(), p.side))
            .collect();
        places.sort();
        let expected = [
            ("EN", Side::Left),
            ("GND", Side::Bottom),
            ("IN", Side::Left),
            ("OUT", Side::Right),
        ];
        assert_eq!(places, expected.map(|(name, side)| (name.to_owned(), side)));
        let mut at: Vec<_> = found
            .pins
            .iter()
            .map(|p| (p.at.x.to_bits(), p.at.y.to_bits()))
            .collect();
        at.sort_unstable();
        at.dedup();
        assert_eq!(at.len(), 4);
    }
}
