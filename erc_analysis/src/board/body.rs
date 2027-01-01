//! The body of a part where the board file draws none: a placement file states a position and a package name. The size
//! comes from the part data or from the name, and with it a distance counts from the body and not from the middle.
//!
//! How a library turns a package at rotation 0 is not stated by its name, so nothing here depends on it. Two bodies
//! give bounds instead: they are at most [`gap_most`] apart whatever their rotation, and a point is at least
//! [`Body::clear_of`] from the nearest land.

use super::{NM_PER_MM, distance};
use crate::package::CaseSize;
use erc_model::Provenance;
use erc_model::layout::{BoardData, Footprint, Layout, Pt};
use erc_model::part_data::Figure;

/// How far the lands of a package without leads reach past its body, mm: 0.55 mm is the largest toe of a land in
/// IPC-7351B, density level A
const TOE_MM: f64 = 0.55;

/// How far the lands of a package with gull-wing leads reach past its body, mm: half of what the lead span of
/// JEDEC MS-013 (10.65 mm) has over its body (7.4 mm), the widest of these families, and the toe
const GULL_WING_MM: f64 = (10.65 - 7.4) / 2.0 + TOE_MM;

/// Families without leads, by the end of their name; libraries place them by their middle
const LEADLESS: &[&str] = &[
    "QFN", "DFN", "SON", "BGA", "LGA", "CSP", "LCC", "LFCSP", "MLF", "WLP",
];

/// Families with gull-wing leads on two or four sides, by the end of their name; placed by their middle too
const GULL_WINGS: &[&str] = &["SOIC", "SOP", "QFP", "SO"];

/// Families whose names have a number of their own, with leads on two sides
const NUMBERED_GULL_WINGS: &[&str] = &["SOT-23", "SOT-323", "SOT-363", "SC-70", "TSOT-23"];

/// The first words of the names of other surface-mount parts that stand by their middle
const MIDDLED: &[&str] = &["Crystal_SMD_", "Oscillator_SMD_"];

/// Chip parts in the names of IPC-7351: `RESC1005X40N` is 1.0 by 0.5 mm
const IPC_CHIPS: &[&str] = &["RESC", "CAPC", "INDC", "LEDC", "DIOC", "FUSC", "BEADC"];

/// Packages without leads in the names of IPC-7351: `QFN50P500X500X80-33N`
const IPC_LEADLESS: &[&str] = &["QFN", "PQFN", "SON", "DFN"];

/// The lowest and the highest length of one side of a body, mm
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub least_mm: f64,
    pub most_mm: f64,
}

impl Extent {
    fn nominal(mm: f64) -> Extent {
        Extent {
            least_mm: mm,
            most_mm: mm,
        }
    }

    /// Of a figure in metres. A datasheet that states only the one limit leaves the other open.
    fn of_figure(figure: &Figure) -> Extent {
        const MM_PER_M: f64 = 1e3;
        Extent {
            least_mm: figure.min.or(figure.typ).unwrap_or(0.0) * MM_PER_M,
            most_mm: figure.max.or(figure.typ).unwrap_or(f64::INFINITY) * MM_PER_M,
        }
    }
}

/// How the lands of a package lie around its body
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lands {
    /// Under it and up to a toe past it
    Leadless,
    GullWing,
}

/// The sides of a body, without its leads, and where they are stated
#[derive(Clone, Debug, PartialEq)]
pub struct BodySize {
    pub sides: [Extent; 2],
    pub source: Provenance,
}

/// `3.9 x 4.9 mm`, as a finding writes it
impl std::fmt::Display for BodySize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let side = |e: &Extent| match (e.least_mm > 0.0, e.most_mm.is_finite()) {
            (true, true) if e.least_mm == e.most_mm => e.least_mm.to_string(),
            (true, true) => format!("{} to {}", e.least_mm, e.most_mm),
            (true, false) => format!("{} or more", e.least_mm),
            (false, _) => format!("up to {}", e.most_mm),
        };
        write!(f, "{} x {} mm", side(&self.sides[0]), side(&self.sides[1]))
    }
}

/// A part's body on the board
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    /// Its middle
    pub at: Pt,
    pub size: BodySize,
    lands: Lands,
}

/// What a package name says of the body
#[derive(Clone, Copy, Debug, PartialEq)]
struct Named {
    lands: Lands,
    /// In mm; `None` for a name that states the family alone (`SOT-23-5`)
    sides: Option<[f64; 2]>,
}

/// `3.9x4.9mm`, or `2.5x2.5x0.8mm` with the height
fn sides_of_word(word: &str) -> Option<[f64; 2]> {
    let mut sides = word.strip_suffix("mm")?.split('x');
    let (a, b) = (sides.next()?.parse().ok()?, sides.next()?.parse().ok()?);
    let height = sides.next().map(str::parse::<f64>);
    (sides.next().is_none() && !matches!(height, Some(Err(_)))).then_some([a, b])
}

