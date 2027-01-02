//! The features of a layer, a symbol or a profile: pads, lines, arcs, surfaces and texts, in the order they are drawn.
//!
//! The place of a feature in its file is its number, by which `eda/data` puts it on a net. So a feature that cannot be
//! read keeps its place, as [`Drawn::Unread`].

use super::geometry::{self, Arc, JoinError, Ring, Work};
use super::symbols::Turn;
use super::text::{Attributes, Units, number, quoted, split_attributes};
use erc_model::footprint::deg360;
use erc_model::layout::{Pt, Side};
use std::collections::BTreeMap;
use std::ops::Range;

/// The most features of all layers together, and the most corners of all their outlines
const FEATURES_MAX: usize = 6_000_000;
const CORNERS_MAX: usize = 30_000_000;

/// How much more of a job is read: its features and corners, and the work on its surfaces
#[derive(Debug)]
pub(super) struct Limits {
    features: usize,
    corners: usize,
    pub joining: Work,
}

impl Limits {
    pub fn new() -> Limits {
        Limits {
            features: FEATURES_MAX,
            corners: CORNERS_MAX,
            joining: Work::new(),
        }
    }

    /// What a message says when [`Features::is_cut`]
    pub fn told() -> String {
        format!("more than {FEATURES_MAX} features or {CORNERS_MAX} corners of outlines")
    }

    fn take_corners(&mut self, count: usize) -> Option<()> {
        self.corners = self.corners.checked_sub(count)?;
        Some(())
    }
}

/// What a pad is for (`.pad_usage`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Usage {
    Toeprint,
    Via,
    GlobalFiducial,
    LocalFiducial,
    Other,
}

/// What a hole is for (`.drill`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hole {
    Plated,
    NonPlated,
    Via,
}

/// The attributes of a feature that are read
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Marks {
    pub usage: Option<Usage>,
    pub hole: Option<Hole>,
    pub is_teardrop: bool,
    pub is_test_point: bool,
    pub is_laser: bool,
    /// The number of the text that it is a part of, in [`Features::string`]
    pub string: Option<u32>,
    /// The type of via after IPC-4761, 1 to 7, on the front and on the back
    pub protection: [Option<u8>; 2],
}

impl Marks {
    fn of(list: &str, attributes: &Attributes) -> Marks {
        let mut out = Marks::default();
        if list.is_empty() {
            return out;
        }
        for (name, value) in attributes.of(list) {
            let option = || value.and_then(|v| v.parse::<u8>().ok());
            match name {
                ".pad_usage" => {
                    out.usage = option().map(|n| match n {
                        0 => Usage::Toeprint,
                        1 => Usage::Via,
                        2 => Usage::GlobalFiducial,
                        3 => Usage::LocalFiducial,
                        _ => Usage::Other,
                    });
                }
                ".drill" => {
                    out.hole = match option() {
                        Some(0) => Some(Hole::Plated),
                        Some(1) => Some(Hole::NonPlated),
                        Some(2) => Some(Hole::Via),
                        _ => None,
                    };
                }
                ".rout_plated" => out.hole = out.hole.or(Some(Hole::Plated)),
                ".string" => out.string = value.and_then(|v| v.parse().ok()),
                ".tear_drop" => out.is_teardrop = true,
                ".test_point" => out.is_test_point = true,
                ".via_type" => out.is_laser = option() == Some(1),
                ".ipc_via_type_top" | ".ipc_via_type_bottom" => {
                    let side = usize::from(name.ends_with("bottom"));
                    let text = attributes.text(value).and_then(|t| t.parse().ok());
                    out.protection[side] = text.filter(|n| (1..=7).contains(n));
                }
                _ => {}
            }
        }
        out
    }

    pub fn protection(&self, side: Side) -> Option<u8> {
        self.protection[side as usize]
    }
}

/// A text on a layer
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Lettering {
    pub at: Pt,
    pub text: String,
    /// The height of a letter, nm
    pub height: i64,
    pub turn: Turn,
}

