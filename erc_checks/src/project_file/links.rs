//! `[links.NAME]`: a board placed on a breakout's needles by position (NET-13)

use super::{Reader, kind, toml_key};
use crate::ctx::Config;
use crate::needles::{NEEDLES_DEFAULT, Origin, PositionDef, TOLERANCE_MM_DEFAULT};
use erc_model::layout::Side;
use toml::Value;

use super::ProjectFileError;

/// The largest tolerance a link may set, millimetres
const TOLERANCE_MM_MAX: f64 = 10.0;

/// The most designator patterns one link names
const PATTERNS_MAX: usize = 64;

/// Every `[links.NAME]` table
pub(super) fn read(r: &mut Reader, v: &Value, config: &mut Config) -> Result<(), ProjectFileError> {
    for (name, v) in r.table("links", v)? {
        let path = format!("links.{}", toml_key(name));
        let def = read_one(r, &path, v)?;
        config.positions.insert(name.clone(), def);
    }
    Ok(())
}

fn read_one(r: &mut Reader, path: &str, v: &Value) -> Result<PositionDef, ProjectFileError> {
    let mut breakout = None;
    let mut board = None;
    let mut def = PositionDef {
        breakout: String::new(),
        board: String::new(),
        at_mm: (0.0, 0.0),
        rotation_deg: 0.0,
        side: Side::Back,
        tolerance_mm: TOLERANCE_MM_DEFAULT,
        origin: Origin::Page,
        needles: vec![NEEDLES_DEFAULT.to_owned()],
    };
    for (k, v) in r.table(path, v)? {
        let p = format!("{path}.{k}");
        match k.as_str() {
            "breakout" => breakout = Some(r.string(&p, v)?.to_owned()),
            "board" => board = Some(r.string(&p, v)?.to_owned()),
            "at" => def.at_mm = point(r, &p, v)?,
            "rotation" => def.rotation_deg = r.number(&p, v)?,
            "side" => {
                def.side = match r.string(&p, v)? {
                    "top" => Side::Front,
                    "bottom" => Side::Back,
                    o => return Err(r.err(&p, format!("top or bottom, not {o:?}"))),
                }
            }
            "tolerance_mm" => {
                let t = r.number(&p, v)?;
                if !(0.0..=TOLERANCE_MM_MAX).contains(&t) {
                    return Err(r.err(&p, format!("0 to {TOLERANCE_MM_MAX} mm, not {t}")));
                }
                def.tolerance_mm = t;
            }
            "origin" => {
                def.origin = match r.string(&p, v)? {
                    "page" => Origin::Page,
                    "aux" => Origin::Aux,
                    o => return Err(r.err(&p, format!("page or aux, not {o:?}"))),
                }
            }
            "needles" => def.needles = patterns(r, &p, v)?,
            _ => r.unknown(&p),
        }
    }
    def.breakout = breakout.ok_or_else(|| r.err(path, "breakout is missing"))?;
    def.board = board.ok_or_else(|| r.err(path, "board is missing"))?;
    Ok(def)
}

/// `[x, y]` in millimetres
fn point(r: &Reader, path: &str, v: &Value) -> Result<(f64, f64), ProjectFileError> {
    match v.as_array().map(Vec::as_slice) {
        Some([x, y]) => Ok((r.number(path, x)?, r.number(path, y)?)),
        _ => Err(r.err(path, format!("[x, y] in mm, not {}", kind(v)))),
    }
}

/// A designator pattern or a list of them
fn patterns(r: &Reader, path: &str, v: &Value) -> Result<Vec<String>, ProjectFileError> {
    let list = match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) if a.len() <= PATTERNS_MAX => a
            .iter()
            .map(|x| r.string(path, x).map(str::to_owned))
            .collect::<Result<_, _>>()?,
        Value::Array(_) => return Err(r.err(path, format!("at most {PATTERNS_MAX} patterns"))),
        _ => {
            return Err(r.err(
                path,
                format!("a pattern or a list of them, not {}", kind(v)),
            ));
        }
    };
    if list.iter().any(String::is_empty) {
        return Err(r.err(path, "an empty pattern matches nothing"));
    }
    Ok(list)
}
