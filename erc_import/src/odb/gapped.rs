//! The standard symbols with a hole or gaps in them: rings, thermals, butterflies, and plates of a stencil.
//!
//! The specification gives each of them a name and a picture. One whose picture leaves a part of its shape open stays
//! unknown: thermals whose gaps go through the corners of an area that is not square, and plates with rounded corners.

use super::geometry::{Arc, Work};
use super::paint::{Stroke, painted};
use super::symbols::{Piece, Symbol, lines};
use erc_model::layout::{Geom, Pt};
use std::f64::consts::TAU;

/// The most gaps of a thermal
const GAPS_MAX: f64 = 64.0;
/// The most pads of a D-pack
const PADS_MAX: f64 = 1_024.0;

const ORIGIN: Pt = Pt { x: 0, y: 0 };

/// The gaps of a thermal: where the first one is, counter-clockwise from the right in degrees, how many, how wide
#[derive(Clone, Copy)]
struct Gaps {
    first: f64,
    count: f64,
    width: i64,
}

/// A symbol by the letters of its name, its sizes in nm, and the same numbers as they are written, for angles and
/// counts. `last` is what follows the sizes.
pub(super) fn standard(prefix: &str, sizes: &[i64], written: &[f64], last: &[&str]) -> Symbol {
    shape(prefix, sizes, written, last).unwrap_or(Symbol::Unknown)
}

fn shape(prefix: &str, sizes: &[i64], written: &[f64], last: &[&str]) -> Option<Symbol> {
    // An oblong thermal says whether the ends at its gaps are straight; round ones are not drawn in the specification
    let is_plain = match prefix {
        "oblong_ths" => last == ["s"],
        _ => last.is_empty(),
    };
    if !is_plain {
        return None;
    }
    match (prefix, sizes) {
        ("donut_sr", [outer, inner]) => cut(rect(square(*outer)), vec![circle(*inner)]),
        ("donut_o", [w, h, line]) => {
            let size = Pt::new(*w, *h);
            cut(oval(size), vec![oval(within(size, *line)?)])
        }
        ("bfr", [d]) => {
            // The upper left and the lower right quarter, each from a level line on
            let quarters = [-d / 2, d / 2].map(|r| {
                let arc = Arc {
                    start: Pt::new(r, 0),
                    end: Pt::new(0, r),
                    center: ORIGIN,
                    is_clockwise: true,
                };
                let mut corners = vec![ORIGIN, arc.start];
                corners.extend(arc.chords());
                filled(corners)
            });
            Some(Symbol::Drawn(quarters.into()))
        }
        ("bfs", [side]) => {
            let (half, quarter) = (side / 2, side / 4);
            let places = [Pt::new(-quarter, -quarter), Pt::new(quarter, quarter)];
            Some(Symbol::Drawn(
                places.map(|at| moved(rect(square(half)), at)).into(),
            ))
        }
        // Flat on its left and round on its right
        ("oval_h", [w, h]) if w * 2 >= *h => {
            let (half, radius) = (w / 2, h / 2);
            let start = Pt::new(half - radius, -radius);
            let arc = Arc {
                start,
                end: Pt::new(half - radius, radius),
                center: Pt::new(half - radius, 0),
                is_clockwise: true,
            };
            let mut corners = vec![Pt::new(-half, radius), Pt::new(-half, -radius), start];
            corners.extend(arc.chords());
            corners.dedup();
            Some(Symbol::Drawn(vec![filled(corners)]))
        }
        ("hplate" | "rhplate" | "fhplate", _) => plate(prefix, sizes),
        ("dpack", [w, h, across, down, _, _]) => pads(
            Pt::new(*w, *h),
            Pt::new(*across, *down),
            [*written.get(4)?, *written.get(5)?],
        ),
        _ => {
            let [_, _, first, count, ..] = written else {
                return None;
            };
            let gaps = Gaps {
                first: *first,
                count: *count,
                width: *sizes.get(4)?,
            };
            with_gaps(prefix, sizes, gaps)
        }
    }
}

fn square(side: i64) -> Pt {
    Pt::new(side, side)
}