/// A number of digits only, in parts of a millimetre
fn digits(text: &str, per_mm: f64) -> Option<f64> {
    let plain = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let number: f64 = text.parse().ok().filter(|_| plain)?;
    Some(number / per_mm)
}

/// A length of a package in the names of IPC-7351
fn hundredths(text: &str) -> Option<f64> {
    digits(text, 100.0)
}

/// The two lengths of `500X500X80`
fn ipc_sides(text: &str) -> Option<[f64; 2]> {
    let mut lengths = text.split('X');
    Some([hundredths(lengths.next()?)?, hundredths(lengths.next()?)?])
}

/// A name in the convention of IPC-7351. Its names of packages with leads give the lead span and not the body, so they
/// are left out.
fn ipc(name: &str) -> Option<[f64; 2]> {
    let of = |families: &[&str]| families.iter().find_map(|f| name.strip_prefix(f));
    if let Some(rest) = of(IPC_CHIPS) {
        let (code, _) = rest.split_once('X')?;
        let (length, width) = code.split_at_checked(2).filter(|(_, w)| w.len() == 2)?;
        return Some([digits(length, 10.0)?, digits(width, 10.0)?]);
    }
    if let Some(rest) = name.strip_prefix("BGA") {
        return ipc_sides(rest.split_once('_')?.1);
    }
    let (pitch, rest) = of(IPC_LEADLESS)?.split_once('P')?;
    hundredths(pitch)?;
    ipc_sides(rest.split('-').next()?)
}

/// The lands of a family, by a word of a name: `QFN-24-1EP`, `SOT-23-5`
fn family(word: &str) -> Option<Lands> {
    let mut numbered = NUMBERED_GULL_WINGS
        .iter()
        .filter_map(|f| word.strip_prefix(f));
    if numbered.any(|rest| rest.is_empty() || rest.starts_with('-')) {
        return Some(Lands::GullWing);
    }
    let family = word.split('-').next()?;
    let ends = |list: &[&str]| list.iter().any(|f| family.ends_with(f));
    if ends(LEADLESS) {
        Some(Lands::Leadless)
    } else if ends(GULL_WINGS) {
        Some(Lands::GullWing)
    } else {
        None
    }
}

/// The case size of a chip part: `R_0402_1005Metric`, `C0402`
fn chip(name: &str) -> Option<CaseSize> {
    // The metric name is without doubt, a bare code is the imperial one
    let words = || name.split(['_', ' ']);
    let metric = words().filter(|w| w.ends_with("Metric"));
    let bare = words().map(|w| w.strip_prefix(['R', 'C', 'L']).unwrap_or(w));
    metric.chain(bare).find_map(CaseSize::parse)
}

fn named(footprint: &str) -> Option<Named> {
    let name = footprint.rsplit(':').next()?.trim();
    let leadless = |sides| Named {
        lands: Lands::Leadless,
        sides: Some(sides),
    };
    if let Some(size) = chip(name) {
        return Some(leadless([size.length_mm(), size.width_mm()]));
    }
    if let Some(sides) = ipc(name) {
        return Some(leadless(sides));
    }
    let middled = MIDDLED.iter().any(|m| name.starts_with(m));
    let lands = name
        .split('_')
        .find_map(family)
        .or(middled.then_some(Lands::Leadless))?;
    Some(Named {
        lands,
        sides: name.split('_').find_map(sides_of_word),
    })
}

impl Body {
    /// The body of a footprint: its size from the figures `body_length` and `body_width` of the part data, else from the
    /// package name. `None` where neither states it, and for a package whose middle is not known: a library may place
    /// a connector by its pin 1.
    pub fn of(layout: &Layout, f: &Footprint, data: Option<[&Figure; 2]>) -> Option<Body> {
        let named = named(&f.lib_id)?;
        let size = match data {
            Some(figures) => BodySize {
                sides: figures.map(Extent::of_figure),
                source: Provenance::Datasheet {
                    doc: figures[0].doc.clone(),
                },
            },
            None => BodySize {
                sides: named.sides?.map(Extent::nominal),
                source: file_source(layout),
            },
        };
        Some(Body {
            at: f.at,
            size,
            lands: named.lands,
        })
    }

    /// The radius of a circle around its middle that the body fills whatever its rotation, nm
    pub fn inner(&self) -> f64 {
        let [a, b] = self.size.sides;
        a.least_mm.min(b.least_mm) / 2.0 * NM_PER_MM
    }

    /// The radius of a circle around its middle that holds the body and its lands whatever its rotation, nm
    pub fn outer(&self) -> f64 {
        let past = match self.lands {
            Lands::Leadless => TOE_MM,
            Lands::GullWing => GULL_WING_MM,
        };
        let [a, b] = self.size.sides.map(|e| e.most_mm / 2.0 + past);
        a.hypot(b) * NM_PER_MM
    }

    /// The least distance from a point to the nearest land or edge of the body, nm
    pub fn clear_of(&self, at: Pt) -> f64 {
        (distance(self.at, at) - self.outer()).max(0.0)
    }
}

