//! What kind of board this is, on planes that do not depend on each other (CFG-15): keys of `[intent]`. None has a
//! default, and one that is not set changes nothing. What they do to the checks: [`crate::board_facts`].

use super::intent::Intent;
use super::{ProjectFileError, Reader, kind, show};
use erc_model::part_data::LoadKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use toml::Value;

/// A fact that takes one of a few words
pub trait Word: Copy + Eq + Sized + 'static {
    /// Every word, in the order they are listed
    const ALL: &'static [Self];

    /// The name in the project file
    fn name(self) -> &'static str;

    /// What it says about the board
    fn about(self) -> &'static str;
}

impl Word for LoadKind {
    const ALL: &'static [LoadKind] = &[
        LoadKind::Resistive,
        LoadKind::Inductive,
        LoadKind::Motor,
        LoadKind::Lamp,
    ];

    fn name(self) -> &'static str {
        match self {
            LoadKind::Resistive => "resistive",
            LoadKind::Inductive => "inductive",
            LoadKind::Motor => "motor",
            LoadKind::Lamp => "lamp",
        }
    }

    fn about(self) -> &'static str {
        match self {
            LoadKind::Resistive => "a load that takes the same current at all times",
            LoadKind::Inductive => "a coil or a winding, which arcs when its switch opens",
            LoadKind::Motor => "a motor, which takes several times its current at the start",
            LoadKind::Lamp => "a filament lamp, which takes far more current while it is cold",
        }
    }
}

/// How far the design is from a product, as `stage` states it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// A few boards to learn from
    Study,
    Prototype,
    Product,
}

impl Word for Stage {
    const ALL: &'static [Stage] = &[Stage::Study, Stage::Prototype, Stage::Product];

    fn name(self) -> &'static str {
        match self {
            Stage::Study => "study",
            Stage::Prototype => "prototype",
            Stage::Product => "product",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Stage::Study => "a few boards to learn from",
            Stage::Prototype => "a board to bring up before the product",
            Stage::Product => "a board that is made in series",
        }
    }
}

/// Where the power of the board comes from, as `power` lists it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    Battery,
    Solar,
    /// The mains, often through an adapter
    Mains,
    Usb,
    /// Another supply that is always there
    External,
    /// The board this one plugs into
    Host,
}

impl PowerSource {
    /// Whether it gives as much energy as the board takes, for as long as it runs. A host may run on a battery.
    pub fn is_unlimited(self) -> bool {
        matches!(
            self,
            PowerSource::Mains | PowerSource::Usb | PowerSource::External
        )
    }
}

impl Word for PowerSource {
    const ALL: &'static [PowerSource] = &[
        PowerSource::Battery,
        PowerSource::Solar,
        PowerSource::Mains,
        PowerSource::Usb,
        PowerSource::External,
        PowerSource::Host,
    ];

    fn name(self) -> &'static str {
        match self {
            PowerSource::Battery => "battery",
            PowerSource::Solar => "solar",
            PowerSource::Mains => "mains",
            PowerSource::Usb => "usb",
            PowerSource::External => "external",
            PowerSource::Host => "host",
        }
    }

    fn about(self) -> &'static str {
        match self {
            PowerSource::Battery => "a battery",
            PowerSource::Solar => "a solar cell",
            PowerSource::Mains => "the mains, also through an adapter",
            PowerSource::Usb => "a USB port",
            PowerSource::External => "another supply that is always there",
            PowerSource::Host => "the board this one plugs into",
        }
    }
}

/// How much the board may draw at rest, as `leakage` states it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leakage {
    VeryLow,
    Normal,
}

impl Word for Leakage {
    const ALL: &'static [Leakage] = &[Leakage::VeryLow, Leakage::Normal];

    fn name(self) -> &'static str {
        match self {
            Leakage::VeryLow => "very_low",
            Leakage::Normal => "normal",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Leakage::VeryLow => "every microampere at rest counts",
            Leakage::Normal => "the defaults of the leakage checks",
        }
    }
}

/// The side of a connector that the plug goes in at, as the library draws its footprint
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opening {
    Up,
    Down,
    Left,
    Right,
}

impl Word for Opening {
    const ALL: &'static [Opening] =
        &[Opening::Up, Opening::Down, Opening::Left, Opening::Right];

