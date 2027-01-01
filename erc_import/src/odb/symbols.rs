//! The symbols that pads and lines are drawn with: the standard ones, whose name is their shape (`rect60x20xr5`), and
//! those of the job's own `symbols` directory, drawn from features.
//!
//! A symbol lies around its origin, unrotated, in nm with y down. One whose shape the specification leaves open is
//! unknown, and what is drawn with it is said to be.

use super::features::{self, Drawn, Limits};
use super::gapped;
use super::geometry::{self, Arc};
use super::job::Job;
use super::paint::{Stroke, painted};
use super::text::Units;
use erc_model::footprint::rotate;
use erc_model::layout::{Geom, Pt};
use std::collections::BTreeMap;
use std::rc::Rc;

/// How deep symbols may be made of other symbols
const NESTED_MAX: usize = 8;
/// The most pieces of one symbol
const PIECES_MAX: usize = 20_000;
/// The most different symbols of a job
const SYMBOLS_MAX: usize = 200_000;

/// A filled piece of a symbol, or a line of a width
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Piece {
    pub geom: Geom,
    pub width: i64,
}

/// Which corners of a rectangle are cut or rounded: top right, then on counter-clockwise, as the format numbers them
type Corners = [bool; 4];

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Symbol {
    Round(i64),
    Rect(Pt),
    Oval(Pt),
    Rounded {
        size: Pt,
        radius: i64,
        corners: Corners,
    },
    Chamfered {
        size: Pt,
        cut: i64,
        corners: Corners,
    },
    Drawn(Vec<Piece>),
    /// `null`: a place without a shape
    Nothing,
    Unknown,
}

/// How a symbol is put on a layer: mirrored left to right first, then turned counter-clockwise to the eye, degrees
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Turn {
    pub degrees: f64,
    pub is_mirrored: bool,
}

impl Turn {
    pub fn of(self, p: Pt) -> Pt {
        let p = match self.is_mirrored {
            true => Pt::new(-p.x, p.y),
            false => p,
        };
        rotate(p, self.degrees)
    }
}

impl Symbol {
    /// The width of a line drawn with it: that of a round or a square symbol
    pub fn line_width(&self) -> Option<i64> {
        match self {
            Symbol::Round(d) => Some(*d),
            Symbol::Rect(size) if size.x == size.y => Some(size.x),
            _ => None,
        }
    }

    /// Mirrored left to right
    pub fn mirrored(&self) -> Symbol {
        let swapped = |[tr, tl, bl, br]: Corners| [tl, tr, br, bl];
        match self {
            Symbol::Rounded {
                size,
                radius,
                corners,
            } => Symbol::Rounded {
                size: *size,
                radius: *radius,
                corners: swapped(*corners),
            },
            Symbol::Chamfered { size, cut, corners } => Symbol::Chamfered {
                size: *size,
                cut: *cut,
                corners: swapped(*corners),
            },
            Symbol::Drawn(pieces) => {
                let turn = Turn {
                    degrees: 0.0,
                    is_mirrored: true,
                };
                let place = |p: Pt| turn.of(p);
                Symbol::Drawn(pieces.iter().map(|p| p.placed(&place)).collect())
            }
            other => other.clone(),
        }
    }

    /// Larger by `by` nm all around, both sides together
    pub fn resized(&self, by: i64) -> Symbol {
        let more = |v: i64| (v + by).max(0);
        let size_of = |size: Pt| Pt::new(more(size.x), more(size.y));
        match self {
            Symbol::Round(d) => Symbol::Round(more(*d)),
            Symbol::Rect(size) => Symbol::Rect(size_of(*size)),
            Symbol::Oval(size) => Symbol::Oval(size_of(*size)),
            Symbol::Rounded {
                size,
                radius,
                corners,
            } => Symbol::Rounded {
                size: size_of(*size),
                radius: (radius + by / 2).max(0),
                corners: *corners,
            },
            Symbol::Nothing => Symbol::Nothing,
            _ if by == 0 => self.clone(),
            _ => Symbol::Unknown,
        }
    }