/// The thermals: outer size, inner size or height, angle and count of the gaps and their width, then the width of the
/// edge where the sizes do not give it
fn with_gaps(prefix: &str, sizes: &[i64], gaps: Gaps) -> Option<Symbol> {
    match (prefix, sizes) {
        ("thr", [outer, inner, _, _, _]) => rounded(*outer, *inner, gaps),
        ("ths", [outer, inner, _, _, _]) => {
            thermal(circle(*outer), circle(*inner), square(*outer), gaps)
        }
        ("s_ths", [outer, inner, _, _, _]) => {
            let hole = rect(square(*inner));
            thermal(rect(square(*outer)), hole, square(*outer), gaps)
        }
        ("sr_ths", [outer, inner, _, _, _]) => {
            thermal(rect(square(*outer)), circle(*inner), square(*outer), gaps)
        }
        ("rc_ths", [w, h, _, _, _, line]) => {
            let size = Pt::new(*w, *h);
            thermal(rect(size), rect(within(size, *line)?), size, gaps)
        }
        ("o_ths" | "oblong_ths", [w, h, _, _, _, line]) => {
            let size = Pt::new(*w, *h);
            thermal(oval(size), oval(within(size, *line)?), size, gaps)
        }
        _ => None,
    }
}

/// The plates of a stencil whose corners are sharp, pointed or cut on their right
fn plate(prefix: &str, sizes: &[i64]) -> Option<Symbol> {
    let (w, h) = (sizes.first()? / 2, sizes.get(1)? / 2);
    let right = match (prefix, sizes) {
        ("hplate", [_, _, cut]) if *cut <= 2 * w => {
            vec![Pt::new(w - cut, -h), Pt::new(w, 0), Pt::new(w - cut, h)]
        }
        ("rhplate", [_, _, cut]) if *cut < 2 * w => {
            vec![Pt::new(w, -h), Pt::new(w - cut, 0), Pt::new(w, h)]
        }
        ("fhplate", [_, _, down, across]) if *across < 2 * w && *down < h => vec![
            Pt::new(w - across, -h),
            Pt::new(w, down - h),
            Pt::new(w, h - down),
            Pt::new(w - across, h),
        ],
        _ => return None,
    };
    let mut corners = vec![Pt::new(-w, h), Pt::new(-w, -h)];
    corners.extend(right);
    Some(Symbol::Drawn(vec![filled(corners)]))
}

/// Equal rectangles that fill an area but for the gaps between them
fn pads(size: Pt, gap: Pt, counts: [f64; 2]) -> Option<Symbol> {
    let [across, down] = counts;
    let is_count = |n: f64| n.fract() == 0.0 && n >= 1.0;
    if !is_count(across) || !is_count(down) || across * down > PADS_MAX {
        return None;
    }
    let (across, down) = (across as i64, down as i64);
    let own = Pt::new(
        (size.x - gap.x * (across - 1)) / across,
        (size.y - gap.y * (down - 1)) / down,
    );
    if own.x <= 0 || own.y <= 0 {
        return None;
    }
    let first = Pt::new((own.x - size.x) / 2, (own.y - size.y) / 2);
    let at = |x: i64, y: i64| Pt::new(first.x + x * (own.x + gap.x), first.y + y * (own.y + gap.y));
    let places = (0..down).flat_map(|y| (0..across).map(move |x| (x, y)));
    let all = places.map(|(x, y)| moved(rect(own), at(x, y)));
    Some(Symbol::Drawn(all.collect()))
}

/// An area less its middle and less gaps that run outwards from the origin
fn thermal(outer: Piece, inner: Piece, size: Pt, gaps: Gaps) -> Option<Symbol> {
    // Through the corners or at 45 degrees is one thing only in a square
    if size.x != size.y && gaps.angles()?.iter().any(|a| a % 90.0 != 0.0) {
        return None;
    }
    let far = size.x + size.y;
    let mut taken = vec![inner];
    for angle in gaps.angles()? {
        let (sin, cos) = angle.to_radians().sin_cos();
        let half = gaps.width as f64 / 2.0;
        // Along the gap, then to its left; y is down
        let corner = |along: f64, aside: f64| {
            Pt::new(
                (along * cos - aside * sin).round() as i64,
                (-along * sin - aside * cos).round() as i64,
            )
        };
        let far = far as f64;
        taken.push(filled(vec![
            corner(0.0, half),
            corner(far, half),
            corner(far, -half),
            corner(0.0, -half),
        ]));
    }
    cut(outer, taken)
}

