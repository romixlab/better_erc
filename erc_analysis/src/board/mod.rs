//! The geometry of a board, worked out once and shared by all checks: the shapes of its copper ([`copper`]), the
//! copper of a net as a graph ([`graph`]), the way between two pads with its branches ([`path`]), the planes beside a
//! track ([`planes`]), copper side by side ([`beside`]), and what the solder needs at a pad ([`solder`]).
//! track ([`planes`]), copper side by side ([`beside`]), and a signal from part to part through those in series with
//! it ([`line`]).
//! track ([`planes`]), and copper side by side ([`beside`]). Beside the copper: areas with a drawn outline, such as the
//! board and the courtyards ([`region`]), and the rows of holes at which a board is broken out of its panel
//! ([`perforation`]).
//! track ([`planes`]), copper side by side ([`beside`]), and the spokes between a pad and a fill ([`relief`]).
//! track ([`planes`]), copper side by side ([`beside`]) and over each other ([`stacked`]), the way from a pad to the
//! copper that spreads its current ([`spread`]), and the edge of the board ([`rim`]).
//! track ([`planes`]), copper side by side ([`beside`]), and what the board asks of its fab ([`fab`]).
//! track ([`planes`]), copper side by side ([`beside`]), and the way along the surface round cutouts ([`surface`]).
//! track ([`planes`]), copper side by side ([`beside`]), and the track that a pad is away from a via or a pour
//! ([`reach`]).
//! track ([`planes`]), copper side by side ([`beside`]), what disturbs a track with no plane between ([`near`]), and
//! narrow places in a pour ([`neck`]).
//! track ([`planes`]), and copper side by side ([`beside`]). [`body`] has the size of a part where no pads are stated.
//!
//! [`graph::BoardCopper`] is the entry: it keeps what was worked out, net by net, when it is first asked for. A zone
//! that is not filled, or was filled before the copper around it changed, counts by its outline; what went through one
//! says so, and the planes of a track are not given at all then.

pub mod beside;
pub mod body;
pub mod copper;
pub mod fab;
pub mod graph;
pub mod line;
pub mod near;
pub mod neck;
pub mod path;
pub mod perforation;
pub mod planes;
pub mod solder;

// The return current of a track, the edge of its plane, and copper that hangs at one end (LAY-27, LAY-41, LAY-5)
pub mod edge;
pub mod returns;
pub mod strips;
pub mod region;
pub mod relief;
pub mod rim;
pub mod spread;
pub mod stacked;
pub mod surface;
pub mod reach;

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
