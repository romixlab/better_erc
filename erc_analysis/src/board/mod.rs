//! The geometry of a board, worked out once and shared by all checks.
//!
//! - The copper: its shapes ([`copper`]), the copper of a net as a graph ([`graph`]), the way between two pads with its
//!   branches ([`path`]), a signal through the parts in series with it ([`line`]), the track from a pad to a via or a
//!   pour ([`reach`]), and the copper that spreads the current of a pad ([`spread`]).
//! - The planes beside a track ([`planes`]), their edges ([`edge`]), where the return current changes planes
//!   ([`returns`]), and copper that hangs at one end ([`strips`]).
//! - What is close: copper side by side ([`beside`]), over each other ([`stacked`]), what disturbs a track with no
//!   plane between ([`near`]), and the way along the surface round cutouts ([`surface`]).
//! - Pads and pours: what the solder needs ([`solder`]), the spokes between a pad and a fill ([`relief`]), and narrow
//!   places in a pour ([`neck`]).
//! - The board: its edge ([`rim`]), areas with a drawn outline ([`region`]), the rows of holes at which it is broken out
//!   of its panel ([`perforation`]), what it asks of its fab ([`fab`]), and the size of a part where no pads are
//!   stated ([`body`]).
//!
//! [`graph::BoardCopper`] is the entry: it keeps what was worked out, net by net, when it is first asked for. A zone
//! that is not filled, or was filled before the copper around it changed, counts by its outline; what went through one
//! says so, and the planes of a track are not given at all then.

pub mod beside;
pub mod body;
pub mod copper;
pub mod edge;
pub mod fab;
pub mod graph;
pub mod line;
pub mod near;
pub mod neck;
pub mod path;
pub mod perforation;
pub mod planes;
pub mod reach;
pub mod region;
pub mod relief;
pub mod returns;
pub mod rim;
pub mod solder;
pub mod spread;
pub mod stacked;
pub mod strips;
pub mod surface;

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

#[cfg(test)]
mod tests;