/// A ring whose pieces end round, the gaps measured between the ends
fn rounded(outer: i64, inner: i64, gaps: Gaps) -> Option<Symbol> {
    let (middle, width) = ((outer + inner) / 4, (outer - inner) / 2);
    let angles = gaps.angles()?;
    if width <= 0 {
        return None;
    }
    let short = (gaps.width + width) as f64 / 2.0 / middle as f64;
    let sweep = TAU / gaps.count;
    if short >= 1.0 || 2.0 * short.asin() >= sweep {
        return None;
    }
    let at = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        let r = middle as f64;
        Pt::new((r * cos).round() as i64, (-r * sin).round() as i64)
    };
    let mut out = Vec::new();
    for angle in angles {
        let first = angle.to_radians() + short.asin();
        let arc = Arc {
            start: at(first),
            end: at(first + sweep - 2.0 * short.asin()),
            center: ORIGIN,
            is_clockwise: false,
        };
        out.extend(lines(arc.start, &arc.chords(), width));
    }
    Some(Symbol::Drawn(out))
}

impl Gaps {
    fn angles(self) -> Option<Vec<f64>> {
        let is_count = self.count.fract() == 0.0 && (1.0..=GAPS_MAX).contains(&self.count);
        let angle = |i: u32| self.first + 360.0 / self.count * f64::from(i);
        is_count.then(|| (0..self.count as u32).map(angle).collect())
    }
}

/// What is left of a piece; `None` when that is nothing
fn cut(from: Piece, taken: Vec<Piece>) -> Option<Symbol> {
    let strokes =
        [(vec![from], false), (taken, true)].map(|(pieces, is_taken)| Stroke { pieces, is_taken });
    let islands = painted(&strokes, &mut Work::new()).ok()?;
    (!islands.is_empty()).then(|| Symbol::Drawn(islands.into_iter().map(filled).collect()))
}

/// The size of a hole that leaves an edge of this width
fn within(size: Pt, line: i64) -> Option<Pt> {
    let inner = Pt::new(size.x - 2 * line, size.y - 2 * line);
    (line > 0 && inner.x > 0 && inner.y > 0).then_some(inner)
}

fn filled(corners: Vec<Pt>) -> Piece {
    Piece {
        geom: Geom::Poly(corners),
        width: 0,
    }
}

fn moved(piece: Piece, by: Pt) -> Piece {
    piece.placed(&|p: Pt| Pt::new(p.x + by.x, p.y + by.y))
}

fn rect(size: Pt) -> Piece {
    let (w, h) = (size.x / 2, size.y / 2);
    filled(vec![
        Pt::new(-w, -h),
        Pt::new(w, -h),
        Pt::new(w, h),
        Pt::new(-w, h),
    ])
}

fn circle(diameter: i64) -> Piece {
    Piece {
        geom: Geom::Circle {
            center: ORIGIN,
            radius: diameter / 2,
        },
        width: 0,
    }
}