#[derive(Clone, Debug)]
pub(super) enum Drawn {
    Line {
        ends: [Pt; 2],
        symbol: u32,
    },
    Arc {
        arc: Arc,
        symbol: u32,
    },
    Pad {
        at: Pt,
        symbol: u32,
        /// How much larger than its symbol, nm
        resize: i64,
        turn: Turn,
    },
    /// Its islands and holes in [`Features::rings`]
    Surface(Range<usize>),
    Text(Box<Lettering>),
    Unread,
}

#[derive(Clone, Debug)]
pub(super) struct Feature {
    pub drawn: Drawn,
    /// It takes away what was drawn before it
    pub is_negative: bool,
    pub marks: Marks,
}

/// The features of one file
#[derive(Debug)]
pub(super) struct Features {
    pub features: Vec<Feature>,
    pub rings: Vec<Ring>,
    symbols: BTreeMap<u32, (String, Units)>,
    attributes: Attributes,
    /// How many features could not be read, and the line of the first one
    pub unread: usize,
    pub first_unread: Option<usize>,
    /// The limits ended it before its end
    pub is_cut: bool,
}

impl Features {
    /// A text that features are parts of, by its number
    pub fn string(&self, number: u32) -> Option<&str> {
        self.attributes.numbered(number)
    }

    /// The name of a symbol by its number, with the units of its sizes
    pub fn symbol(&self, number: u32) -> Option<(&str, Units)> {
        let (name, units) = self.symbols.get(&number)?;
        Some((name, *units))
    }

    /// The numbers and names of the symbols
    pub fn symbols(&self) -> impl Iterator<Item = (u32, &str, Units)> {
        let all = self.symbols.iter();
        all.map(|(number, (name, units))| (*number, name.as_str(), *units))
    }
}

/// The words of a record after its letter
type Words<'t> = std::str::SplitAsciiWhitespace<'t>;

/// The file, in the units it states or else in `units`
pub(super) fn read(text: &str, units: Units, limits: &mut Limits) -> Features {
    let mut out = Features {
        features: Vec::new(),
        rings: Vec::new(),
        symbols: BTreeMap::new(),
        attributes: Attributes::default(),
        unread: 0,
        first_unread: None,
        is_cut: false,
    };
    let mut units = units;
    let mut lines = text.lines().map(str::trim).enumerate();
    while let Some((at, line)) = lines.next() {
        let letter = line.as_bytes().first().copied();
        match letter {
            None => continue,
            Some(b'#' | b'@' | b'&') => {
                out.attributes.take(line);
                continue;
            }
            Some(b'$') => {
                let mut words = line[1..].split_ascii_whitespace();
                let number = words.next().and_then(|n| n.parse().ok());
                if let (Some(number), Some(name)) = (number, words.next()) {
                    let own = words.next().and_then(Units::parse).unwrap_or(units);
                    out.symbols.insert(number, (name.to_owned(), own));
                }
                continue;
            }
            Some(b'U') => {
                let stated = line.strip_prefix("UNITS=").or(line.strip_prefix("U "));
                units = stated.and_then(Units::parse).unwrap_or(units);
                continue;
            }
            Some(b'L' | b'P' | b'A' | b'S' | b'T' | b'B') if line[1..].starts_with(' ') => {}
            // The count of the features, the version, an ID
            Some(_) => continue,
        }
        if limits.features == 0 {
            out.is_cut = true;
            return out;
        }
        limits.features -= 1;
        // A text may have a `;` of its own
        let behind = match letter {
            Some(b'T') => quoted(line).map_or(line, |(_, _, rest)| rest),
            _ => line,
        };
        let (record, list) = split_attributes(behind);
        let mut words = record.get(1..).unwrap_or_default().split_ascii_whitespace();
        let drawn = match letter {
            Some(b'L') => read_line(&mut words, units),
            Some(b'P') => read_pad(&mut words, units),
            Some(b'A') => read_arc(&mut words, units),
            Some(b'T') => read_text(line, units),
            Some(b'S') => {
                let is_negative = words.next() == Some("N");
                let first = out.rings.len();
                let body = lines.by_ref().map(|(_, line)| line);
                match read_rings(body, units, limits, &mut out.rings) {
                    Ok(()) => Some((Drawn::Surface(first..out.rings.len()), is_negative)),
                    Err(is_cut) => {
                        out.rings.truncate(first);
                        out.is_cut |= is_cut;
                        None
                    }
                }
            }
            _ => None,
        };
        if out.is_cut {
            return out;
        }
        if drawn.is_none() {
            out.unread += 1;
            out.first_unread.get_or_insert(at + 1);
        }
        let (drawn, is_negative) = drawn.unwrap_or((Drawn::Unread, false));
        out.features.push(Feature {
            drawn,
            is_negative,
            marks: Marks::of(list, &out.attributes),
        });
    }
    out
}

