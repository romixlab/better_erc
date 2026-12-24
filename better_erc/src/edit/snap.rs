//! Snapping: the place a tool uses for a place the pointer is at.

use erc_model::Pt;

/// What a place was snapped to, the strongest first
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SnapKind {
    /// The connection point of a symbol's pin
    Pin,
    /// A pin of a sheet symbol
    SheetPin,
    /// The connection point of a label
    Label,
    /// An end of a wire
    WireEnd,
    /// A place on a wire
    Wire,
    /// A point of the grid
    Grid,
}

/// A place something can be connected to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapPoint {
    pub at: Pt,
    pub kind: SnapKind,
}

/// The grid of a sheet: the distance between its points, nanometres
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid(pub i64);

impl Default for Grid {
    /// 50 mil, the grid the pins of KiCad's symbols are on
    fn default() -> Grid {
        Grid(1_270_000)
    }
}

impl Grid {
    /// The nearest point of the grid
    pub fn nearest(self, at: Pt) -> Pt {
        let pitch = self.0.max(1);
        let round = |v: i64| (v + pitch / 2).div_euclid(pitch) * pitch;
        Pt::new(round(at.x), round(at.y))
    }
}

/// Knows the places of a sheet that things can be connected to
pub trait SnapSource {
    /// The places no farther than `reach` nanometres from a point, in any order. A wire within reach gives the point
    /// of the grid on it that is nearest to `at`, which may be farther away.
    fn near(&self, at: Pt, reach: i64) -> Vec<SnapPoint>;
}

/// A sheet with nothing to snap to but the grid
#[derive(Clone, Copy, Debug, Default)]
pub struct NoSnaps;

impl SnapSource for NoSnaps {
    fn near(&self, _at: Pt, _reach: i64) -> Vec<SnapPoint> {
        Vec::new()
    }
}

/// The place to use for `at`: the strongest kind of place within reach, the nearest of that kind, else the grid's
pub fn snap(at: Pt, reach: i64, to: &dyn SnapSource, grid: Grid) -> SnapPoint {
    let found = to.near(at, reach).into_iter();
    let found = found.min_by_key(|p| (p.kind, square(p.at, at), p.at));
    found.unwrap_or(SnapPoint {
        at: grid.nearest(at),
        kind: SnapKind::Grid,
    })
}

fn square(a: Pt, b: Pt) -> i128 {
    let (x, y) = (i128::from(a.x - b.x), i128::from(a.y - b.y));
    x * x + y * y
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Points(Vec<SnapPoint>);

    impl SnapSource for Points {
        fn near(&self, at: Pt, reach: i64) -> Vec<SnapPoint> {
            let near = |p: &&SnapPoint| square(p.at, at) <= i128::from(reach).pow(2);
            self.0.iter().filter(near).copied().collect()
        }
    }

    fn point(kind: SnapKind, x: i64) -> SnapPoint {
        SnapPoint {
            at: Pt::new(x, 0),
            kind,
        }
    }

    #[test]
    fn a_pin_wins_over_a_nearer_wire() {
        let points = [
            point(SnapKind::Wire, 10),
            point(SnapKind::Pin, 60),
            point(SnapKind::Pin, 40),
        ];
        let on = Points(points.to_vec());
        let found = |reach| snap(Pt::new(0, 0), reach, &on, Grid(100));
        assert_eq!(found(50), point(SnapKind::Pin, 40));
        assert_eq!(found(20), point(SnapKind::Wire, 10));
        assert_eq!(found(5), point(SnapKind::Grid, 0));
    }

    #[test]
    fn the_grid_rounds_to_the_nearest_point_on_both_sides_of_zero() {
        let grid = Grid(100);
        assert_eq!(grid.nearest(Pt::new(149, 151)), Pt::new(100, 200));
        assert_eq!(grid.nearest(Pt::new(-149, -151)), Pt::new(-100, -200));
    }
}