    /// The box around it, half its width and half its height; `None` for one that is not known
    pub fn half_size(&self) -> Option<Pt> {
        let half = |size: &Pt| Pt::new(size.x / 2, size.y / 2);
        Some(match self {
            Symbol::Round(d) => Pt::new(d / 2, d / 2),
            Symbol::Rect(size)
            | Symbol::Oval(size)
            | Symbol::Rounded { size, .. }
            | Symbol::Chamfered { size, .. } => half(size),
            Symbol::Drawn(pieces) => {
                let mut out = Pt::new(0, 0);
                for (p, r) in pieces.iter().flat_map(Piece::reach) {
                    out = Pt::new(out.x.max(p.x.abs() + r), out.y.max(p.y.abs() + r));
                }
                out
            }
            Symbol::Nothing => Pt::new(0, 0),
            Symbol::Unknown => return None,
        })
    }

    /// It as filled polygons, circles and lines
    pub fn pieces(&self) -> Option<Vec<Piece>> {
        let filled = |corners: Vec<Pt>| {
            vec![Piece {
                geom: Geom::Poly(corners),
                width: 0,
            }]
        };
        Some(match self {
            Symbol::Round(d) => vec![Piece {
                geom: Geom::Circle {
                    center: Pt::new(0, 0),
                    radius: d / 2,
                },
                width: 0,
            }],
            Symbol::Rect(size) => filled(cornered(*size, 0, [false; 4], Corner::Cut)),
            Symbol::Oval(size) => {
                let (w, h) = (size.x, size.y);
                let end = Pt::new((w - h).max(0) / 2, (h - w).max(0) / 2);
                vec![Piece {
                    geom: Geom::Line(Pt::new(-end.x, -end.y), end),
                    width: w.min(h),
                }]
            }
            Symbol::Rounded {
                size,
                radius,
                corners,
            } => filled(cornered(*size, *radius, *corners, Corner::Round)),
            Symbol::Chamfered { size, cut, corners } => {
                filled(cornered(*size, *cut, *corners, Corner::Cut))
            }
            Symbol::Drawn(pieces) => pieces.clone(),
            Symbol::Nothing => Vec::new(),
            Symbol::Unknown => return None,
        })
    }
}

impl Piece {
    pub fn placed(&self, place: &dyn Fn(Pt) -> Pt) -> Piece {
        let geom = match &self.geom {
            Geom::Line(a, b) => Geom::Line(place(*a), place(*b)),
            Geom::Circle { center, radius } => Geom::Circle {
                center: place(*center),
                radius: *radius,
            },
            Geom::Poly(corners) => Geom::Poly(corners.iter().map(|p| place(*p)).collect()),
            // Symbols are made of the three above
            other => other.clone(),
        };
        Piece {
            geom,
            width: self.width,
        }
    }

    /// Points of it with how far it reaches around each
    fn reach(&self) -> Vec<(Pt, i64)> {
        let half = self.width / 2;
        match &self.geom {
            Geom::Line(a, b) => vec![(*a, half), (*b, half)],
            Geom::Circle { center, radius } => vec![(*center, radius + half)],
            Geom::Poly(corners) => corners.iter().map(|p| (*p, half)).collect(),
            _ => Vec::new(),
        }
    }

