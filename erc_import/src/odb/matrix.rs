//! The matrix of a job: its steps and its layers from the top of the board to the bottom, each with a type. A layer's
//! role comes from its type and its row, never from its name: a mask above all copper is the front one.

use super::text::{Fields, Structured};
use erc_model::layer::kicad;
use erc_model::layout::{Depth, Layer, LayerRole, Side};
use std::fmt;

/// The most layers, and the most steps, a job may have
const LAYERS_MAX: usize = 2_000;
const STEPS_MAX: usize = 1_000;

/// The types of a layer that are read
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Signal,
    PowerGround,
    Mixed,
    Dielectric,
    Mask,
    Paste,
    Silk,
    Drill,
    Rout,
    Component,
    /// Drawings and all else
    Document,
}

impl Kind {
    fn of(word: &str) -> Kind {
        match word.to_ascii_uppercase().as_str() {
            "SIGNAL" => Kind::Signal,
            "POWER_GROUND" => Kind::PowerGround,
            "MIXED" => Kind::Mixed,
            "DIELECTRIC" => Kind::Dielectric,
            "SOLDER_MASK" => Kind::Mask,
            "SOLDER_PASTE" => Kind::Paste,
            "SILK_SCREEN" => Kind::Silk,
            "DRILL" => Kind::Drill,
            "ROUT" => Kind::Rout,
            "COMPONENT" => Kind::Component,
            _ => Kind::Document,
        }
    }

    pub fn is_copper(self) -> bool {
        matches!(self, Kind::Signal | Kind::PowerGround | Kind::Mixed)
    }

    /// The word of the model for the type of a layer
    pub fn word(self) -> &'static str {
        match self {
            Kind::Signal => "signal",
            Kind::PowerGround => "power",
            Kind::Mixed => "mixed",
            _ => "user",
        }
    }
}

/// A layer of the matrix
#[derive(Debug)]
pub(super) struct Row {
    pub number: i64,
    pub kind: Kind,
    /// Part of the board, not a drawing beside it
    pub is_board: bool,
    /// Its features are where there is nothing
    pub is_negative: bool,
    /// The role it has on the board, under the name it is shown by
    pub layer: Layer,
    /// Its name in the matrix
    pub name: String,
    /// The subtype: `BACKDRILL`, `COVERLAY`
    pub subtype: Option<String>,
    /// `CORE`, `PREPREG`
    pub dielectric: Option<String>,
    pub material: Option<String>,
    /// The layers a drill goes from and to, as rows; the outer copper layers where the matrix names none
    pub span: Option<[usize; 2]>,
    span_names: [Option<String>; 2],
}

impl Row {
    pub fn is_named(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }
}

/// Why a matrix gives no board
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MatrixError {
    NoLayers,
    NoCopper,
    TooManyLayers,
    TooManySteps,
}

impl fmt::Display for MatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MatrixError::NoLayers => write!(f, "the matrix lists no layers"),
            MatrixError::NoCopper => write!(f, "the matrix lists no copper layer of the board"),
            MatrixError::TooManyLayers => {
                write!(f, "the matrix lists more than {LAYERS_MAX} layers")
            }
            MatrixError::TooManySteps => write!(f, "the matrix lists more than {STEPS_MAX} steps"),
        }
    }
}

impl std::error::Error for MatrixError {}

/// The steps and the layers of a job
#[derive(Debug)]
pub(super) struct Matrix {
    pub steps: Vec<String>,
    /// From the top of the board to the bottom
    pub rows: Vec<Row>,
    /// The copper layers, as rows, from the top to the bottom
    pub copper: Vec<usize>,
}

/// The name of a layer as it is shown. KiCad's own names lose their case on the way through a matrix, and get it back
/// where it does not change what the layer is for.
fn shown(name: &str) -> String {
    let inner = |place: &str| {
        let number = place.strip_prefix("in")?;
        number.parse::<u16>().ok().map(|n| format!("In{n}"))
    };
    let lower = name.to_ascii_lowercase();
    let kicad_name = || {
        if lower == "edge.cuts" {
            return Some("Edge.Cuts".to_owned());
        }
        let (place, what) = lower.split_once('.')?;
        let place = match place {
            "f" => "F".to_owned(),
            "b" => "B".to_owned(),
            place => inner(place)?,
        };
        let whats = [
            "Cu",
            "Mask",
            "Paste",
            "SilkS",
            "Silkscreen",
            "CrtYd",
            "Courtyard",
            "Fab",
            "Adhesive",
        ];
        let what = whats.iter().find(|w| w.eq_ignore_ascii_case(what))?;
        Some(format!("{place}.{what}"))
    };
    kicad_name().unwrap_or_else(|| name.to_owned())
}

