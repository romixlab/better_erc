//! The places of a sheet a tool can snap to.

use super::scene::SheetScene;
use better_erc::edit::{Grid, SnapKind, SnapPoint, SnapSource};
use better_erc::model::geometry::Segment;
use better_erc::model::layout::Pt;

/// The pins, labels and wires of a sheet, as its file has them
#[derive(Clone, Copy, Debug)]
pub(super) struct SheetSnaps<'a> {
    pub(super) scene: &'a SheetScene,
}

impl SnapSource for SheetSnaps<'_> {
    /// A wire within reach gives the point of the grid on it that is nearest to `at`, also when that point is farther
    /// away than `reach`: beside the grid, what is drawn there would not line up with the rest.
    fn near(&self, at: Pt, reach: i64) -> Vec<SnapPoint> {
        // Not from the scene's index: it has the boxes of the texts, and a label's connection point can lie beside its
        let sheet = self.scene.drawing.geometry();
        let is_near = |p: &Pt| Segment::new(*p, *p).distance_to(at) <= reach as f64;
        let of_kind = |kind| move |at| SnapPoint { at, kind };

        let symbols = sheet.symbols.iter();
        // The pin of a power symbol is hidden and is its connection all the same
        let pins = symbols.flat_map(|s| s.pins.iter().filter(|p| s.power || !p.hidden));
        let pins = pins.map(|p| p.at).filter(is_near);
        let sheet_pins = sheet.sheets.iter().flat_map(|s| &s.pins);
        let sheet_pins = sheet_pins.map(|p| p.at).filter(is_near);
        let labels = sheet.labels.iter().map(|l| l.at).filter(is_near);
        let ends = sheet.wires.iter().flat_map(|w| [w.a, w.b]).filter(is_near);
        let wires = sheet.wires.iter().map(|w| w.segment());
        let wires = wires.filter(|w| w.distance_to(at) <= reach as f64);
        let on_wires = wires.filter_map(|w| on_grid(w, at, Grid::default()));

        let mut found: Vec<SnapPoint> = pins.map(of_kind(SnapKind::Pin)).collect();
        found.extend(sheet_pins.map(of_kind(SnapKind::SheetPin)));
        found.extend(labels.map(of_kind(SnapKind::Label)));
        found.extend(ends.map(of_kind(SnapKind::WireEnd)));
        found.extend(on_wires.map(of_kind(SnapKind::Wire)));
        found
    }
}

/// The point of the grid on a wire that is nearest to `at`. A level or upright wire beside the grid gives the point
/// where it crosses a line of the grid, and one between two lines its nearer end. A slanted wire that does not go from
/// one point of the grid to another gives `None`: a rounded place is not on it, and nothing would connect there.
fn on_grid(wire: Segment, at: Pt, grid: Grid) -> Option<Pt> {
    let (a, b) = (wire.a, wire.b);
    let (ends, nearest) = (wire.bbox(), grid.nearest(at));
    if a.y == b.y {
        return Some(Pt::new(nearest.x.clamp(ends.min.x, ends.max.x), a.y));
    }
    if a.x == b.x {
        return Some(Pt::new(a.x, nearest.y.clamp(ends.min.y, ends.max.y)));
    }
    if grid.nearest(a) != a || grid.nearest(b) != b {
        return None;
    }
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    // The wire meets the grid at this many equal steps from one end to the other
    let steps = common_divisor(dx.abs(), dy.abs()) / grid.0.max(1);
    let along = (at.x - a.x) as f64 * dx as f64 + (at.y - a.y) as f64 * dy as f64;
    let part = along / ((dx as f64).powi(2) + (dy as f64).powi(2));
    let step = (part.clamp(0.0, 1.0) * steps as f64).round() as i64;
    Some(Pt::new(a.x + dx / steps * step, a.y + dy / steps * step))
}

