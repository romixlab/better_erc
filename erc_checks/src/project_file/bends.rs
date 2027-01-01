//! `[bends.NAME]` and `[stiffeners.NAME]`: where a flex board bends, and where something stiffens it (`LAY-40`). No
//! board file states a bend, so the project does, in the coordinates of the board file.

use super::{ProjectFileError, Reader, kind, toml_key};
use crate::ctx::Config;
use serde::{Deserialize, Serialize};
use toml::Value;

/// The most corners of a stiffener
const CORNERS_MAX: usize = 1_000;

/// The largest angle of a bend, degrees: a flex folded back on itself has 180
const ANGLE_DEG_MAX: f64 = 360.0;

/// The most copper layers a flex has in a bend
const LAYERS_MAX: f64 = 64.0;

/// How often a bend moves
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flexing {
    /// Bent once, when the product is assembled
    Static,
    /// Moves while the product is used
    Dynamic,
}

/// `[bends.NAME]`: a place where the board is bent
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BendDef {
    /// The two ends of the line that the board is bent along, the middle of the bend, millimetres
    pub line_mm: [(f64, f64); 2],
    /// The inside radius, millimetres
    pub radius_mm: f64,
    /// How far it is bent, degrees
    pub angle_deg: f64,
    /// How much of the board the bend takes across its line, millimetres; `None`: what radius and angle give
    pub width_mm: Option<f64>,
    /// The thickness of the board in the bend, with its coverlay, millimetres
    pub thickness_mm: Option<f64>,
    /// How many copper layers the board has in the bend
    pub layers: Option<u32>,
    pub flexing: Option<Flexing>,
    /// The smallest radius the maker of the board allows, as a multiple of the thickness
    pub ratio: Option<f64>,
}

impl BendDef {
    /// How much of the board the bend takes across its line, millimetres: the length of the arc in the middle of the
    /// thickness, or on the inside where the thickness is not stated
    pub fn across_mm(&self) -> f64 {
        let middle = self.radius_mm + self.thickness_mm.unwrap_or(0.0) / 2.0;
        self.width_mm
            .unwrap_or(middle * self.angle_deg.to_radians())
    }
}

/// `[stiffeners.NAME]`: a plate glued to the board
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StiffenerDef {
    /// Its corners in turn, millimetres
    pub outline_mm: Vec<(f64, f64)>,
}

/// Every `[bends.NAME]` table
pub(super) fn read(r: &mut Reader, v: &Value, config: &mut Config) -> Result<(), ProjectFileError> {
    for (name, v) in r.table("bends", v)? {
        let path = format!("bends.{}", toml_key(name));
        let def = read_bend(r, &path, v)?;
        config.bends.insert(name.clone(), def);
    }
    Ok(())
}

/// Every `[stiffeners.NAME]` table
pub(super) fn read_stiffeners(
    r: &mut Reader,
    v: &Value,
    config: &mut Config,
) -> Result<(), ProjectFileError> {
    for (name, v) in r.table("stiffeners", v)? {
        let path = format!("stiffeners.{}", toml_key(name));
        let mut outline = None;
        for (k, v) in r.table(&path, v)? {
            let p = format!("{path}.{k}");
            match k.as_str() {
                "outline" => outline = Some(points(r, &p, v)?),
                _ => r.unknown(&p),
            }
        }
        let outline_mm = outline.ok_or_else(|| r.err(&path, "outline is missing"))?;
        if outline_mm.len() < 3 {
            return Err(r.err(&format!("{path}.outline"), "at least three corners"));
        }
        config
            .stiffeners
            .insert(name.clone(), StiffenerDef { outline_mm });
    }
    Ok(())
}

fn read_bend(r: &mut Reader, path: &str, v: &Value) -> Result<BendDef, ProjectFileError> {
    let (mut line, mut radius, mut angle) = (None, None, None);
    let (mut width_mm, mut thickness_mm, mut ratio) = (None, None, None);
    let (mut layers, mut flexing) = (None, None);
    for (k, v) in r.table(path, v)? {
        let p = format!("{path}.{k}");
        match k.as_str() {
            "line" => match points(r, &p, v)?.as_slice() {
                [a, b] if a != b => line = Some([*a, *b]),
                _ => return Err(r.err(&p, "two different points, [[x, y], [x, y]] in mm")),
            },
            "radius" => radius = Some(above_zero(r, &p, v)?),
            "angle" => {
                let a = above_zero(r, &p, v)?;
                if a > ANGLE_DEG_MAX {
                    return Err(r.err(&p, format!("at most {ANGLE_DEG_MAX} degrees, not {a}")));
                }
                angle = Some(a);
            }
            "width" => width_mm = Some(above_zero(r, &p, v)?),
            "thickness" => thickness_mm = Some(above_zero(r, &p, v)?),
            "ratio" => ratio = Some(above_zero(r, &p, v)?),
            "layers" => {
                let n = r.number(&p, v)?;
                if n.fract() != 0.0 || !(1.0..=LAYERS_MAX).contains(&n) {
                    return Err(r.err(&p, format!("a whole number from 1 to {LAYERS_MAX}")));
                }
                layers = Some(n as u32);
            }
            "flexing" => {
                flexing = Some(match r.string(&p, v)? {
                    "static" => Flexing::Static,
                    "dynamic" => Flexing::Dynamic,
                    o => return Err(r.err(&p, format!("static or dynamic, not {o:?}"))),
                });
            }
            _ => r.unknown(&p),
        }
    }
    let missing = |key: &str| r.err(path, format!("{key} is missing"));
    Ok(BendDef {
        line_mm: line.ok_or_else(|| missing("line"))?,
        radius_mm: radius.ok_or_else(|| missing("radius"))?,
        angle_deg: angle.ok_or_else(|| missing("angle"))?,
        width_mm,
        thickness_mm,
        layers,
        flexing,
        ratio,
    })
}

fn above_zero(r: &Reader, path: &str, v: &Value) -> Result<f64, ProjectFileError> {
    let n = r.number(path, v)?;
    if n > 0.0 {
        Ok(n)
    } else {
        Err(r.err(path, format!("a number above 0, not {n}")))
    }
}

/// `[[x, y], [x, y], ...]` in millimetres
fn points(r: &Reader, path: &str, v: &Value) -> Result<Vec<(f64, f64)>, ProjectFileError> {
    let list = v
        .as_array()
        .ok_or_else(|| r.err(path, format!("a list of [x, y] in mm, not {}", kind(v))))?;
    if list.len() > CORNERS_MAX {
        return Err(r.err(path, format!("at most {CORNERS_MAX} points")));
    }
    list.iter()
        .map(|p| match p.as_array().map(Vec::as_slice) {
            Some([x, y]) => Ok((r.number(path, x)?, r.number(path, y)?)),
            _ => Err(r.err(path, format!("[x, y] in mm, not {}", kind(p)))),
        })
        .collect()
}