fn is_negative(words: &mut Words) -> Option<bool> {
    match words.next()? {
        "P" => Some(false),
        "N" => Some(true),
        _ => None,
    }
}

/// `L xs ys xe ye symbol polarity dcode`
fn read_line(words: &mut Words, units: Units) -> Option<(Drawn, bool)> {
    let ends = [
        units.point(words.next()?, words.next()?)?,
        units.point(words.next()?, words.next()?)?,
    ];
    let symbol = words.next()?.parse().ok()?;
    Some((Drawn::Line { ends, symbol }, is_negative(words)?))
}

/// `A xs ys xe ye xc yc symbol polarity dcode clockwise`
fn read_arc(words: &mut Words, units: Units) -> Option<(Drawn, bool)> {
    let start = units.point(words.next()?, words.next()?)?;
    let end = units.point(words.next()?, words.next()?)?;
    let center = units.point(words.next()?, words.next()?)?;
    let symbol = words.next()?.parse().ok()?;
    let is_negative = is_negative(words)?;
    let arc = Arc {
        start,
        end,
        center,
        is_clockwise: is_clockwise(words.nth(1)?)?,
    };
    Some((Drawn::Arc { arc, symbol }, is_negative))
}

fn is_clockwise(word: &str) -> Option<bool> {
    match word {
        "Y" | "y" => Some(true),
        "N" | "n" => Some(false),
        _ => None,
    }
}

/// `P x y symbol polarity dcode orientation`, where the symbol may be `-1 symbol resize`
fn read_pad(words: &mut Words, units: Units) -> Option<(Drawn, bool)> {
    let at = units.point(words.next()?, words.next()?)?;
    let (symbol, resize) = match words.next()? {
        "-1" => (words.next()?, units.size(words.next()?)?),
        symbol => (symbol, 0),
    };
    let symbol = symbol.parse().ok()?;
    let is_negative = is_negative(words)?;
    words.next()?;
    let turn = read_turn(words)?;
    let pad = Drawn::Pad {
        at,
        symbol,
        resize,
        turn,
    };
    Some((pad, is_negative))
}

/// The orientation: 0 to 3 for quarters clockwise, 4 to 7 the same mirrored, `8 angle` and `9 angle` for any angle.
/// The format turns first and mirrors then, the model the other way round, which turns the angle around.
fn read_turn(words: &mut Words) -> Option<Turn> {
    let Some(word) = words.next() else {
        return Some(Turn::default());
    };
    let way: u8 = word.parse().ok()?;
    let (is_mirrored, clockwise) = match way {
        0..=3 => (false, f64::from(way) * 90.0),
        4..=7 => (true, f64::from(way - 4) * 90.0),
        8 | 9 => (way == 9, number(words.next()?)?),
        _ => return None,
    };
    let degrees = deg360(if is_mirrored { clockwise } else { -clockwise });
    Some(Turn {
        degrees,
        is_mirrored,
    })
}