/// The greatest common divisor of two lengths above 0
fn common_divisor(a: i64, b: i64) -> i64 {
    match b {
        0 => a,
        _ => common_divisor(b, a % b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{PARTS, REPEATED, scene};
    use better_erc::edit::snap;

    /// Micrometres
    fn um(x: i64, y: i64) -> Pt {
        Pt::new(x * 1000, y * 1000)
    }

    fn found(kind: SnapKind, at: Pt) -> SnapPoint {
        SnapPoint { at, kind }
    }

    #[test]
    fn near_the_end_of_a_pin_is_the_pin() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let on = SheetSnaps { scene: &scene };
        let symbols = scene.drawing.geometry().symbols.iter();
        let pins = symbols.flat_map(|s| s.pins.iter().filter(|p| s.power || !p.hidden));
        let pins: Vec<Pt> = pins.map(|p| p.at).collect();
        assert!(!pins.is_empty());
        for pin in pins {
            let beside = Pt::new(pin.x + 300_000, pin.y - 200_000);
            let snapped = snap(beside, 500_000, &on, Grid::default());
            assert_eq!(snapped, found(SnapKind::Pin, pin));
        }
    }

    #[test]
    fn near_a_pin_of_a_sheet_symbol_is_that_pin() {
        let root = "draw-57_repeated_circuit";
        let scene = scene(REPEATED, root, egui::Theme::Dark);
        let on = SheetSnaps { scene: &scene };
        let mut pins = scene.drawing.geometry().sheets.iter().flat_map(|s| &s.pins);
        let pin = pins.next().expect("a sheet symbol with a pin").at;
        let places = on.near(Pt::new(pin.x + 100_000, pin.y), 200_000);
        assert!(
            places.contains(&found(SnapKind::SheetPin, pin)),
            "{places:?}"
        );
    }

    #[test]
    fn a_wire_gives_its_nearest_point_of_the_grid() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let on = SheetSnaps { scene: &scene };
        // The wire of SCL1_3V3 runs level from x 60.96 to 107.95 mm
        let beside = um(93_010, 66_240);
        let wire = found(SnapKind::Wire, um(92_710, 66_040));
        assert_eq!(on.near(beside, 500_000), [wire]);
        // From near, where the next point of the grid is out of reach
        assert_eq!(on.near(um(93_010, 66_041), 10_000), [wire]);
    }

    #[test]
    fn a_label_and_a_wires_end_win_over_the_wire() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let on = SheetSnaps { scene: &scene };
        let at = |place| snap(place, 500_000, &on, Grid::default());
        let label = found(SnapKind::Label, um(80_010, 66_040));
        assert_eq!(at(um(80_310, 66_140)), label);
        let corner = found(SnapKind::WireEnd, um(107_950, 66_040));
        assert_eq!(at(um(107_750, 66_140)), corner);
    }

    #[test]
    fn empty_room_gives_nothing_and_the_grid_is_used() {
        let scene = scene(PARTS, PARTS, egui::Theme::Dark);
        let on = SheetSnaps { scene: &scene };
        let at = um(1_000, 1_000);
        assert_eq!(on.near(at, 500_000), []);
        let grid = found(SnapKind::Grid, um(1_270, 1_270));
        assert_eq!(snap(at, 500_000, &on, Grid::default()), grid);
    }

    #[test]
    fn a_place_on_a_wire_is_on_the_grid_and_on_the_wire() {
        let on = |a: (i64, i64), b: (i64, i64), at: (i64, i64)| {
            let [a, b, at] = [a, b, at].map(|(x, y)| Pt::new(x, y));
            on_grid(Segment::new(a, b), at, Grid(100)).map(|p| (p.x, p.y))
        };
        assert_eq!(on((0, 30), (900, 30), (260, 40)), Some((300, 30)));
        assert_eq!(on((30, 0), (30, 900), (40, 960)), Some((30, 900)));
        assert_eq!(on((910, 0), (940, 0), (920, 5)), Some((910, 0)));
        // Slanted: 2 steps of 200 by 100
        assert_eq!(on((0, 0), (400, 200), (190, 120)), Some((200, 100)));
        assert_eq!(on((400, 200), (0, 0), (900, 900)), Some((400, 200)));
        assert_eq!(on((0, 0), (410, 200), (190, 120)), None);
    }
}