    /// How far inside it a point lies, nm; not above 0 for one outside
    pub fn depth_of(&self, p: Pt) -> f64 {
        let half = self.width as f64 / 2.0;
        let to = |q: Pt| ((p.x - q.x) as f64).hypot((p.y - q.y) as f64);
        match &self.geom {
            Geom::Circle { center, radius } => *radius as f64 + half - to(*center),
            Geom::Line(a, b) => half - geometry::edge_distance(p, &[*a, *b]),
            Geom::Poly(corners) => {
                let edge = geometry::edge_distance(p, corners);
                match geometry::is_inside(p, corners) {
                    true => edge + half,
                    false => half - edge,
                }
            }
            _ => f64::NEG_INFINITY,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Corner {
    Cut,
    Round,
}

/// A rectangle with some of its corners cut or rounded by `by`
fn cornered(size: Pt, by: i64, corners: Corners, how: Corner) -> Vec<Pt> {
    let (w, h) = (size.x / 2, size.y / 2);
    let by = by.clamp(0, w.min(h));
    let mut out = Vec::new();
    // Counter-clockwise from the top right, where y is negative; each corner from the edge before it to the one after
    let around = [(1, -1), (-1, -1), (-1, 1), (1, 1)];
    for (i, ((sx, sy), is_cut)) in around.into_iter().zip(corners).enumerate() {
        if !is_cut || by == 0 {
            out.push(Pt::new(sx * w, sy * h));
            continue;
        }
        let on_side = Pt::new(sx * w, sy * (h - by));
        let on_level = Pt::new(sx * (w - by), sy * h);
        let (start, end) = match i % 2 {
            0 => (on_side, on_level),
            _ => (on_level, on_side),
        };
        out.push(start);
        match how {
            Corner::Cut => out.push(end),
            Corner::Round => out.extend(
                Arc {
                    start,
                    end,
                    center: Pt::new(sx * (w - by), sy * (h - by)),
                    is_clockwise: false,
                }
                .chords(),
            ),
        }
    }
    out.dedup();
    out
}

/// The name of a standard symbol taken apart: its letters, then its numbers, each with the letters before it
struct Name<'n> {
    prefix: &'n str,
    parts: Vec<(&'n str, &'n str)>,
}

impl Name<'_> {
    fn of(name: &str) -> Option<Name<'_>> {
        let end = name.find(|c: char| c.is_ascii_digit() || c == '.')?;
        let (prefix, rest) = name.split_at(end);
        let parts = rest
            .split('x')
            .map(|part| part.split_at(part.find(|c: char| !c.is_ascii_lowercase()).unwrap_or(0)))
            .collect();
        Some(Name { prefix, parts })
    }
}

/// The corners a name lists (`13`), all of them without a list
fn corners(part: Option<&&(&str, &str)>) -> Option<Corners> {
    let Some(("", list)) = part.map(|p| **p) else {
        return part.is_none().then_some([true; 4]);
    };
    let mut out = [false; 4];
    for c in list.chars() {
        *out.get_mut((c.to_digit(10)? as usize).checked_sub(1)?)? = true;
    }
    Some(out)
}