fn oval(size: Pt) -> Piece {
    let end = Pt::new((size.x - size.y).max(0) / 2, (size.y - size.x).max(0) / 2);
    Piece {
        geom: Geom::Line(Pt::new(-end.x, -end.y), end),
        width: size.x.min(size.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::odb::geometry::twice_area;
    use std::f64::consts::PI;

    const UM: i64 = 1_000;

    fn of(prefix: &str, numbers: &[f64]) -> Symbol {
        let sizes: Vec<i64> = numbers.iter().map(|v| (v * 1_000.0) as i64).collect();
        standard(prefix, &sizes, numbers, &[])
    }

    fn has(symbol: &Symbol, x: i64, y: i64) -> bool {
        let pieces = symbol.pieces().unwrap();
        pieces
            .iter()
            .any(|p| p.depth_of(Pt::new(x * UM, y * UM)) > 0.0)
    }

    /// The pieces and their area together, µm²
    fn area(symbol: &Symbol) -> (usize, f64) {
        let pieces = symbol.pieces().unwrap();
        let of_piece = |p: &Piece| match &p.geom {
            Geom::Poly(corners) => twice_area(corners).abs() as f64 / 2e6,
            other => panic!("{other:?}"),
        };
        (pieces.len(), pieces.iter().map(of_piece).sum())
    }

    #[test]
    fn rings_and_plates_have_their_area() {
        let ring = PI / 4.0 * (200.0_f64.powi(2) - 100.0_f64.powi(2));
        let cases: [(&str, &[f64], usize, f64); 9] = [
            ("donut_sr", &[200.0, 100.0], 1, 40_000.0 - PI * 2_500.0),
            (
                "donut_o",
                &[300.0, 100.0, 20.0],
                1,
                8_000.0 + PI / 4.0 * 6_400.0,
            ),
            ("bfr", &[200.0], 2, PI * 5_000.0),
            ("bfs", &[200.0], 2, 20_000.0),
            ("oval_h", &[300.0, 100.0], 1, 25_000.0 + PI * 1_250.0),
            ("hplate", &[200.0, 100.0, 50.0], 1, 17_500.0),
            ("rhplate", &[200.0, 100.0, 50.0], 1, 17_500.0),
            ("fhplate", &[200.0, 100.0, 20.0, 50.0], 1, 19_000.0),
            // Four gaps of 10 across a ring that is 50 wide
            ("ths", &[200.0, 100.0, 45.0, 4.0, 10.0], 4, ring - 2_000.0),
        ];
        for (prefix, numbers, count, wanted) in cases {
            let (pieces, got) = area(&of(prefix, numbers));
            assert_eq!(pieces, count, "{prefix}");
            assert!(
                (got - wanted).abs() < wanted * 0.02,
                "{prefix}: {got} {wanted}"
            );
        }
    }

    // As in the pictures; y is down here
    #[test]
    fn which_way_they_lie() {
        for name in ["bfr", "bfs"] {
            let wings = of(name, &[200.0]);
            assert!(has(&wings, -40, -40) && has(&wings, 40, 40), "{name}");
            assert!(!has(&wings, 40, -40) && !has(&wings, -40, 40), "{name}");
        }
        let half = of("oval_h", &[300.0, 100.0]);
        assert!(has(&half, -148, -48) && !has(&half, 148, -48) && has(&half, 148, 0));
        let arrow = of("hplate", &[200.0, 100.0, 50.0]);
        assert!(has(&arrow, -98, -48) && !has(&arrow, 98, -48) && has(&arrow, 97, 0));
    }

    /// The first gap is at its angle counter-clockwise from the right, so upwards, and the others go around from it
    #[test]
    fn where_the_gaps_are() {
        for name in ["ths", "thr", "s_ths", "sr_ths"] {
            let three = of(name, &[200.0, 150.0, 30.0, 3.0, 10.0]);
            let at = |degrees: f64| {
                let (sin, cos) = degrees.to_radians().sin_cos();
                has(
                    &three,
                    (88.0 * cos).round() as i64,
                    (-88.0 * sin).round() as i64,
                )
            };
            assert!(!at(30.0) && !at(150.0) && !at(270.0), "{name}");
            assert!(at(90.0) && at(210.0) && at(330.0), "{name}");
        }
    }

    #[test]
    fn a_thermal_of_an_area_that_is_not_square() {
        let level = of("rc_ths", &[300.0, 200.0, 0.0, 4.0, 10.0, 20.0]);
        assert_eq!(area(&level), (4, 60_000.0 - 260.0 * 160.0 - 800.0));
        assert!(!has(&level, 140, 0) && has(&level, 140, 20));
        // Through the corner or at 45 degrees: the specification does not say
        assert_eq!(
            of("rc_ths", &[300.0, 200.0, 45.0, 4.0, 10.0, 20.0]),
            Symbol::Unknown
        );
        let oval = of("o_ths", &[300.0, 200.0, 90.0, 2.0, 10.0, 20.0]);
        assert!(!has(&oval, 0, 90) && !has(&oval, 0, -90) && has(&oval, 140, 0));
    }

    #[test]
    fn a_pack_of_pads() {
        let pack = of("dpack", &[100.0, 100.0, 20.0, 10.0, 3.0, 2.0]);
        assert_eq!(area(&pack), (6, 6.0 * 20.0 * 45.0));
        assert!(
            has(&pack, -45, 45) && has(&pack, 0, 45) && !has(&pack, 20, 45) && !has(&pack, 0, 0)
        );
    }

    #[test]
    fn what_makes_no_shape() {
        let cases: [(&str, &[f64]); 8] = [
            ("ths", &[200.0, 100.0, 45.0, 1e9, 10.0]),
            ("ths", &[200.0, 100.0, 45.0, 2.5, 10.0]),
            ("ths", &[100.0, 200.0, 45.0, 4.0, 10.0]),
            ("thr", &[200.0, 100.0, 45.0, 4.0, 200.0]),
            ("thr", &[0.0, 0.0, 45.0, 4.0, 10.0]),
            ("donut_o", &[300.0, 100.0, 50.0]),
            ("dpack", &[100.0, 100.0, 90.0, 10.0, 3.0, 2.0]),
            ("cross", &[100.0, 100.0, 20.0, 20.0, 50.0, 50.0]),
        ];
        for (prefix, numbers) in cases {
            assert_eq!(of(prefix, numbers), Symbol::Unknown, "{prefix} {numbers:?}");
        }
        assert_eq!(standard("bfr", &[1_000], &[1.0], &["r5"]), Symbol::Unknown);
    }
}