impl Matrix {
    pub fn parse(text: &str) -> Result<Matrix, MatrixError> {
        let read = Structured::parse(text);
        let steps: Vec<String> = read
            .arrays("STEP")
            .filter_map(|s| s.get("NAME"))
            .map(str::to_owned)
            .collect();
        if steps.len() > STEPS_MAX {
            return Err(MatrixError::TooManySteps);
        }
        let mut rows: Vec<Row> = read.arrays("LAYER").filter_map(row).collect();
        if rows.is_empty() {
            return Err(MatrixError::NoLayers);
        }
        if rows.len() > LAYERS_MAX {
            return Err(MatrixError::TooManyLayers);
        }
        rows.sort_by_key(|r| r.number);
        let copper: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.is_board && r.kind.is_copper())
            .map(|(i, _)| i)
            .collect();
        let (Some(first), Some(last)) = (copper.first().copied(), copper.last().copied()) else {
            return Err(MatrixError::NoCopper);
        };
        for (nth, i) in copper.iter().enumerate() {
            // A matrix has fewer layers than a depth can count
            if let Some(depth) = Depth::nth(nth, copper.len()) {
                rows[*i].layer.role = LayerRole::Copper(depth);
            }
        }
        for (i, row) in rows.iter_mut().enumerate() {
            let side = match i {
                i if i < first => Some(Side::Front),
                i if i > last => Some(Side::Back),
                // A mask inside the stack is that of a flexible part
                _ => None,
            };
            match (row.kind, side) {
                (Kind::Mask, Some(side)) if row.is_board => row.layer.role = LayerRole::Mask(side),
                (Kind::Paste, Some(side)) if row.is_board => {
                    row.layer.role = LayerRole::Paste(side);
                }
                (Kind::Silk, Some(side)) if row.is_board => row.layer.role = LayerRole::Silk(side),
                // A drawing says by its name alone what it shows, and only KiCad's names are known
                (Kind::Document, _) => {
                    let role = kicad::role(&row.layer.name);
                    if role.depth().is_none() {
                        row.layer.role = role;
                    }
                }
                _ => {}
            }
        }
        let find = |name: &Option<String>, outer: usize| match name {
            None => Some(outer),
            Some(name) => rows.iter().position(|r| r.is_named(name)),
        };
        let spans: Vec<Option<[usize; 2]>> = rows
            .iter()
            .map(|r| {
                Some([
                    find(&r.span_names[0], first)?,
                    find(&r.span_names[1], last)?,
                ])
            })
            // From mask to mask is from the first copper layer to the last one
            .map(|span| {
                span.map(|[a, b]| [a.min(b).clamp(first, last), a.max(b).clamp(first, last)])
            })
            .collect();
        for (row, span) in rows.iter_mut().zip(spans) {
            row.span = span;
        }
        Ok(Matrix {
            steps,
            rows,
            copper,
        })
    }

    /// The side of a component layer: by the end of its name, which the format fixes, else by its row
    pub fn component_side(&self, row: usize) -> Side {
        let name = self.rows[row].name.to_ascii_lowercase();
        let is_below = self.copper.last().is_some_and(|last| row > *last);
        if name.ends_with("_bot") || (is_below && !name.ends_with("_top")) {
            Side::Back
        } else {
            Side::Front
        }
    }
}

