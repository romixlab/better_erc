//! The board layout: footprints with their pads, courtyards, silk and fab graphics, tracks, vias, zones, the
//! board outline and the stackup. Coordinates are integer nanometres (KiCad's internal unit), so geometry
//! compares exactly and the dump is deterministic. The whole layout comes from one board file, named in
//! [`Layout::file`]; attributes another source can contradict (a footprint's fields) are facts. Items name their
//! [`Layer`] with its role, so nothing that reads a layout knows how the tool behind it names layers, and
//! [`Layout::states`] says what the file holds at all.

use crate::design::{Field, NetId, PartId};
use crate::layer::{self, kicad};
pub use crate::layer::{Covers, Depth, Layer, LayerKind, LayerRole, LayerSet, Side};
pub use crate::stated::{BoardData, Stated};
use serde::{Deserialize, Serialize};
use std::fmt;

pub use draw_check::Pt;

/// A point from millimetres as KiCad files write them, rounded to the nanometre
pub fn pt_mm(x: f64, y: f64) -> Pt {
    Pt::new(mm_to_nm(x), mm_to_nm(y))
}

/// A point in nanometres that prints as `10.16,-2.54` in millimetres
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MmPt(pub Pt);

impl fmt::Display for MmPt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{},{}", Nm(self.0.x), Nm(self.0.y))
    }
}

/// Millimetres to nanometres, rounded
pub fn mm_to_nm(mm: f64) -> i64 {
    (mm * 1e6).round() as i64
}

/// A length in nanometres that prints as millimetres without trailing zeros (`2540000` as `2.54`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nm(pub i64);

impl fmt::Display for Nm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let a = self.0.unsigned_abs();
        let int = a / 1_000_000;
        let frac = a % 1_000_000;
        if frac == 0 {
            write!(f, "{sign}{int}")
        } else {
            let s = format!("{frac:06}");
            write!(f, "{sign}{int}.{}", s.trim_end_matches('0'))
        }
    }
}

impl Nm {
    /// Parses `2.54`, `-0.1`, `3` (millimetres) exactly, without going through a float
    pub fn parse(text: &str) -> Option<i64> {
        let (neg, t) = match text.strip_prefix('-') {
            Some(t) => (true, t),
            None => (false, text),
        };
        let (int, frac) = t.split_once('.').unwrap_or((t, ""));
        if int.is_empty() && frac.is_empty() || frac.len() > 6 {
            return None;
        }
        if !int.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let int: i64 = if int.is_empty() { 0 } else { int.parse().ok()? };
        let frac: i64 = format!("{frac:0<6}").parse().ok()?;
        let v = int.checked_mul(1_000_000)?.checked_add(frac)?;
        Some(if neg { -v } else { v })
    }
}

macro_rules! id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(pub u32);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }

            pub fn from_index(i: usize) -> Self {
                Self(i as u32)
            }
        }
    };
}

id!(
    /// A footprint on the board
    FootprintId
);
id!(
    /// A pad of a footprint
    PadId
);

/// A drawn shape on one layer
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub layer: Layer,
    pub geom: Geom,
    /// Stroke width; 0 for none
    pub width: i64,
    pub filled: bool,
}

/// Geometry of a shape
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Geom {
    Line(Pt, Pt),
    Rect(Pt, Pt),
    Circle {
        center: Pt,
        radius: i64,
    },
    Arc {
        start: Pt,
        mid: Pt,
        end: Pt,
    },
    Poly(Vec<Pt>),
    /// A Bézier curve by its four control points
    Bezier([Pt; 4]),
}

/// A board layer from the layer table
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerDef {
    /// The source's number of the layer (KiCad's changed between KiCad 8 and 9; kept as the file writes it)
    pub ordinal: i32,
    /// What it is for, and the name its items use
    pub layer: Layer,
    /// `signal`, `power`, `mixed`, `jumper`, `user`
    pub kind: String,
    /// User-given name, when set
    pub user_name: Option<String>,
}

/// One layer of the stackup (copper, dielectric, mask, silk, paste)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StackupLayer {
    pub name: String,
    /// `copper`, `core`, `prepreg`, `Top Solder Mask`, ...
    pub kind: String,
    /// What it is, whatever the source calls it
    pub role: StackupRole,
    pub thickness: Option<i64>,
    pub material: Option<String>,
    pub epsilon_r: Option<f64>,
}

