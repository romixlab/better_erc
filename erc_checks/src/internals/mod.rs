//! Part internals (CFG-11): what sits behind the pins of a connector or a module on headers, so checks see a fan's
//! tach as an open-collector output and a dev board's 3V3 pins as its own regulator's output.
//!
//! A part names its internals in a symbol field, `Internals`, which survives re-annotation:
//!
//! | Field | Meaning |
//! |---|---|
//! | `pc-fan-4pin` | the part is that connector; pins pair by number |
//! | `bluepill:P4` | the part is header `P4` of the module's own schematic; its pins pair with P4's by number |
//! | `bluepill@B:P4` | the same, on the second Blue Pill of the board (instance `B`) |
//! | `bluepill` | the part is the whole module, numbered as the module entry numbers it |
//!
//! The entry is a built-in ([`builtin`]) or one the project file defines under `[internals.NAME]`. The project
//! file's `[parts.REF]` names internals for a part without the field and sets its own pin roles over them.
//! [`apply`] writes the result into each board's [`erc_model::Internals`] and, for pins whose role says how they
//! drive, a pin type fact, before the checks run.

pub mod apply;
pub mod builtin;
pub mod def;

pub use apply::apply;
pub use def::{InternalsDef, PinDef};

use crate::project_file::nets::toml_key;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// The symbol field that names a part's internals
pub const FIELD: &str = "Internals";

/// A reference to internals: `name[@instance][:header]`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    pub name: String,
    /// Tells apart two modules of one kind on a board
    pub instance: Option<String>,
    /// The designator of the header part in the module's own schematic
    pub header: Option<String>,
}

impl Spec {
    /// Reads `name[@instance][:header]`; `None` when it is not one
    pub fn parse(text: &str) -> Option<Spec> {
        let text = text.trim();
        let (rest, header) = match text.split_once(':') {
            Some((r, h)) => (r, Some(h)),
            None => (text, None),
        };
        let (name, instance) = match rest.split_once('@') {
            Some((n, i)) => (n, Some(i)),
            None => (rest, None),
        };
        let word = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        if !word(name) || !instance.is_none_or(word) || !header.is_none_or(word) {
            return None;
        }
        Some(Spec {
            name: name.to_owned(),
            instance: instance.map(str::to_owned),
            header: header.map(str::to_owned),
        })
    }
}

impl Spec {
    /// The name of the board or module it means: `bluepill`, `bluepill@A`
    pub fn board(&self) -> String {
        match &self.instance {
            Some(i) => format!("{}@{i}", self.name),
            None => self.name.clone(),
        }
    }
}

impl fmt::Display for Spec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)?;
        if let Some(i) = &self.instance {
            write!(f, "@{i}")?;
        }
        if let Some(h) = &self.header {
            write!(f, ":{h}")?;
        }
        Ok(())
    }
}

/// What the project file says about one part, `[parts.REF]`
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PartSettings {
    /// Internals for a part without the field, over the field when it has one (`name[@instance][:header]`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internals: Option<String>,
    /// Pin roles by pin number, over the internals'
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pins: BTreeMap<String, PinDef>,
    /// What its pins do, by pin number or name, over the names of the pins (CFG-13)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub functions: crate::project_file::functions::PinFunctions,
    /// The Value the part had when these were written; a part with another one is reported
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The Footprint the part had when these were written; a part with another one is reported
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint: Option<String>,
    /// How the part's pins pair with a linked board's header (NET-13); `None`: by number, or as the cable gives
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<erc_model::LinkMap>,
    /// The flat cable to a linked board's header, which gives the pin order (CONN-14)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<crate::link::cable::Cable>,
    /// Which side delays the clocks of the RGMII link of this Ethernet PHY (ETH-2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgmii_delay: Option<crate::project_file::rgmii::RgmiiDelay>,
    /// What holds the lines on its pins from inside the part, by pin number or name (MEM-3, MEM-10)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub holds: crate::project_file::holds::PinHolds,
    /// The level at the detect contact of this card socket that firmware takes as a card (MEM-5)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_present: Option<crate::project_file::holds::CardPresent>,
}

impl PartSettings {
    /// The facts of a `[parts.REF]` table that a check needs by name
    pub const KEYS: &'static [&'static str] = &["rgmii_delay"];

    /// Whether the project states the fact `key`, one of [`PartSettings::KEYS`]
    pub fn sets(&self, key: &str) -> bool {
        key == "rgmii_delay" && self.rgmii_delay.is_some()
    }

    /// Every key it states, a pin's with the pin: `value`, `pins."3"`
    pub(crate) fn stated(&self) -> Vec<String> {
        let one = [
            ("internals", self.internals.is_some()),
            ("value", self.value.is_some()),
            ("footprint", self.footprint.is_some()),
            ("map", self.map.is_some()),
            ("cable", self.cable.is_some()),
            ("rgmii_delay", self.rgmii_delay.is_some()),
            ("card_present", self.card_present.is_some()),
        ];
        let one = one.into_iter().filter(|(_, is_stated)| *is_stated);
        let pins = self.pins.keys().map(|n| format!("pins.\"{n}\""));
        let functions = self.functions.keys();
        let functions = functions.map(|n| format!("functions.{}", toml_key(n)));
        let holds = self.holds.keys();
        let holds = holds.map(|n| format!("holds.{}", toml_key(n)));
        let one = one.map(|(key, _)| key.to_owned());
        one.chain(pins).chain(functions).chain(holds).collect()
    }

    /// `other` over this: what it states wins, pin by pin
    pub(crate) fn overlay(&mut self, other: &PartSettings) {
        fn over<T: Clone>(this: &mut Option<T>, other: Option<&T>) {
            if let Some(stated) = other {
                *this = Some(stated.clone());
            }
        }
        over(&mut self.internals, other.internals.as_ref());
        over(&mut self.value, other.value.as_ref());
        over(&mut self.footprint, other.footprint.as_ref());
        over(&mut self.map, other.map.as_ref());
        over(&mut self.cable, other.cable.as_ref());
        over(&mut self.rgmii_delay, other.rgmii_delay.as_ref());
        over(&mut self.card_present, other.card_present.as_ref());
        self.pins
            .extend(other.pins.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.functions
            .extend(other.functions.iter().map(|(k, v)| (k.clone(), *v)));
        self.holds
            .extend(other.holds.iter().map(|(k, v)| (k.clone(), *v)));
    }
}

/// The internals a part of `board` names and where the name came from (`project file parts.J5.internals`, `J5 field
/// Internals`): the project file's `[parts.REF]` over the field
pub(crate) fn named(
    board: &erc_model::Board,
    is_host: bool,
    part: &erc_model::Part,
    config: &crate::ctx::Config,
) -> Option<(String, String)> {
    let stated = config.part_settings(board, is_host, &part.designator);
    let own = stated.and_then(|s| s.internals.as_deref());
    let name = || erc_model::system::designator(&board.name, is_host, &part.designator);
    match (own, part.field(FIELD)) {
        (Some(t), _) => {
            let key = toml_key(&name());
            Some((t.to_owned(), format!("project file parts.{key}.internals")))
        }
        (None, Some(t)) if !t.trim().is_empty() => {
            Some((t.to_owned(), format!("{} field {FIELD}", name())))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