/// `T x y font polarity orientation width height factor 'text' version`; version 7 may leave out the quotes
fn read_text(line: &str, units: Units) -> Option<(Drawn, bool)> {
    let (before, text) = match quoted(line) {
        Some((before, text, _)) => (before, Some(text)),
        None => (split_attributes(line).0, None),
    };
    let mut words = before.get(1..)?.split_ascii_whitespace();
    let at = units.point(words.next()?, words.next()?)?;
    words.next()?;
    let is_negative = is_negative(&mut words)?;
    let turn = read_turn(&mut words)?;
    let height = units.length(words.nth(1)?)?.max(0);
    words.next()?;
    let text = text.or_else(|| words.next())?.to_owned();
    let lettering = Lettering {
        at,
        text,
        height,
        turn,
    };
    Some((Drawn::Text(Box::new(lettering)), is_negative))
}

/// The rings of a surface up to its `SE`. An error says whether it was the limits.
fn read_rings<'t>(
    lines: impl Iterator<Item = &'t str>,
    units: Units,
    limits: &mut Limits,
    rings: &mut Vec<Ring>,
) -> Result<(), bool> {
    let mut open: Option<Ring> = None;
    let mut is_broken = false;
    for line in lines {
        let (record, _) = split_attributes(line);
        let mut words = record.split_ascii_whitespace();
        let Some(word) = words.next() else {
            continue;
        };
        if word == "SE" {
            let is_whole = open.is_none() && !is_broken;
            return if is_whole { Ok(()) } else { Err(false) };
        }
        if word.starts_with('#') {
            continue;
        }
        let read = match word {
            "OB" => read_start(&mut words, units).map(|ring| {
                is_broken |= open.replace(ring).is_some();
                1
            }),
            "OE" => open.take().map(|ring| {
                rings.extend(closed(ring));
                0
            }),
            _ => open
                .as_mut()
                .and_then(|ring| read_edge(word, &mut words, units, ring)),
        };
        match read {
            Some(corners) => limits.take_corners(corners).ok_or(true)?,
            None => is_broken = true,
        }
    }
    Err(false)
}

fn read_start(words: &mut Words, units: Units) -> Option<Ring> {
    let start = units.point(words.next()?, words.next()?)?;
    Some(Ring {
        corners: vec![start],
        arcs: Vec::new(),
        is_hole: match words.next()? {
            "H" => true,
            "I" => false,
            _ => return None,
        },
    })
}

/// Adds `OS x y` or `OC xe ye xc yc clockwise`, and gives the corners it added
fn read_edge(word: &str, words: &mut Words, units: Units, ring: &mut Ring) -> Option<usize> {
    let end = units.point(words.next()?, words.next()?)?;
    let start = *ring.corners.last()?;
    match word {
        // KiCad begins with the corner that is there already
        "OS" if end == start => Some(0),
        "OS" => {
            ring.corners.push(end);
            Some(1)
        }
        "OC" => {
            let arc = Arc {
                start,
                end,
                center: units.point(words.next()?, words.next()?)?,
                is_clockwise: is_clockwise(words.next()?)?,
            };
            let chords = arc.chords();
            let first = ring.corners.len() - 1;
            ring.arcs.push([first, first + chords.len()]);
            ring.corners.extend(&chords);
            Some(chords.len())
        }
        _ => None,
    }
}

/// A ring without its last corner, which is the first one again; `None` for one without an area
fn closed(mut ring: Ring) -> Option<Ring> {
    if ring.corners.len() > 1 && ring.corners.first() == ring.corners.last() {
        ring.corners.pop();
    }
    (ring.corners.len() > 2).then_some(ring)
}