/// What a layer of the stackup is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackupRole {
    /// Copper, mask, silk or paste
    Layer(LayerRole),
    /// Core or prepreg
    Dielectric,
}

impl StackupRole {
    /// How deep a copper layer of the stackup lies
    pub fn depth(self) -> Option<Depth> {
        match self {
            StackupRole::Layer(role) => role.depth(),
            StackupRole::Dielectric => None,
        }
    }
}

/// The footprint attributes KiCad writes in `(attr ...)` and as flags
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FootprintAttrs {
    /// `smd`, `through_hole`, or none
    pub mount: Option<String>,
    pub board_only: bool,
    pub exclude_from_pos_files: bool,
    pub exclude_from_bom: bool,
    pub allow_missing_courtyard: bool,
    pub dnp: bool,
    pub allow_soldermask_bridges: bool,
    /// The empty property `dnp` that KiCad 7 wrote in place of the attribute. KiCad's placement file does not go by it.
    #[serde(default)]
    pub dnp_property: bool,
}

/// Three numbers of a model entry: millimetres (`offset`), degrees (`rotate`) or a dimensionless factor (`scale`)
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Xyz {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Xyz {
    pub const fn new(x: f64, y: f64, z: f64) -> Xyz {
        Xyz { x, y, z }
    }
}

/// A footprint's `(model ...)` entry: its 3D shape file and how it sits against the footprint's own frame
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelEntry {
    /// As the file writes it, `${VAR}` references included
    pub path: String,
    /// Millimetres
    pub offset: Xyz,
    /// Dimensionless; `(1, 1, 1)` is no scaling
    pub scale: Xyz,
    /// Degrees, applied in KiCad's order: X, then Y, then Z
    pub rotate: Xyz,
    /// Left out of rendering and export
    pub hide: bool,
    /// `1.0` is opaque
    pub opacity: f64,
}

impl Default for ModelEntry {
    fn default() -> ModelEntry {
        ModelEntry {
            path: String::new(),
            offset: Xyz::default(),
            scale: Xyz::new(1.0, 1.0, 1.0),
            rotate: Xyz::default(),
            hide: false,
            opacity: 1.0,
        }
    }
}

/// A footprint placed on the board
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Footprint {
    pub reference: String,
    /// The schematic part this footprint belongs to, when the board belongs to a schematic: by
    /// [`schematic_path`](Self::schematic_path), else by designator
    pub part: Option<PartId>,
    /// KiCad's link to the schematic symbol: `/sheet-uuid/.../symbol-uuid` (not in the canonical dump)
    #[serde(default)]
    pub schematic_path: Option<String>,
    pub lib_id: String,
    pub value: String,
    pub side: Side,
    pub at: Pt,
    /// Degrees, counter-clockwise
    pub rotation: f64,
    pub attrs: FootprintAttrs,
    /// Fields other than Reference and Value (`Footprint`, `Datasheet`, `Mpn1`, ...)
    pub fields: Vec<Field>,
    pub pads: Vec<PadId>,
    /// Courtyard, silk, fab and other graphics of the footprint, absolute coordinates
    pub graphics: Vec<Shape>,
    /// Texts of the footprint (reference and value included): layer, text, position
    pub texts: Vec<BoardText>,
    /// Pad groups connected inside the footprint (net ties)
    pub net_tie_pad_groups: Vec<Vec<String>>,
    /// 3D model entries
    pub models: Vec<ModelEntry>,
    /// Clearance, mask, paste and thermal settings the footprint sets for all its pads
    #[serde(default)]
    pub settings: FootprintSettings,
    /// Copper zones and rule areas (keepouts) of the footprint, absolute coordinates
    #[serde(default)]
    pub zones: Vec<Zone>,
}

/// Settings a footprint sets for all its pads, unless a pad sets its own
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FootprintSettings {
    pub clearance: Option<i64>,
    pub solder_mask_margin: Option<i64>,
    pub solder_paste_margin: Option<i64>,
    pub solder_paste_ratio: Option<f64>,
    /// Zone connection: 0 none, 1 thermal, 2 solid, 3 through-hole thermal only
    pub zone_connect: Option<i32>,
    pub thermal_width: Option<i64>,
    pub thermal_gap: Option<i64>,
}

/// A text on the board or in a footprint
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardText {
    pub layer: Layer,
    pub text: String,
    pub at: Pt,
    /// Character height
    pub size: i64,
    pub hidden: bool,
    pub mirrored: bool,
    /// The width of its lines, where the source states one
    #[serde(default)]
    pub stroke: Option<i64>,
}

/// A pad of a footprint
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pad {
    pub footprint: FootprintId,
    pub number: String,
    /// `smd`, `thru_hole`, `np_thru_hole`, `connect`
    pub kind: String,
    /// `rect`, `circle`, `oval`, `roundrect`, `trapezoid`, `chamfered_rect`, `custom`
    pub shape: String,
    /// Absolute position
    pub at: Pt,
    /// Absolute rotation, degrees
    pub rotation: f64,
    pub size: Pt,
    /// Drill diameter (x, y for an oval drill)
    pub drill: Option<Pt>,
    pub layers: Vec<LayerSet>,
    /// The board's net name for the pad
    pub net_name: Option<String>,
    /// The schematic net with that name, when the board belongs to a schematic
    pub net: Option<NetId>,
    /// `pad_prop_testpoint`, `pad_prop_fiducial_glob`, `pad_prop_heatsink`, ...
    pub property: Option<String>,
    pub pin_function: Option<String>,
    pub pin_type: Option<String>,
    pub solder_mask_margin: Option<i64>,
    pub solder_paste_margin: Option<i64>,
    pub solder_paste_ratio: Option<f64>,
    /// Zone connection override: 0 none, 1 thermal, 2 solid, 3 through-hole thermal only
    pub zone_connect: Option<i32>,
    /// Extra shapes of a custom pad, relative to the pad
    pub primitives: Vec<Shape>,
    /// Shape parameters, drill offset, clearance and thermal settings
    #[serde(default)]
    pub details: PadDetails,
}

/// The rest of a pad's shape and settings: what a footprint review compares beyond number, size and position
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PadDetails {
    /// Corner radius of a `roundrect` (or rounded `chamfered_rect`) as a ratio of the smaller side
    pub roundrect_rratio: Option<f64>,
    /// Chamfer size of a `chamfered_rect` as a ratio of the smaller side
    pub chamfer_ratio: Option<f64>,
    /// The chamfered corners: `top_left`, `top_right`, `bottom_left`, `bottom_right`
    pub chamfer: Vec<String>,
    /// Size difference of a `trapezoid`'s sides, x and y
    pub rect_delta: Option<Pt>,
    /// Offset of the pad's shape from its drill, relative to the pad
    pub drill_offset: Option<Pt>,
    /// Anchor shape of a `custom` pad (`rect`, `circle`)
    pub anchor: Option<String>,
    /// Clearance shape of a `custom` pad (`outline`, `convexhull`)
    pub custom_clearance: Option<String>,
    pub clearance: Option<i64>,
    pub thermal_bridge_width: Option<i64>,
    pub thermal_gap: Option<i64>,
    /// Degrees
    pub thermal_bridge_angle: Option<f64>,
    /// A KiCad 9+ padstack (shapes per copper layer), as canonical s-expression text without UUIDs
    pub padstack: Option<String>,
    /// From the pad to the die inside the package, nm, as the footprint states it for length matching
    #[serde(default)]
    pub die_length: Option<i64>,
}

/// A track segment or arc
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub layer: Layer,
    pub start: Pt,
    /// The middle point of an arc track
    pub mid: Option<Pt>,
    pub end: Pt,
    pub width: i64,
    pub net_name: Option<String>,
}