/// A standard symbol by its name; `None` for a name that is none
fn standard(name: &str, units: Units) -> Option<Symbol> {
    let of = Name::of(name)?;
    // The sizes come first, without letters
    let sizes: Vec<i64> = of
        .parts
        .iter()
        .take_while(|(letters, _)| letters.is_empty())
        .map_while(|(_, number)| units.size(number).filter(|v| *v >= 0))
        .collect();
    let more: Vec<&(&str, &str)> = of.parts.iter().skip(sizes.len()).collect();
    let polygon = |corners: Vec<Pt>| {
        Symbol::Drawn(vec![Piece {
            geom: Geom::Poly(corners),
            width: 0,
        }])
    };
    let symbol = match (of.prefix, sizes.as_slice()) {
        ("r", [d]) if more.is_empty() => Symbol::Round(*d),
        ("s", [d]) if more.is_empty() => Symbol::Rect(Pt::new(*d, *d)),
        // `s100xr20` and `rect100x50xr20x13`, whose list of corners reads like one more size
        ("s", [d]) => cut_rect(Pt::new(*d, *d), &more, units)?,
        ("rect", [w, h]) if more.is_empty() => Symbol::Rect(Pt::new(*w, *h)),
        ("rect", [w, h]) => cut_rect(Pt::new(*w, *h), &more, units)?,
        ("oval", [w, h]) if more.is_empty() => Symbol::Oval(Pt::new(*w, *h)),
        ("hole", [d, ..]) => Symbol::Round(*d),
        ("null", _) => Symbol::Nothing,
        ("di", [w, h]) if more.is_empty() => {
            let (w, h) = (w / 2, h / 2);
            polygon(vec![
                Pt::new(0, -h),
                Pt::new(w, 0),
                Pt::new(0, h),
                Pt::new(-w, 0),
            ])
        }
        ("oct", [w, h, cut]) => Symbol::Chamfered {
            size: Pt::new(*w, *h),
            cut: *cut,
            corners: [true; 4],
        },
        ("hex_l", [w, h, cut]) => {
            let (w, h) = (w / 2, h / 2);
            let inner = (w - cut).max(0);
            polygon(vec![
                Pt::new(-w, 0),
                Pt::new(-inner, -h),
                Pt::new(inner, -h),
                Pt::new(w, 0),
                Pt::new(inner, h),
                Pt::new(-inner, h),
            ])
        }
        ("hex_s", [w, h, cut]) => {
            let (w, h) = (w / 2, h / 2);
            let inner = (h - cut).max(0);
            polygon(vec![
                Pt::new(0, -h),
                Pt::new(w, -inner),
                Pt::new(w, inner),
                Pt::new(0, h),
                Pt::new(-w, inner),
                Pt::new(-w, -inner),
            ])
        }
        ("tri", [base, h]) => {
            let (b, h) = (base / 2, h / 2);
            polygon(vec![Pt::new(0, -h), Pt::new(b, h), Pt::new(-b, h)])
        }
        ("el", [w, h]) => {
            const CORNERS: usize = 72;
            let corner = |i: usize| {
                let (sin, cos) = (i as f64 / CORNERS as f64 * std::f64::consts::TAU).sin_cos();
                Pt::new(
                    (*w as f64 / 2.0 * cos).round() as i64,
                    (*h as f64 / 2.0 * sin).round() as i64,
                )
            };
            polygon((0..CORNERS).map(corner).collect())
        }
        ("donut_r", [outer, inner]) => {
            // A line drawn along the middle of the ring
            let (middle, width) = ((outer + inner) / 4, (outer - inner) / 2);
            if width <= 0 {
                return None;
            }
            let start = Pt::new(middle, 0);
            let around = Arc {
                start,
                end: start,
                center: Pt::new(0, 0),
                is_clockwise: true,
            };
            Symbol::Drawn(lines(start, &around.chords(), width))
        }
        ("donut_s", [outer, inner]) if more.is_empty() => {
            frame(Pt::new(*outer, *outer), (outer - inner) / 2)?
        }
        ("donut_rc", [w, h, line]) if more.is_empty() => frame(Pt::new(*w, *h), *line)?,
        (
            "donut_sr" | "donut_s" | "donut_rc" | "donut_o" | "thr" | "ths" | "s_ths" | "s_tho"
            | "s_thr" | "sr_ths" | "rc_ths" | "rc_tho" | "o_ths" | "oblong_ths" | "bfr" | "bfs"
            | "oval_h" | "moire" | "hplate" | "rhplate" | "fhplate" | "radhplate" | "dshape"
            | "cross" | "dogbone" | "dpack",
            [_, ..],
        ) => {
            let numbers = of.parts.iter().take(sizes.len());
            let written = numbers.map_while(|(_, number)| number.parse().ok());
            let last = more
                .iter()
                .map(|(letters, number)| match letters.is_empty() {
                    true => *number,
                    false => *letters,
                });
            let (written, last): (Vec<f64>, Vec<&str>) = (written.collect(), last.collect());
            gapped::standard(of.prefix, &sizes, &written, &last)
        }
        _ => return None,
    };
    Some(symbol)
}

/// `xr20`, `xc20`, and with a list of corners
fn cut_rect(size: Pt, more: &[&(&str, &str)], units: Units) -> Option<Symbol> {
    let (how, by) = more.first()?;
    if more.len() > 2 {
        return None;
    }
    let by = units.size(by).filter(|v| *v >= 0)?;
    let corners = corners(more.get(1))?;
    match *how {
        "r" => Some(Symbol::Rounded {
            size,
            radius: by,
            corners,
        }),
        "c" => Some(Symbol::Chamfered {
            size,
            cut: by,
            corners,
        }),
        _ => None,
    }
}

/// A rectangle with a hole, its edge `line` wide
fn frame(size: Pt, line: i64) -> Option<Symbol> {
    let inner = Pt::new(size.x - 2 * line, size.y - 2 * line);
    if line <= 0 || inner.x <= 0 || inner.y <= 0 {
        return None;
    }
    let ring = |size| cornered(size, 0, [false; 4], Corner::Cut);
    let joined = geometry::joined(&ring(size), &[&ring(inner)], &mut geometry::Work::new());
    Some(Symbol::Drawn(vec![Piece {
        geom: Geom::Poly(joined.ok()?),
        width: 0,
    }]))
}