/// The islands of a surface, each with its holes joined to its edge
pub(super) fn islands(rings: &[Ring], work: &mut Work) -> Result<Vec<Vec<Pt>>, JoinError> {
    let mut islands: Vec<(&Ring, Vec<&[Pt]>)> = Vec::new();
    for ring in rings {
        if !ring.is_hole {
            islands.push((ring, Vec::new()));
            continue;
        }
        // An island comes before its holes, and a hole before the islands in it
        let only_one = islands.len() == 1;
        let around = islands
            .iter_mut()
            .rev()
            .find(|(island, _)| only_one || geometry::is_inside(ring.corners[0], &island.corners));
        let (_, holes) = around.ok_or(JoinError::Outside)?;
        holes.push(&ring.corners);
    }
    islands
        .iter()
        .map(|(island, holes)| geometry::joined(&island.corners, holes, work))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Features {
        super::read(text, Units::Inch, &mut Limits::new())
    }

    fn turn_of(orientation: &str) -> Turn {
        let features = read(&format!("P 0 0 0 P 0 {orientation}"));
        match features.features[0].drawn {
            Drawn::Pad { turn, .. } => turn,
            ref other => panic!("{orientation}: {other:?}"),
        }
    }

    /// Both versions of the format state their units in a way of their own, and version 7 may leave them out
    #[test]
    fn units_of_a_file() {
        let at = |text: &str| match read(text).features[0].drawn {
            Drawn::Pad { at, .. } => at,
            ref other => panic!("{other:?}"),
        };
        let inch = Pt::new(25_400_000, -50_800_000);
        assert_eq!(
            at("UNITS=MM\nP 1 2 0 P 0 0"),
            Pt::new(1_000_000, -2_000_000)
        );
        assert_eq!(at("U MM\nP 1 2 0 P 0 0"), Pt::new(1_000_000, -2_000_000));
        assert_eq!(at("UNITS=INCH\nP 1 2 0 P 0 0"), inch);
        assert_eq!(at("P 1 2 0 P 0 0"), inch);
        let symbols = read("UNITS=MM\n$0 r100\n$1 r10 I\n");
        let units: Vec<Units> = symbols.symbols().map(|(_, _, units)| units).collect();
        assert_eq!(units, [Units::Mm, Units::Inch]);
    }

    // A quarter clockwise is 270 degrees counter-clockwise; mirrored after it, a quarter counter-clockwise
    #[test]
    fn orientations() {
        for (orientation, degrees, is_mirrored) in [
            ("0", 0.0, false),
            ("1", 270.0, false),
            ("3", 90.0, false),
            ("5", 90.0, true),
            ("8 30.5", 329.5, false),
            ("9 30.5", 30.5, true),
            ("", 0.0, false),
        ] {
            let turn = Turn {
                degrees,
                is_mirrored,
            };
            assert_eq!(turn_of(orientation), turn, "{orientation}");
        }
        // To the right, a quarter clockwise is down; mirrored after it, still down
        let right = Pt::new(100, 0);
        assert_eq!(turn_of("1").of(right), Pt::new(0, 100));
        assert_eq!(turn_of("5").of(right), Pt::new(0, 100));
        assert_eq!(turn_of("4").of(right), Pt::new(-100, 0));
    }

    #[test]
    fn attributes_and_polarity() {
        let text = "@0 .pad_usage\n@1 .drill\n@2 .ipc_via_type_bottom\n&0 7\nP 0 0 0 P 0 0;0=1,1=2,2=0;ID=3\nL 0 0 1 1 0 N 0\n";
        let features = read(text).features;
        let marks = features[0].marks;
        assert_eq!(
            (marks.usage, marks.hole),
            (Some(Usage::Via), Some(Hole::Via))
        );
        assert_eq!(marks.protection(Side::Back), Some(7));
        assert_eq!(marks.protection(Side::Front), None);
        assert!(!features[0].is_negative && features[1].is_negative);
        assert_eq!(features[1].marks, Marks::default());
    }

    #[test]
    fn a_resized_pad() {
        let features = read("UNITS=MM\nP 0 0 -1 4 50 P 0 0").features;
        assert!(matches!(
            features[0].drawn,
            Drawn::Pad {
                symbol: 4,
                resize: 50_000,
                ..
            }
        ));
    }

    #[test]
    fn a_surface_with_a_hole_and_an_arc() {
        let text = "UNITS=MM\nS P 0;;ID=1\nOB 0 0 I\nOS 0 10\nOS 10 10\nOC 10 0 10 5 Y\nOS 0 0\nOE\nOB 2 2 H\nOS 4 2\nOS 4 4\nOS 2 4\nOS 2 2\nOE\nSE\nP 0 0 0 P 0 0\n";
        let read = read(text);
        assert_eq!((read.features.len(), read.unread), (2, 0));
        assert_eq!(read.rings.len(), 2);
        let island = &read.rings[0];
        assert_eq!(island.arcs.len(), 1);
        let [first, last] = island.arcs[0];
        assert_eq!(island.corners[first], Pt::new(10_000_000, -10_000_000));
        // Clockwise from the top to the bottom goes through the right
        let middle = island.corners[(first + last) / 2];
        assert_eq!(middle, Pt::new(15_000_000, -5_000_000));
        let filled = islands(&read.rings, &mut Work::new()).unwrap();
        assert_eq!(filled.len(), 1);
        assert!(!geometry::is_inside(
            Pt::new(3_000_000, -3_000_000),
            &filled[0]
        ));
        assert!(geometry::is_inside(
            Pt::new(14_000_000, -5_000_000),
            &filled[0]
        ));
    }

    #[test]
    fn islands_in_holes() {
        let square = |from: i64, side: i64, is_hole| Ring {
            corners: [(0, 0), (1, 0), (1, 1), (0, 1)]
                .map(|(x, y)| Pt::new(from + x * side, from + y * side))
                .to_vec(),
            arcs: Vec::new(),
            is_hole,
        };
        let rings = [
            square(0, 100, false),
            square(10, 60, true),
            square(20, 40, false),
            square(80, 10, true),
        ];
        let filled = islands(&rings, &mut Work::new()).unwrap();
        assert_eq!(filled.len(), 2);
        assert!(!geometry::is_inside(Pt::new(85, 85), &filled[0]));
        assert_eq!(filled[1].len(), 4);
    }

    /// A feature that cannot be read keeps its number, or every net behind it would be wrong
    #[test]
    fn broken_features_keep_their_place() {
        let text = "P 1 x 0 P 0 0\nS P 0\nOB 0 0 I\nOS 1 1\nSE\nB 0 0 x\nP 1 1 0 P 0 0\n";
        let read = read(text);
        assert_eq!((read.features.len(), read.unread), (4, 3));
        assert_eq!(read.first_unread, Some(1));
        assert!(matches!(read.features[3].drawn, Drawn::Pad { .. }));
        assert!(read.rings.is_empty());
    }

    #[test]
    fn texts() {
        let text = "UNITS=MM\nT 1 2 standard P 9 90 0.8 1.2 0.5 'it's; here' 1\nT 1 2 standard N 0 1 1 1 $$JOB 1\n";
        let read = read(text);
        let lettering = |i: usize| match &read.features[i].drawn {
            Drawn::Text(t) => t.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(lettering(0).text, "it's; here");
        assert_eq!(lettering(0).height, 1_200_000);
        assert!(lettering(0).turn.is_mirrored);
        assert_eq!(lettering(1).text, "$$JOB");
        assert!(read.features[1].is_negative);
    }

    #[test]
    fn the_limits_end_a_file() {
        let mut limits = Limits::new();
        limits.features = 2;
        let pads = "P 1 1 0 P 0 0\n".repeat(3);
        let read = super::read(&pads, Units::Mm, &mut limits);
        assert!(read.is_cut && read.features.len() == 2);
        let mut limits = Limits::new();
        limits.corners = 3;
        let surface = "S P 0\nOB 0 0 I\nOS 1 0\nOS 1 1\nOS 0 1\nOE\nSE\n";
        assert!(super::read(surface, Units::Mm, &mut limits).is_cut);
    }
}