/// A via
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Via {
    pub at: Pt,
    pub size: i64,
    pub drill: i64,
    /// The two copper layers it spans
    pub layers: Vec<Layer>,
    /// `through`, `blind`, `micro`
    pub kind: String,
    pub net_name: Option<String>,
    /// How its hole is closed, where the via says so itself
    #[serde(default)]
    pub cover: ViaCover,
}

/// How the hole of a via is closed, each `None` where the source does not say
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViaCover {
    /// Solder mask over the via on the front
    pub tented_front: Option<bool>,
    /// Solder mask over the via on the back
    pub tented_back: Option<bool>,
    /// Plugged with something other than copper, on either side
    pub plugged: Option<bool>,
    /// Filled through
    pub filled: Option<bool>,
    /// Plated over, so that a pad may lie on it
    pub capped: Option<bool>,
}

impl ViaCover {
    /// Each statement with its word in a dump
    pub fn stated(&self) -> [(&'static str, Option<bool>); 5] {
        [
            ("tented-front", self.tented_front),
            ("tented-back", self.tented_back),
            ("plugged", self.plugged),
            ("filled", self.filled),
            ("capped", self.capped),
        ]
    }

    /// The statement a word of [`ViaCover::stated`] names
    pub fn by_name(&mut self, name: &str) -> Option<&mut Option<bool>> {
        Some(match name {
            "tented-front" => &mut self.tented_front,
            "tented-back" => &mut self.tented_back,
            "plugged" => &mut self.plugged,
            "filled" => &mut self.filled,
            "capped" => &mut self.capped,
            _ => return None,
        })
    }

    /// What this leaves open, as `other` says it
    pub fn or(self, other: ViaCover) -> ViaCover {
        ViaCover {
            tented_front: self.tented_front.or(other.tented_front),
            tented_back: self.tented_back.or(other.tented_back),
            plugged: self.plugged.or(other.plugged),
            filled: self.filled.or(other.filled),
            capped: self.capped.or(other.capped),
        }
    }
}

/// A copper zone or a rule area
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub name: Option<String>,
    pub net_name: Option<String>,
    pub layers: Vec<LayerSet>,
    pub outline: Vec<Pt>,
    pub priority: u32,
    /// Pad connection: `thermal` (default), `solid`, `none`, `thru_hole_only`
    pub connect_pads: String,
    pub clearance: Option<i64>,
    pub min_thickness: Option<i64>,
    pub thermal_gap: Option<i64>,
    pub thermal_bridge_width: Option<i64>,
    /// A rule area: the keepouts it sets (`tracks`, `vias`, `pads`, `copperpour`, `footprints`), `not_allowed`
    pub keepout: Vec<(String, String)>,
    /// Whether it was filled; without [`Zone::fills`] no copper was left of it then
    pub filled: bool,
    /// The copper of the fill, one polygon for each island on each layer
    #[serde(default)]
    pub fills: Vec<ZoneFill>,
}

