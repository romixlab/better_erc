//! `holds` and `card_present` of `[parts.REF]`: what holds a line inside a part, and the level that means a card
//! (MEM-3, MEM-5, MEM-10)

use super::{ProjectFileError, Reader, show, toml_key};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use toml::Value;

/// What holds the line on a pin from inside the part
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hold {
    /// A pull-up that firmware turns on before it reads the pin
    PullUp,
    /// A pull-down that firmware turns on before it reads the pin
    PullDown,
    /// Low from power-up on, before any firmware runs
    Low,
    /// High from power-up on, before any firmware runs
    High,
}

impl Hold {
    /// The hold a name in the project file means
    pub fn from_name(name: &str) -> Option<Hold> {
        Some(match name {
            "pull_up" => Hold::PullUp,
            "pull_down" => Hold::PullDown,
            "low" => Hold::Low,
            "high" => Hold::High,
            _ => return None,
        })
    }
}

/// The hold of each pin, by pin number or name
pub type PinHolds = BTreeMap<String, Hold>;

/// The level at the detect contact of a card socket that firmware takes as a card
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardPresent {
    Low,
    High,
}

impl CardPresent {
    /// The name in the project file
    pub fn name(self) -> &'static str {
        match self {
            CardPresent::Low => "low",
            CardPresent::High => "high",
        }
    }
}

/// A table of pins, each `"pull_up"`, `"pull_down"`, `"low"` or `"high"`
pub(super) fn read(r: &Reader, path: &str, v: &Value) -> Result<PinHolds, ProjectFileError> {
    let mut pins = PinHolds::new();
    for (pin, v) in r.table(path, v)? {
        let hold = v.as_str().and_then(Hold::from_name).ok_or_else(|| {
            r.err(
                &format!("{path}.{}", toml_key(pin)),
                format!("pull_up, pull_down, low or high, not {}", show(v)),
            )
        })?;
        pins.insert(pin.clone(), hold);
    }
    Ok(pins)
}

/// `"low"` or `"high"`
pub(super) fn read_card_present(
    r: &Reader,
    path: &str,
    v: &Value,
) -> Result<CardPresent, ProjectFileError> {
    match v.as_str() {
        Some("low") => Ok(CardPresent::Low),
        Some("high") => Ok(CardPresent::High),
        _ => Err(r.err(path, format!("low or high, not {}", show(v)))),
    }
}
