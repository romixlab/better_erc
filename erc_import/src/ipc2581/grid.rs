//! Things on the board by where they are, so that what lies at a place is found without a look at all of them

use super::plane::P;
use std::collections::BTreeMap;

/// The edge of a cell, nm
const CELL_NM: f64 = 500_000.0;
/// A thing that lies in more cells than this is looked at for every place
const CELLS_MAX: f64 = 1_024.0;

type Cell = (i32, i32);

/// The boxes of things by their index
#[derive(Default)]
pub(super) struct Grid {
    cells: BTreeMap<Cell, Vec<usize>>,
    large: Vec<usize>,
}

fn cell(p: P) -> Cell {
    // A cast of a float stops at the ends of the integer's range
    let row = |v: f64| (v / CELL_NM).floor() as i32;
    (row(p.x), row(p.y))
}

impl Grid {
    /// Adds a thing by the lower left and the upper right corner of the box around it
    pub fn add(&mut self, thing: usize, [low, high]: [P; 2]) {
        let (from, to) = (cell(low), cell(high));
        let count = |a: i32, b: i32| f64::from(b) - f64::from(a) + 1.0;
        if count(from.0, to.0) * count(from.1, to.1) > CELLS_MAX {
            self.large.push(thing);
            return;
        }
        for x in from.0..=to.0 {
            for y in from.1..=to.1 {
                self.cells.entry((x, y)).or_default().push(thing);
            }
        }
    }

    /// The things whose box may hold a place, by index, lowest first
    pub fn at(&self, place: P) -> Vec<usize> {
        let near = self.cells.get(&cell(place)).into_iter().flatten();
        let mut out: Vec<usize> = near.chain(&self.large).copied().collect();
        out.sort_unstable();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_may_be_at_a_place() {
        let mut grid = Grid::default();
        let around = |x: f64, half: f64| [P::new(x - half, -half), P::new(x + half, half)];
        grid.add(2, around(0.0, 1e6));
        grid.add(1, around(5e6, 1e5));
        grid.add(0, around(0.0, 1e9));
        assert_eq!(grid.at(P::new(0.9e6, 0.0)), [0, 2]);
        assert_eq!(grid.at(P::new(5e6, 0.0)), [0, 1]);
        assert_eq!(grid.at(P::new(9e6, 9e6)), [0]);
    }
}
