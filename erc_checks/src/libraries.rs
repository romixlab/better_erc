//! What stands behind a design's library ids and `(model ...)` entries: the symbols and footprints of the KiCad
//! libraries, and the 3D model files, each held against its footprint. None of it is in the design, all of it is the
//! PC's: a run has it only when [`READ`] asks for it, through whatever implements [`Libraries`].

use crate::ctx::Config;
use crate::meta::Param;
use crate::model3d::Extents;
use erc_model::SymbolDef;
use erc_model::layout::Layout;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Whether the checks look at the KiCad libraries and the 3D model files
pub const READ: Param = Param {
    name: "libraries.read",
    default: 0.0,
    unit: "",
    doc: "whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is \
          installed, and reading the models of a large board takes up to a minute",
    choices: &["no", "yes"],
};

/// How far a model may reach out of the courtyard, mm: past the tolerance its curves are meshed with, and what a
/// gull wing's tip at its maximum takes of the courtyard's margin
pub const OVERHANG_MAX_MM: f64 = 0.1;

/// Whether a length unit of this many millimetres is the millimetre
pub fn in_millimetres(unit_mm: f64) -> bool {
    (unit_mm - 1.0).abs() < 1e-12
}

/// Whether the settings ask for the libraries ([`READ`])
pub fn asked(config: &Config) -> bool {
    // A word setting holds the index of its word
    config.params.get(READ.name).is_some_and(|v| *v > 0.5)
}

/// The libraries and model files a design refers to
pub trait Libraries: fmt::Debug + Send + Sync {
    /// Each library symbol of `lib_ids` (`Lib:Name`) as a schematic embeds it, or why there is none
    fn symbols(&self, lib_ids: &BTreeSet<&str>) -> BTreeMap<String, Result<SymbolDef, LibraryGap>>;

    /// The footprints of `lib_ids` (`Lib:Name`) that are not there, and why
    fn missing_footprints(&self, lib_ids: &BTreeSet<&str>) -> BTreeMap<String, LibraryGap>;

    /// The shown models of each footprint of the board, read and held against it, in the layout's order
    fn models(&self, layout: &Layout) -> Vec<FootprintModels>;
}

/// Why a library id leads nowhere
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LibraryGap {
    /// The id has no `Lib:` part
    NoLibrary,
    /// No symbol or footprint of the library can be had: its nickname, and why (`is in no fp-lib-table`)
    Library { nick: String, why: String },
    /// The library is there and has none of this name
    NotInLibrary,
}

/// The shown 3D models of one footprint
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FootprintModels {
    pub models: Vec<Model>,
    /// The numbers of the copper pads no lead of any model is over; empty as well where a model could not be read
    pub bare_pads: Vec<String>,
    /// The lead in each plated hole where it goes through the board; empty as well where a model could not be read
    pub leads: Vec<PinLead>,
}

/// A lead of a 3D model in a plated hole
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinLead {
    /// Which of the footprint's pads
    pub pad: usize,
    /// The width of the narrowest hole it goes into, of a round hole the circle around its corners: where it is
    /// narrowest within the board and where it is widest
    pub narrow_mm: f64,
    pub wide_mm: f64,
    /// A round lead in a round hole
    pub round: bool,
    /// How far below the face of the board it ends
    pub reach_mm: f64,
}

impl PinLead {
    /// The share of its circle that a round lead fills at least: a square one fills 0.64, one with six sides 0.83
    pub const ROUND_MIN: f64 = 0.88;
}

/// One 3D model of a footprint
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// As the footprint writes it, `${VAR}` included
    pub path: String,
    pub file: ModelFile,
}

/// What a model's path led to
#[derive(Clone, Debug, PartialEq)]
pub enum ModelFile {
    /// The path has a variable nothing sets
    UnknownVariable(String),
    /// No file is there
    NotFound,
    /// The file is there, is named a STEP file and does not read as one, and why
    Unreadable(String),
    /// The file is there and of a format that is not read (VRML): nothing is known of the model
    NotStep,
    /// Read and placed on the footprint
    Placed {
        /// The file's length unit and its size in millimetres
        unit: String,
        unit_mm: f64,
        /// How far the model reaches out of the courtyard, mm; `None` without a courtyard or a mesh
        overhang_mm: Option<f64>,
        /// The box around the model in the footprint's 3D frame; `None` without a mesh
        extents: Option<Extents>,
    },
}
