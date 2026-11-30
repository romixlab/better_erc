//! One internals entry (CFG-11), as a built-in file or a project file's `[internals.NAME]` writes it:
//!
//! ```toml
//! description = "PC fan, 4-wire PWM"
//! [pins]
//! "1" = { role = "ground", signal = "GND", load = "inductive" }
//! "3" = { role = "open_collector", signal = "TACH" }
//! ```
//!
//! A module numbers its pins once and lists, per header part of its own schematic (by that schematic's
//! designator), the module pins in header pin order: `[headers] J2 = { pins = ["1", "2", ...] }`. Pins that
//! carry the same `net` are joined on the module's copper.

use erc_model::{PinRole, Pull, RoleKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use toml::{Table, Value};

/// The largest number of pins an internals entry may list
pub const PINS_MAX: usize = 512;

/// One pin of an internals entry
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinDef {
    pub role: PinRole,
    /// The net on the thing's own copper; the same name on two pins joins them
    pub net: Option<String>,
}

/// An internals entry: a connector's pinout or a module's
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InternalsDef {
    pub description: String,
    /// By the entry's own pin number
    pub pins: BTreeMap<String, PinDef>,
    /// Per header part of the module's schematic, by designator: the entry's pin numbers in header pin order
    pub headers: BTreeMap<String, Vec<String>>,
}

/// A mistake in an entry: the key and what is wrong
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefError {
    pub key: String,
    pub message: String,
}

fn err(key: &str, message: impl Into<String>) -> DefError {
    DefError {
        key: key.to_owned(),
        message: message.into(),
    }
}

fn string<'v>(key: &str, v: &'v Value) -> Result<&'v str, DefError> {
    v.as_str()
        .ok_or_else(|| err(key, format!("a string, not {}", v.type_str())))
}

fn table<'v>(key: &str, v: &'v Value) -> Result<&'v Table, DefError> {
    v.as_table()
        .ok_or_else(|| err(key, format!("a table, not {}", v.type_str())))
}

/// The role names, for an error
fn role_names() -> String {
    RoleKind::NAMES
        .iter()
        .map(|(_, n)| *n)
        .collect::<Vec<_>>()
        .join(", ")
}

/// A pin: a role name alone (`"ground"`), or `{ role, signal, volts, load, pull, net }`. `key` names it in errors.
pub fn read_pin(key: &str, v: &Value) -> Result<PinDef, DefError> {
    let kind = |k: &str, name: &str| {
        RoleKind::from_name(name)
            .ok_or_else(|| err(k, format!("one of {}, not {name:?}", role_names())))
    };
    let mut role = PinRole {
        kind: RoleKind::Passive,
        signal: String::new(),
        volts: None,
        inductive: false,
        pull: None,
    };
    let t = match v {
        Value::String(name) => {
            role.kind = kind(key, name)?;
            return Ok(PinDef { role, net: None });
        }
        Value::Table(t) => t,
        _ => {
            return Err(err(
                key,
                format!("a role name or a table, not {}", v.type_str()),
            ));
        }
    };
    let mut net = None;
    let mut have_role = false;
    for (k, v) in t {
        let p = format!("{key}.{k}");
        match k.as_str() {
            "role" => {
                role.kind = kind(&p, string(&p, v)?)?;
                have_role = true;
            }
            "signal" => string(&p, v)?.clone_into(&mut role.signal),
            "volts" => {
                let n = match v {
                    Value::Integer(i) => *i as f64,
                    Value::Float(f) if f.is_finite() => *f,
                    _ => return Err(err(&p, format!("volts as a number, not {}", v.type_str()))),
                };
                role.volts = Some(n);
            }
            "load" => match string(&p, v)? {
                "inductive" => role.inductive = true,
                other => return Err(err(&p, format!("\"inductive\", not {other:?}"))),
            },
            "pull" => {
                role.pull = Some(match string(&p, v)? {
                    "up" => Pull::Up,
                    "down" => Pull::Down,
                    other => return Err(err(&p, format!("\"up\" or \"down\", not {other:?}"))),
                });
            }
            "net" => {
                let n = string(&p, v)?;
                if n.is_empty() {
                    return Err(err(&p, "a net name, not empty"));
                }
                net = Some(n.to_owned());
            }
            _ => return Err(err(&p, "unknown key")),
        }
    }
    if !have_role {
        return Err(err(key, "missing: role"));
    }
    if role.volts.is_some() && !role.kind.is_power() {
        return Err(err(
            &format!("{key}.volts"),
            format!("only a power pin has volts, not {}", role.kind.name()),
        ));
    }
    Ok(PinDef { role, net })
}

impl InternalsDef {
    /// Reads an entry from its table; `prefix` (`internals.my-fan`, or empty for a built-in file) leads the keys
    /// in errors. An unknown key is an error: an entry is small and written for this better_erc.
    pub fn read(prefix: &str, t: &Table) -> Result<InternalsDef, DefError> {
        let key = |k: &str| {
            if prefix.is_empty() {
                k.to_owned()
            } else {
                format!("{prefix}.{k}")
            }
        };
        let mut def = InternalsDef::default();
        for (k, v) in t {
            match k.as_str() {
                "description" => string(&key(k), v)?.clone_into(&mut def.description),
                "pins" => {
                    let pins = table(&key(k), v)?;
                    if pins.len() > PINS_MAX {
                        return Err(err(&key(k), format!("at most {PINS_MAX} pins")));
                    }
                    for (n, v) in pins {
                        let pin = read_pin(&key(&format!("pins.\"{n}\"")), v)?;
                        def.pins.insert(n.clone(), pin);
                    }
                }
                "headers" => {
                    for (h, v) in table(&key(k), v)? {
                        let hk = key(&format!("headers.{h}"));
                        let mut list = Vec::new();
                        for (hk2, v) in table(&hk, v)? {
                            let p = format!("{hk}.{hk2}");
                            if hk2 != "pins" {
                                return Err(err(&p, "unknown key"));
                            }
                            let Value::Array(items) = v else {
                                return Err(err(&p, "an array of the module's pin numbers"));
                            };
                            for i in items {
                                list.push(string(&p, i)?.to_owned());
                            }
                        }
                        def.headers.insert(h.clone(), list);
                    }
                }
                _ => return Err(err(&key(k), "unknown key")),
            }
        }
        if def.pins.is_empty() {
            return Err(err(&key("pins"), "missing: an entry lists its pins"));
        }
        for (h, list) in &def.headers {
            if let Some(n) = list.iter().find(|n| !def.pins.contains_key(*n)) {
                return Err(err(
                    &key(&format!("headers.{h}.pins")),
                    format!("pin {n:?} is not under pins"),
                ));
            }
        }
        Ok(def)
    }

    /// Reads a built-in file's text
    pub fn parse(text: &str) -> Result<InternalsDef, DefError> {
        let t: Table = text
            .parse()
            .map_err(|e: toml::de::Error| err("", e.to_string().trim_end().to_owned()))?;
        InternalsDef::read("", &t)
    }
}
