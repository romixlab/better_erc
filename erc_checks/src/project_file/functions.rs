//! `[functions."PART NUMBER"]` and `[parts.REF.functions]`: what the pins of a part do (CFG-13)

use super::{ProjectFileError, Reader, show, toml_key};
use crate::ctx::Config;
use erc_model::{FunctionKind, StatedFunction};
use erc_parts::db::Pattern;
use std::collections::BTreeMap;
use toml::Value;

/// The function of each pin, by pin number or name
pub type PinFunctions = BTreeMap<String, StatedFunction>;

/// `[functions]`: a table of pins for each part number pattern
pub(super) fn read(r: &mut Reader, v: &Value, config: &mut Config) -> Result<(), ProjectFileError> {
    for (pattern, v) in r.table("functions", v)? {
        let path = format!("functions.{}", toml_key(pattern));
        if let Err(message) = Pattern::parse(pattern) {
            return Err(r.err(&path, message));
        }
        let pins = read_pins(r, &path, v)?;
        config.functions.insert(pattern.clone(), pins);
    }
    Ok(())
}

/// A table of pins: each `"enable"`, or `{ function = "enable", active = "low" }`
pub(super) fn read_pins(
    r: &mut Reader,
    path: &str,
    v: &Value,
) -> Result<PinFunctions, ProjectFileError> {
    let mut pins = PinFunctions::new();
    for (pin, v) in r.table(path, v)? {
        let path = format!("{path}.{}", toml_key(pin));
        pins.insert(pin.clone(), read_function(r, &path, v)?);
    }
    Ok(pins)
}

fn read_function(
    r: &mut Reader,
    path: &str,
    v: &Value,
) -> Result<StatedFunction, ProjectFileError> {
    let Value::Table(t) = v else {
        return Ok(StatedFunction::usual(kind_of(r, path, v)?));
    };
    let (mut kind, mut active_low) = (None, None);
    for (key, v) in t {
        let p = format!("{path}.{key}");
        match key.as_str() {
            "function" => kind = Some(kind_of(r, &p, v)?),
            "active" => {
                active_low = Some(match v.as_str() {
                    Some("low") => true,
                    Some("high") => false,
                    _ => return Err(r.err(&p, format!("low or high, not {}", show(v)))),
                });
            }
            _ => r.unknown(&p),
        }
    }
    let Some(kind) = kind else {
        return Err(r.err(
            path,
            "a function, as in { function = \"enable\", active = \"low\" }",
        ));
    };
    let usual = StatedFunction::usual(kind);
    match active_low {
        Some(_) if !kind.has_level() => Err(r.err(
            &format!("{path}.active"),
            format!("{} has no active level", kind.name()),
        )),
        Some(active_low) => Ok(StatedFunction { kind, active_low }),
        None => Ok(usual),
    }
}

fn kind_of(r: &Reader, path: &str, v: &Value) -> Result<FunctionKind, ProjectFileError> {
    v.as_str().and_then(FunctionKind::from_name).ok_or_else(|| {
        let known: Vec<&str> = FunctionKind::all().map(FunctionKind::name).collect();
        r.err(
            path,
            format!("one of {}, not {}", known.join(", "), show(v)),
        )
    })
}