fn row(fields: &Fields) -> Option<Row> {
    let name = fields.get("NAME")?;
    let own = |field: &str| fields.get(field).map(str::to_owned);
    Some(Row {
        number: fields.get("ROW")?.parse().ok()?,
        kind: Kind::of(fields.get("TYPE").unwrap_or_default()),
        is_board: fields
            .get("CONTEXT")
            .is_some_and(|c| c.eq_ignore_ascii_case("BOARD")),
        is_negative: fields
            .get("POLARITY")
            .is_some_and(|p| p.eq_ignore_ascii_case("NEGATIVE")),
        layer: Layer::new(&shown(name), LayerRole::Other),
        name: name.to_owned(),
        subtype: own("ADD_TYPE"),
        dielectric: own("DIELECTRIC_TYPE"),
        material: own("DIELECTRIC_NAME"),
        span: None,
        span_names: [own("START_NAME"), own("END_NAME")],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(row: usize, kind: &str, name: &str, more: &str) -> String {
        format!("LAYER {{\n ROW={row}\n CONTEXT=BOARD\n TYPE={kind}\n NAME={name}\n{more}}}\n")
    }

    /// The rows out of order, as the format allows
    fn six_layers() -> String {
        [
            "STEP {\n COL=1\n NAME=PCB\n}\n".to_owned(),
            layer(1, "COMPONENT", "COMP_+_TOP", ""),
            layer(2, "SILK_SCREEN", "SST", ""),
            layer(3, "SOLDER_MASK", "SMT", ""),
            layer(6, "POWER_GROUND", "GND", " POLARITY=NEGATIVE\n"),
            layer(4, "SIGNAL", "TOP", ""),
            layer(5, "DIELECTRIC", "D1", " DIELECTRIC_TYPE=CORE\n"),
            layer(8, "SIGNAL", "BOTTOM", ""),
            layer(7, "MIXED", "SIG3", ""),
            layer(9, "SOLDER_MASK", "SMB", ""),
            layer(10, "COMPONENT", "COMP_+_BOT", ""),
            layer(11, "DRILL", "D_1_3", " START_NAME=top\n END_NAME=SIG3\n"),
            layer(12, "DRILL", "D_1_4", " START_NAME=\n END_NAME=\n"),
            layer(13, "DRILL", "D_LOST", " START_NAME=nowhere\n"),
        ]
        .concat()
    }

    #[test]
    fn roles_by_type_and_row() {
        let matrix = Matrix::parse(&six_layers()).unwrap();
        assert_eq!(matrix.steps, ["PCB"]);
        let role = |name: &str| {
            let row = matrix.rows.iter().find(|r| r.is_named(name));
            row.unwrap().layer.role.dumped()
        };
        let wanted = [
            ("SST", "silk:front"),
            ("SMT", "mask:front"),
            ("TOP", "copper:front"),
            ("GND", "copper:1"),
            ("SIG3", "copper:2"),
            ("BOTTOM", "copper:back"),
            ("SMB", "mask:back"),
            ("D1", "other"),
        ];
        for (name, wanted) in wanted {
            assert_eq!(role(name), wanted, "{name}");
        }
        let negative: Vec<&str> = matrix
            .rows
            .iter()
            .filter(|r| r.is_negative)
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(negative, ["GND"]);
    }

    #[test]
    fn what_a_drill_goes_through() {
        let matrix = Matrix::parse(&six_layers()).unwrap();
        let span = |name: &str| {
            let row = matrix.rows.iter().find(|r| r.is_named(name)).unwrap();
            row.span.map(|s| s.map(|i| matrix.rows[i].name.as_str()))
        };
        assert_eq!(span("D_1_3"), Some(["TOP", "SIG3"]));
        assert_eq!(span("D_1_4"), Some(["TOP", "BOTTOM"]));
        assert_eq!(span("D_LOST"), None);
    }

    #[test]
    fn the_sides_of_the_parts() {
        let matrix = Matrix::parse(&six_layers()).unwrap();
        let sides: Vec<Side> = (0..matrix.rows.len())
            .filter(|i| matrix.rows[*i].kind == Kind::Component)
            .map(|i| matrix.component_side(i))
            .collect();
        assert_eq!(sides, [Side::Front, Side::Back]);
    }

    #[test]
    fn kicad_names_get_their_case_back() {
        for (name, wanted) in [
            ("F.CU", "F.Cu"),
            ("in12.cu", "In12.Cu"),
            ("B.SILKSCREEN", "B.Silkscreen"),
            ("EDGE.CUTS", "Edge.Cuts"),
            ("SIGNAL_2", "SIGNAL_2"),
            ("X.CU", "X.CU"),
        ] {
            assert_eq!(shown(name), wanted);
        }
    }

    #[test]
    fn a_matrix_without_a_board() {
        assert_eq!(Matrix::parse("").unwrap_err(), MatrixError::NoLayers);
        let mask = layer(1, "SOLDER_MASK", "SMT", "");
        assert_eq!(Matrix::parse(&mask).unwrap_err(), MatrixError::NoCopper);
    }
}
