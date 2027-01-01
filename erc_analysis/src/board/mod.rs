//! The geometry of a board: the shapes of its copper ([`copper`]) and the copper of a net as a graph ([`graph`])

pub mod copper;
pub mod graph;

use erc_model::layout::Pt;

/// Nanometres per millimetre, for thresholds given in millimetres
pub const NM_PER_MM: f64 = 1e6;

/// How KiCad names the zones it makes for teardrops
pub const TEARDROP: &str = "$teardrop";

/// The distance between two points, nm
pub fn distance(a: Pt, b: Pt) -> f64 {
    ((a.x - b.x) as f64).hypot((a.y - b.y) as f64)
}

/// Whether `at` is inside the outline (an even-odd count of the edges to its right)
pub fn holds(outline: &[Pt], at: Pt) -> bool {
    let next = outline.iter().cycle().skip(1);
    let crossed = outline.iter().zip(next).filter(|(a, b)| {
        (a.y > at.y) != (b.y > at.y) && {
            let along = (at.y - a.y) as f64 / (b.y - a.y) as f64;
            (at.x as f64) < a.x as f64 + along * (b.x - a.x) as f64
        }
    });
    crossed.count() % 2 == 1
}