/// One filled polygon of a zone. A hole in it is joined to its outer edge by a slit without width.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ZoneFill {
    pub layer: Layer,
    /// In nm, 32 bits each as in KiCad itself: the fills of a large board have hundreds of thousands of corners
    corners: Vec<[i32; 2]>,
}

impl ZoneFill {
    /// `None` when a corner is farther out than the 2.1 m that 32 bits hold
    pub fn new(layer: Layer, corners: &[Pt]) -> Option<ZoneFill> {
        let narrow = |v: i64| i32::try_from(v).ok();
        let mut kept = Vec::with_capacity(corners.len());
        for p in corners {
            kept.push([narrow(p.x)?, narrow(p.y)?]);
        }
        Some(ZoneFill {
            layer,
            corners: kept,
        })
    }

    pub fn corners(&self) -> impl ExactSizeIterator<Item = Pt> + '_ {
        self.corners
            .iter()
            .map(|[x, y]| Pt::new(i64::from(*x), i64::from(*y)))
    }
}

/// The board as read from a board file, an exchange file or a placement file
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// The board file, relative to the project directory
    pub file: String,
    /// What the file states at all: where a kind of data is missing here, the rest of the layout says nothing on it
    #[serde(default)]
    pub states: Stated,
    /// Board thickness
    pub thickness: Option<i64>,
    pub layers: Vec<LayerDef>,
    pub stackup: Vec<StackupLayer>,
    /// The board's nets: its net table (KiCad 8 and 9), or the nets its items name (KiCad 10 has no table)
    pub net_names: Vec<String>,
    pub footprints: Vec<Footprint>,
    pub pads: Vec<Pad>,
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
    /// How the holes of the vias are closed that do not say it themselves ([`Layout::cover_of`])
    #[serde(default)]
    pub via_cover: ViaCover,
    pub zones: Vec<Zone>,
    /// Board-level graphics: outline, silk, fab, other layers
    pub graphics: Vec<Shape>,
    pub texts: Vec<BoardText>,
    /// Design settings of the board file (`pad_to_mask_clearance`, ...), as text
    pub setup: Vec<(String, String)>,
}

impl Layout {
    pub fn footprint(&self, id: FootprintId) -> &Footprint {
        &self.footprints[id.index()]
    }

