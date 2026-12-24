//! Which pins of a relay are its coils: by the part data, else by how the symbol draws them, else by the pins' names

use crate::Ctx;
use erc_model::geometry::{DrawnSymbol, Rect, Shape};
use erc_model::layout::Pt;
use erc_model::{PartId, PinId};
use std::collections::BTreeSet;

/// The coil terminals of IEC 60947: `A1` and `A2`, `A3` of a coil with two windings on one common pin
const TERMINALS: &[&str] = &["A1", "A2", "A3"];

/// The coil pins of a relay, `None` when neither the part data nor its symbol nor its pins' names tell them from the
/// contacts
pub(super) fn coil_pins(cx: &Ctx, relay: PartId) -> Option<BTreeSet<PinId>> {
    let b = cx.board();
    let pins_where = |wanted: &dyn Fn(PinId) -> bool| -> BTreeSet<PinId> {
        let pins = b.part(relay).pins.iter().copied();
        pins.filter(|p| wanted(*p)).collect()
    };
    let entry = cx.part_data().get(relay);
    let coils = entry.map_or(&[][..], |entry| &entry.data.coils);
    let by_data = pins_where(&|p| coils.iter().any(|c| c.pads.contains(&b.pin(p).number)));
    if by_data.len() >= 2 {
        return Some(by_data);
    }
    let drawn = drawn_coil_numbers(cx, relay);
    let by_drawing = pins_where(&|p| drawn.contains(&b.pin(p).number));
    if by_drawing.len() >= 2 {
        return Some(by_drawing);
    }
    let by_name = pins_where(&|p| {
        let pin = b.pin(p);
        let name = pin.name.to_uppercase();
        name.contains("COIL")
            || TERMINALS.contains(&name.as_str())
            || TERMINALS.contains(&pin.number.to_uppercase().as_str())
    });
    (by_name.len() >= 2).then_some(by_name)
}

/// The numbers of the pins drawn to a coil on any unit of the relay's symbol. A sheet used twice is drawn once, with
/// one part's references, so the symbol is found by its library name.
fn drawn_coil_numbers(cx: &Ctx, relay: PartId) -> BTreeSet<String> {
    let b = cx.board();
    let Some(geometry) = &b.geometry else {
        return BTreeSet::new();
    };
    let part = b.part(relay);
    geometry
        .sheets_with(part)
        .flat_map(|s| &s.symbols)
        .filter(|s| s.lib_id == part.lib_id)
        .flat_map(coil_numbers)
        .collect()
}

/// The numbers of a drawn symbol's pins that lead to a coil: a rectangle with a slanted line from one side to the
/// opposite one (IEC 60617 S00305)
fn coil_numbers(symbol: &DrawnSymbol) -> Vec<String> {
    let lines: Vec<(Pt, Pt)> = symbol
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Line { a, b } => Some((*a, *b)),
            _ => None,
        })
        .collect();
    let coils: Vec<Rect> = symbol
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Box(r) if lines.iter().any(|l| crosses_over(*r, *l)) => Some(*r),
            _ => None,
        })
        .collect();
    if coils.is_empty() {
        return Vec::new();
    }
    // The slanted lines are part of the coils, never a way from a pin
    let ways: Vec<(Pt, Pt)> = lines
        .into_iter()
        .filter(|l| !coils.iter().any(|c| crosses_over(*c, *l)))
        .collect();
    symbol
        .pins
        .iter()
        .filter(|p| leads_to(&coils, &ways, p.root()))
        .flat_map(|p| p.numbers())
        .collect()
}

/// Whether a line runs aslant from one side of the box to the opposite one
fn crosses_over(r: Rect, (a, b): (Pt, Pt)) -> bool {
    let slanted = a.x != b.x && a.y != b.y;
    let across = (a.x.min(b.x), a.x.max(b.x)) == (r.min.x, r.max.x);
    let down = (a.y.min(b.y), a.y.max(b.y)) == (r.min.y, r.max.y);
    slanted && (across || down) && r.contains(a) && r.contains(b)
}

/// Whether `from`, or a point joined to it by lines end to end, lies on the outline of one of the boxes
fn leads_to(boxes: &[Rect], lines: &[(Pt, Pt)], from: Pt) -> bool {
    let mut seen = BTreeSet::from([from]);
    let mut open = vec![from];
    while let Some(p) = open.pop() {
        if boxes.iter().any(|r| on_outline(*r, p)) {
            return true;
        }
        for (a, b) in lines {
            let next = match (*a == p, *b == p) {
                (true, _) => *b,
                (_, true) => *a,
                _ => continue,
            };
            if seen.insert(next) {
                open.push(next);
            }
        }
    }
    false
}

fn on_outline(r: Rect, p: Pt) -> bool {
    r.contains(p) && (p.x == r.min.x || p.x == r.max.x || p.y == r.min.y || p.y == r.max.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i64, y: i64) -> Pt {
        Pt::new(x, y)
    }

    #[test]
    fn a_coil_has_a_slanted_line_side_to_side() {
        let r = Rect::of(at(0, 0), at(60, 40));
        // Corner to corner, and from the top edge to the bottom edge
        assert!(crosses_over(r, (at(0, 40), at(60, 0))));
        assert!(crosses_over(r, (at(10, 40), at(50, 0))));
        // Straight, short of the other side, and past the box
        assert!(!crosses_over(r, (at(30, 0), at(30, 40))));
        assert!(!crosses_over(r, (at(10, 30), at(50, 0))));
        assert!(!crosses_over(r, (at(0, 40), at(80, 0))));
    }

    #[test]
    fn a_pin_leads_to_the_coil_over_joined_lines() {
        let coil = [Rect::of(at(0, 0), at(60, 40))];
        let lines = [
            (at(30, 80), at(30, 60)),
            (at(30, 40), at(30, 60)),
            (at(100, 80), at(100, 50)),
        ];
        assert!(leads_to(&coil, &lines, at(30, 80)));
        assert!(leads_to(&coil, &lines, at(30, 0)), "a pin straight on it");
        assert!(!leads_to(&coil, &lines, at(100, 80)), "a contact");
    }
}