/// A chain of lines of one width
pub(super) fn lines(start: Pt, to: &[Pt], width: i64) -> Vec<Piece> {
    let from = std::iter::once(&start).chain(to);
    from.zip(to)
        .map(|(a, b)| Piece {
            geom: Geom::Line(*a, *b),
            width,
        })
        .collect()
}

/// The symbols of a job, each read once
pub(super) struct Symbols<'j, 'f> {
    job: &'j Job<'f>,
    /// The units of a file that states none
    units: Units,
    known: BTreeMap<(String, Units), Rc<Symbol>>,
    /// The names that no shape is known for
    pub unknown: BTreeMap<String, String>,
}

impl<'j, 'f> Symbols<'j, 'f> {
    pub fn new(job: &'j Job<'f>, units: Units) -> Symbols<'j, 'f> {
        Symbols {
            job,
            units,
            known: BTreeMap::new(),
            unknown: BTreeMap::new(),
        }
    }

    pub fn get(&mut self, name: &str, units: Units, limits: &mut Limits) -> Rc<Symbol> {
        self.at_depth(name, units, limits, 0)
    }

    fn at_depth(
        &mut self,
        name: &str,
        units: Units,
        limits: &mut Limits,
        depth: usize,
    ) -> Rc<Symbol> {
        let key = (name.to_ascii_lowercase(), units);
        if let Some(known) = self.known.get(&key) {
            return known.clone();
        }
        let mut why = String::from("its shape is not known");
        let found = match standard(&key.0, units) {
            Some(symbol) => symbol,
            None if depth >= NESTED_MAX || self.known.len() >= SYMBOLS_MAX => {
                why = "there are too many symbols, or too many in one another".into();
                Symbol::Unknown
            }
            None => match self.own(name, limits, depth) {
                Ok(symbol) => symbol,
                Err(reason) => {
                    why = reason;
                    Symbol::Unknown
                }
            },
        };
        if found == Symbol::Unknown && self.unknown.len() < SYMBOLS_MAX {
            self.unknown.insert(key.0.clone(), why);
        }
        let found = Rc::new(found);
        self.known.insert(key, found.clone());
        found
    }

    /// A symbol of the job's own, from its features
    fn own(&mut self, name: &str, limits: &mut Limits, depth: usize) -> Result<Symbol, String> {
        let text = self.job.text(&["symbols", name, "features"]);
        let text = text.map_err(|e| e.to_string())?;
        let text = text.ok_or("the job has no such symbol")?;
        let read = features::read(&text, self.units, limits);
        if read.unread > 0 {
            return Err(format!("{} of its features cannot be read", read.unread));
        }
        let mut strokes: Vec<Stroke> = Vec::new();
        let mut count = 0;
        for feature in &read.features {
            let mut pieces = Vec::new();
            match &feature.drawn {
                Drawn::Line { ends, symbol } => {
                    let width = self.width(&read, *symbol, limits, depth)?;
                    pieces.extend(lines(ends[0], &ends[1..], width));
                }
                Drawn::Arc { arc, symbol } => {
                    let width = self.width(&read, *symbol, limits, depth)?;
                    pieces.extend(lines(arc.start, &arc.chords(), width));
                }
                Drawn::Pad {
                    at,
                    symbol,
                    resize,
                    turn,
                } => {
                    let (name, units) = read.symbol(*symbol).ok_or("a symbol without a name")?;
                    let inner = self.at_depth(name, units, limits, depth + 1);
                    let inner = inner.resized(*resize);
                    let is_alone = read.features.len() == 1 && !feature.is_negative;
                    if is_alone && *at == Pt::new(0, 0) && *turn == Turn::default() {
                        return Ok(inner);
                    }
                    let inner = inner
                        .pieces()
                        .ok_or_else(|| format!("its part `{name}` is not known"))?;
                    let place = |p: Pt| {
                        let p = turn.of(p);
                        Pt::new(at.x + p.x, at.y + p.y)
                    };
                    pieces.extend(inner.iter().map(|p| p.placed(&place)));
                }
                Drawn::Surface(rings) => {
                    let filled = features::islands(&read.rings[rings.clone()], &mut limits.joining);
                    for corners in filled.map_err(|e| e.to_string())? {
                        pieces.push(Piece {
                            geom: Geom::Poly(corners),
                            width: 0,
                        });
                    }
                }
                Drawn::Text(_) | Drawn::Unread => return Err("it has a text".into()),
            }
            count += pieces.len();
            if count > PIECES_MAX {
                return Err(format!("it has more than {PIECES_MAX} pieces"));
            }
            strokes.push(Stroke {
                pieces,
                is_taken: feature.is_negative,
            });
        }
        if strokes.iter().all(|s| !s.is_taken) {
            let pieces = strokes.into_iter().flat_map(|s| s.pieces);
            return Ok(Symbol::Drawn(pieces.collect()));
        }
        let islands = painted(&strokes, &mut limits.joining).map_err(|e| e.to_string())?;
        let filled = |corners| Piece {
            geom: Geom::Poly(corners),
            width: 0,
        };
        Ok(Symbol::Drawn(islands.into_iter().map(filled).collect()))
    }