/// The most that two bodies are apart, whatever their rotation, nm
pub fn gap_most(a: &Body, b: &Body) -> f64 {
    (distance(a.at, b.at) - a.inner() - b.inner()).max(0.0)
}

/// The file of a layout as the source of a fact: a board, or a placement file where it states no pads
pub fn file_source(layout: &Layout) -> Provenance {
    let file = layout.file.clone();
    if layout.states.has(BoardData::Pads) {
        Provenance::Board { file }
    } else {
        Provenance::Placement { file }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(name: &str) -> Option<[f64; 2]> {
        named(name)?.sides
    }

    fn placed(name: &str, x: f64, data: Option<[&Figure; 2]>) -> Option<Body> {
        let layout = Layout {
            file: "pos.csv".into(),
            ..Layout::default()
        };
        let f = Footprint {
            reference: "U1".into(),
            lib_id: name.into(),
            at: Pt::new((x * NM_PER_MM) as i64, 0),
            ..footprint()
        };
        Body::of(&layout, &f, data)
    }

    fn footprint() -> Footprint {
        Footprint {
            reference: String::new(),
            part: None,
            schematic_path: None,
            lib_id: String::new(),
            value: String::new(),
            side: erc_model::layout::Side::Front,
            at: Pt::new(0, 0),
            rotation: 0.0,
            attrs: Default::default(),
            fields: Vec::new(),
            pads: Vec::new(),
            graphics: Vec::new(),
            texts: Vec::new(),
            net_tie_pad_groups: Vec::new(),
            models: Vec::new(),
            settings: Default::default(),
            zones: Vec::new(),
        }
    }

    #[test]
    fn sizes_by_name() {
        for (name, size) in [
            ("Resistor_SMD:R_0402_1005Metric", [1.0, 0.5]),
            ("R_01005_0402Metric", [0.4, 0.2]),
            ("C0603", [1.6, 0.8]),
            ("RESC1005X40N", [1.0, 0.5]),
            ("QFN50P500X400X80-33N", [5.0, 4.0]),
            ("BGA256C80P16X16_1400X1400X140", [14.0, 14.0]),
            ("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm", [3.9, 4.9]),
            ("QFN-24-1EP_4x4mm_P0.5mm_EP2.6x2.6mm", [4.0, 4.0]),
            ("Bosch_LGA-8_2.5x2.5x0.8mm_P0.65mm", [2.5, 2.5]),
            ("Crystal_SMD_3225-4Pin_3.2x2.5mm", [3.2, 2.5]),
        ] {
            assert_eq!(sides(name), Some(size), "{name}");
        }
    }

    /// A lead span, a diameter with a height, a row of pins, a part placed by its pin 1, a family alone
    #[test]
    fn names_that_state_no_body() {
        for name in [
            "SOIC127P600X175-8N",
            "CP_Elec_6.3x5.4",
            "PinHeader_1x04_P2.54mm_Vertical",
            "DIP-8_W7.62mm",
            "TerminalBlock_2_10x8mm",
            "QFN-16",
            "SOT-23-5",
            "",
        ] {
            assert_eq!(sides(name), None, "{name}");
        }
        assert!(placed("QFN-16", 0.0, None).is_none());
    }

    #[test]
    fn part_data_comes_first() {
        let figure = |min: Option<f64>, max: Option<f64>| Figure {
            min,
            typ: None,
            max,
            doc: "DS section 7".into(),
        };
        let (length, width) = (
            figure(Some(2.8e-3), Some(3.0e-3)),
            figure(None, Some(1.75e-3)),
        );
        let body = placed("SOT-23-5", 0.0, Some([&length, &width])).unwrap();
        // Only the highest width is known, so the body surely fills nothing but its middle
        assert_eq!(body.inner(), 0.0);
        assert_eq!(body.size.to_string(), "2.8 to 3 x up to 1.75 mm");
        assert!(
            matches!(&body.size.source, Provenance::Datasheet { doc } if doc == "DS section 7")
        );
        // A connector with a known size still has no known middle
        assert!(placed("Conn_01x04", 0.0, Some([&length, &width])).is_none());
    }

    #[test]
    fn bounds_of_a_distance() {
        let a = placed("R_0402_1005Metric", 0.0, None).unwrap();
        let b = placed("R_0402_1005Metric", 0.8, None).unwrap();
        // 0.8 mm between the middles, 0.25 mm of each body
        assert!((gap_most(&a, &b) - 0.3 * NM_PER_MM).abs() < 1.0);
        assert_eq!(a.size.to_string(), "1 x 0.5 mm");
        assert!(matches!(&a.size.source, Provenance::Placement { file } if file == "pos.csv"));
        // The corner of the lands: 0.5 + 0.55 by 0.25 + 0.55 mm
        let clear = a.clear_of(Pt::new(5_000_000, 0));
        assert!((clear - (5.0 - 1.05_f64.hypot(0.8)) * NM_PER_MM).abs() < 1.0);
        assert_eq!(a.clear_of(Pt::new(100_000, 0)), 0.0);
    }
}