    pub fn pad(&self, id: PadId) -> &Pad {
        &self.pads[id.index()]
    }

    /// Board outline shapes and cutouts, those that footprints bring included
    pub fn outline(&self) -> impl Iterator<Item = &Shape> {
        self.graphics
            .iter()
            .chain(self.footprints.iter().flat_map(|f| &f.graphics))
            .filter(|s| s.layer.role == LayerRole::Outline)
    }

    /// How the hole of a via is closed: by its own statement, else by the board's
    pub fn cover_of(&self, via: &Via) -> ViaCover {
        via.cover.or(self.via_cover)
    }

    /// The pads of a footprint
    pub fn pads_of<'l>(&'l self, f: &'l Footprint) -> impl Iterator<Item = &'l Pad> {
        f.pads.iter().map(|id| self.pad(*id))
    }

    /// The zones of the board and those that footprints bring, rule areas included
    pub fn all_zones(&self) -> impl Iterator<Item = &Zone> {
        let brought = self.footprints.iter().flat_map(|f| &f.zones);
        self.zones.iter().chain(brought)
    }

    /// The copper layers from the top of the board to the bottom: those of the layer table and of the zones, the two
    /// outer ones always
    pub fn copper(&self) -> Vec<Layer> {
        let named = self.all_zones().flat_map(|z| &z.layers);
        let of_zones = named.filter_map(|l| match l.covers {
            Covers::One(role) => Some(Layer {
                role,
                name: l.name.clone(),
            }),
            _ => None,
        });
        let mut out: Vec<Layer> = self.layers.iter().map(|l| l.layer.clone()).collect();
        out.extend(of_zones);
        out.extend([Depth::TOP, Depth::BOTTOM].map(|d| kicad::named(LayerRole::Copper(d))));
        out.retain(Layer::is_copper);
        // A stable sort: of one depth the table's name stays
        out.sort_by_key(|l| l.role);
        out.dedup_by_key(|l| l.role);
        out
    }

    /// The layer of this role as the source names it, by the layer table
    pub fn layer(&self, role: LayerRole) -> Option<&Layer> {
        self.layers
            .iter()
            .map(|l| &l.layer)
            .find(|l| l.role == role)
    }
}

impl Pad {
    /// Whether it is on the layer of this role, by itself or under a name for several
    pub fn on(&self, role: LayerRole) -> bool {
        layer::holds(&self.layers, role)
    }

    /// Whether it is on the layer of this kind on the outside of a side
    pub fn on_side(&self, kind: LayerKind, side: Side) -> bool {
        self.on(LayerRole::on(kind, side))
    }

    /// Whether it is on any layer of this kind
    pub fn has(&self, kind: LayerKind) -> bool {
        layer::has(&self.layers, kind)
    }

    /// Whether it has copper: a pad on a copper layer that is not a hole without plating
    pub fn is_copper(&self) -> bool {
        self.kind != "np_thru_hole" && self.has(LayerKind::Copper)
    }
}

impl Via {
    /// Whether it has copper on a layer: one of the two it joins or one between them
    pub fn on(&self, role: LayerRole) -> bool {
        let Some(depth) = role.depth() else {
            return false;
        };
        let ends = || self.layers.iter().filter_map(|l| l.role.depth());
        let (top, bottom) = (ends().min(), ends().max());
        top.zip(bottom)
            .is_some_and(|(t, b)| (t..=b).contains(&depth))
    }
}

impl Zone {
    /// Whether it lists the layer of this role, by itself or under a name for several
    pub fn on(&self, role: LayerRole) -> bool {
        layer::holds(&self.layers, role)
    }

    /// Whether it is a rule area: it pours no copper and keeps things out
    pub fn is_rule_area(&self) -> bool {
        !self.keepout.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nm_round_trip() {
        for (nm, text) in [
            (2_540_000, "2.54"),
            (-100_000, "-0.1"),
            (3_000_000, "3"),
            (1, "0.000001"),
            (0, "0"),
        ] {
            assert_eq!(Nm(nm).to_string(), text);
            assert_eq!(Nm::parse(text), Some(nm));
        }
        assert_eq!(Nm::parse("1.0000001"), None);
        assert_eq!(Nm::parse("x"), None);
        assert_eq!(MmPt(pt_mm(10.16, -2.54)).to_string(), "10.16,-2.54");
    }
}