    fn width(
        &mut self,
        read: &features::Features,
        symbol: u32,
        limits: &mut Limits,
        depth: usize,
    ) -> Result<i64, String> {
        let (name, units) = read.symbol(symbol).ok_or("a symbol without a name")?;
        let drawn_with = self.at_depth(name, units, limits, depth + 1);
        let width = drawn_with.line_width();
        width.ok_or_else(|| format!("a line is drawn with `{name}`"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::MemFiles;

    const UM: i64 = 1_000;

    fn mm(name: &str) -> Option<Symbol> {
        standard(name, Units::Mm)
    }

    #[test]
    fn standard_symbols() {
        let size = Pt::new(1_100 * UM, 1_000 * UM);
        assert_eq!(mm("r300.0"), Some(Symbol::Round(300 * UM)));
        assert_eq!(
            standard("r10", Units::Inch),
            Some(Symbol::Round(254_000)),
            "10 mil"
        );
        assert_eq!(mm("rect1100.0x1000.0"), Some(Symbol::Rect(size)));
        assert_eq!(mm("oval1100x1000"), Some(Symbol::Oval(size)));
        assert_eq!(
            mm("rect1100x1000xr250"),
            Some(Symbol::Rounded {
                size,
                radius: 250 * UM,
                corners: [true; 4]
            })
        );
        assert_eq!(
            mm("rect1100x1000xc200x13"),
            Some(Symbol::Chamfered {
                size,
                cut: 200 * UM,
                corners: [true, false, true, false]
            })
        );
        assert_eq!(mm("null10"), Some(Symbol::Nothing));
        assert!(matches!(mm("thr100x80x45x4x10"), Some(Symbol::Drawn(_))));
        assert!(matches!(
            mm("oblong_ths120x80x0x4x10x5xs"),
            Some(Symbol::Drawn(_))
        ));
        for name in [
            "oblong_ths120x80x0x4x10x5xr",
            "donut_s100x80xr5",
            "dshape100x50x20",
        ] {
            assert_eq!(mm(name), Some(Symbol::Unknown), "{name}");
        }
    }

    // A job may call its own symbols anything that is not exactly a standard one
    #[test]
    fn names_of_other_symbols() {
        for name in [
            "rect",
            "r",
            "rabbit2",
            "rect10",
            "r10x20",
            "s5xq3",
            "rect10x20xr5x9",
            "",
            "r-5",
            "é1",
        ] {
            assert_eq!(mm(name), None, "{name}");
        }
    }

    /// The area of the pieces that are polygons, µm²
    fn area(symbol: &Symbol) -> f64 {
        let mut sum = 0.0;
        for piece in symbol.pieces().unwrap() {
            let Geom::Poly(corners) = piece.geom else {
                panic!("{piece:?}");
            };
            let next = corners.iter().cycle().skip(1);
            let twice: i64 = corners
                .iter()
                .zip(next)
                .map(|(a, b)| a.x * b.y - b.x * a.y)
                .sum();
            sum += twice.abs() as f64 / 2e6;
        }
        sum
    }

    #[test]
    fn the_shapes_have_their_area() {
        let circle = std::f64::consts::PI;
        for (name, wanted) in [
            ("rect200x100", 20_000.0),
            ("rect200x100xc20", 20_000.0 - 800.0),
            ("rect200x100xc20x1", 20_000.0 - 200.0),
            ("rect200x100xr20", 20_000.0 - 1_600.0 + circle * 400.0),
            ("di200x100", 10_000.0),
            ("oct200x100x20", 20_000.0 - 800.0),
            ("hex_l200x100x50", 15_000.0),
            ("hex_s100x200x50", 15_000.0),
            ("tri200x100", 10_000.0),
            ("el200x100", circle * 5_000.0),
            ("donut_s200x100", 30_000.0),
            ("donut_rc200x100x20", 20_000.0 - 160.0 * 60.0),
        ] {
            let got = area(&mm(name).unwrap());
            assert!(
                (got - wanted).abs() < wanted * 0.01,
                "{name}: {got} {wanted}"
            );
        }
    }

    // The first corner is the top right one, and y is down here
    #[test]
    fn the_first_corner_and_its_mirror() {
        let cut = mm("rect200x100xc20x1").unwrap();
        let corner = Pt::new(99 * UM, -49 * UM);
        let has = |symbol: &Symbol, p: Pt| symbol.pieces().unwrap()[0].depth_of(p) > 0.0;
        assert!(!has(&cut, corner) && has(&cut, Pt::new(-99 * UM, -49 * UM)));
        let mirrored = cut.mirrored();
        assert!(has(&mirrored, corner) && !has(&mirrored, Pt::new(-99 * UM, -49 * UM)));
    }

    #[test]
    fn a_symbol_of_the_job() {
        let arrow = "UNITS=MM\n$0 r100\n$1 dot\nL 0 0 1 0 0 P 0\nP 1 2 1 P 0 8 90\n";
        let dot = "UNITS=MM\n$0 rect200x100\nP 0 0 0 P 0 0\n";
        let round = "UNITS=MM\nS P 0\nOB 0 0 I\nOS 1 0\nOS 0 1\nOS 0 0\nOE\nSE\n";
        let taken = "UNITS=MM\n$0 rect200x100\n$1 s50\nP 0 0 0 P 0 0\nP 0 0 1 N 0 0\n";
        let files = MemFiles::default()
            .with("symbols/arrow/features", arrow)
            .with("symbols/dot/features", dot)
            .with("symbols/area/features", round)
            .with("symbols/taken/features", taken)
            .with("symbols/own/features", "$0 own\nP 1 0 0 P 0 0\n");
        let job = Job::new(&files, "");
        let mut symbols = Symbols::new(&job, Units::Mm);
        let mut limits = Limits::new();
        let mut get = |name: &str| (*symbols.get(name, Units::Mm, &mut limits)).clone();
        assert_eq!(
            get("DOT"),
            Symbol::Rect(Pt::new(200 * UM, 100 * UM)),
            "one pad stays what it is"
        );
        let Symbol::Drawn(pieces) = get("arrow") else {
            panic!("drawn");
        };
        assert_eq!(pieces.len(), 2);
        // Turned by a quarter, so it is higher than wide, above the origin
        assert!(pieces[1].depth_of(Pt::new(1_000 * UM, -2_090 * UM)) > 0.0);
        assert!(pieces[1].depth_of(Pt::new(1_090 * UM, -2_000 * UM)) < 0.0);
        assert!(matches!(get("area"), Symbol::Drawn(p) if p.len() == 1));
        let taken = get("taken");
        assert!(
            (area(&taken) - 17_500.0).abs() < 1.0,
            "a hole in the middle"
        );
        for name in ["own", "nowhere", "../dot"] {
            assert_eq!(get(name), Symbol::Unknown, "{name}");
        }
        assert!(symbols.unknown.contains_key("nowhere"));
    }
}