    fn name(self) -> &'static str {
        match self {
            Opening::Up => "up",
            Opening::Down => "down",
            Opening::Left => "left",
            Opening::Right => "right",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Opening::Up => "the plug goes in at the top of the footprint",
            Opening::Down => "the plug goes in at the bottom of the footprint",
            Opening::Left => "the plug goes in at the left of the footprint",
            Opening::Right => "the plug goes in at the right of the footprint",
        }
    }
}

/// How the parts are mounted, as `mounting` states it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mounting {
    Smd,
    SmdThtConnectors,
    Tht,
}

impl Word for Mounting {
    const ALL: &'static [Mounting] = &[Mounting::Smd, Mounting::SmdThtConnectors, Mounting::Tht];

    fn name(self) -> &'static str {
        match self {
            Mounting::Smd => "smd",
            Mounting::SmdThtConnectors => "smd_tht_connectors",
            Mounting::Tht => "tht",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Mounting::Smd => "surface mount parts only",
            Mounting::SmdThtConnectors => "surface mount parts, connectors through-hole too",
            Mounting::Tht => "through-hole parts only",
        }
    }
}

/// The facts about the board that a project file states: what an edit of them sets
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatedFacts {
    pub stage: Option<Stage>,
    /// Another board supplies, drives and protects this one
    pub host_board: Option<bool>,
    /// Never empty
    pub power: Option<BTreeSet<PowerSource>>,
    pub leakage: Option<Leakage>,
    pub mounting: Option<Mounting>,
}

impl StatedFacts {
    /// The keys of `[intent]` that hold them, in the order an edit writes them
    pub const KEYS: [&'static str; 5] = ["stage", "host_board", "power", "leakage", "mounting"];

    pub fn is_empty(&self) -> bool {
        *self == StatedFacts::default()
    }
}

impl Intent {
    /// The facts about the board it states
    pub fn facts(&self) -> StatedFacts {
        StatedFacts {
            stage: self.stage,
            host_board: self.host_board,
            power: self.power.clone(),
            leakage: self.leakage,
            mounting: self.mounting,
        }
    }

    /// A key of [`StatedFacts::KEYS`] with its value as the project file writes it (`power = ["battery", "usb"]`);
    /// `None` when it is not set
    pub fn fact_text(&self, key: &str) -> Option<String> {
        let word = |name: &'static str| format!("\"{name}\"");
        let value = match key {
            "stage" => word(self.stage?.name()),
            "host_board" => self.host_board?.to_string(),
            "power" => {
                let sources = self.power.as_ref()?.iter();
                let sources: Vec<String> = sources.map(|s| word(s.name())).collect();
                format!("[{}]", sources.join(", "))
            }
            "leakage" => word(self.leakage?.name()),
            "mounting" => word(self.mounting?.name()),
            _ => return None,
        };
        Some(format!("{key} = {value}"))
    }
}

/// `study, prototype or product`
struct Allowed<T>(std::marker::PhantomData<T>);

impl<T: Word> fmt::Display for Allowed<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, word) in T::ALL.iter().enumerate() {
            let before = match i {
                0 => "",
                _ if i + 1 == T::ALL.len() => " or ",
                _ => ", ",
            };
            write!(f, "{before}{}", word.name())?;
        }
        Ok(())
    }
}

/// One of the words of `T`
pub(super) fn word<T: Word>(r: &Reader, path: &str, v: &Value) -> Result<T, ProjectFileError> {
    let named = T::ALL.iter().find(|word| v.as_str() == Some(word.name()));
    named.copied().ok_or_else(|| {
        let allowed = Allowed::<T>(std::marker::PhantomData);
        r.err(path, format!("{allowed}, not {}", show(v)))
    })
}

/// `["battery", "usb"]`: at least one word of [`PowerSource`]
pub(super) fn power(
    r: &Reader,
    path: &str,
    v: &Value,
) -> Result<BTreeSet<PowerSource>, ProjectFileError> {
    let Value::Array(words) = v else {
        return Err(r.err(path, format!("an array of words, not {}", kind(v))));
    };
    if words.is_empty() {
        return Err(r.err(path, "at least one source, or no such key"));
    }
    words.iter().map(|v| word(r, path, v)).collect()
}
