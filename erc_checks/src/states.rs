//! What a state of the product is made of (NET-29): switches, each out of its usual position or not.
//!
//! A linked board is attached or detached, a source (a connector, a battery) present or absent, a supply on or off.
//! A state is the set of the switches that are not in their usual position ([`SwitchSet`]); the empty set is
//! everything on.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

/// What a switch changes
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchKind {
    /// A linked board, attached or detached
    Board,
    /// A connector or battery that brings power, present or absent
    Source,
    /// A supply that one driver switches with all its rails, on or off
    Supply,
}

impl SwitchKind {
    /// Every kind, in the order switches are listed
    pub const ALL: [SwitchKind; 3] = [SwitchKind::Board, SwitchKind::Source, SwitchKind::Supply];

    /// The word in front of a key (`board:bluepill@A`)
    pub fn name(self) -> &'static str {
        match self {
            SwitchKind::Board => "board",
            SwitchKind::Source => "source",
            SwitchKind::Supply => "supply",
        }
    }

    /// The word for a switch of this kind that is not in its usual position
    pub fn changed(self) -> &'static str {
        match self {
            SwitchKind::Board => "detached",
            SwitchKind::Source => "absent",
            SwitchKind::Supply => "off",
        }
    }
}

/// Names a switch by what an edit of the schematic keeps: a board's name, a source's designator, the net of a rail.
///
/// As text it is the kind and the name: `board:bluepill@A`, `source:J1`, `supply:+3V3_SD`. A supply with several rails
/// goes by the first of them; an item of a linked board has the board in front (`source:bluepill@A/J1`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct SwitchKey {
    /// What it switches
    pub kind: SwitchKind,
    /// The board's name, the source's designator, or the first rail's net
    pub name: String,
}

/// The switches that are not in their usual position
pub type SwitchSet = BTreeSet<SwitchKey>;

impl SwitchKey {
    /// The key of a linked board
    pub fn board(name: impl Into<String>) -> Self {
        Self::new(SwitchKind::Board, name)
    }

    /// The key of a connector or battery that brings power
    pub fn source(designator: impl Into<String>) -> Self {
        Self::new(SwitchKind::Source, designator)
    }

    /// The key of a switched supply, by its first rail
    pub fn supply(rail: impl Into<String>) -> Self {
        Self::new(SwitchKind::Supply, rail)
    }

    fn new(kind: SwitchKind, name: impl Into<String>) -> Self {
        let name = name.into();
        Self { kind, name }
    }

    /// The switch and its changed position in words: `bluepill@A detached`, `J1 absent`, `+3V3_SD off`
    pub fn changed(&self) -> String {
        format!("{} {}", self.name, self.kind.changed())
    }
}

impl fmt::Display for SwitchKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind.name(), self.name)
    }
}

impl From<SwitchKey> for String {
    fn from(key: SwitchKey) -> Self {
        key.to_string()
    }
}

/// Why a text is no switch key
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchKeyError(pub String);

impl fmt::Display for SwitchKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(text) = self;
        write!(
            f,
            "`{text}` is no switch: write board:NAME, source:DESIGNATOR or supply:RAIL"
        )
    }
}

impl std::error::Error for SwitchKeyError {}

impl FromStr for SwitchKey {
    type Err = SwitchKeyError;

    fn from_str(text: &str) -> Result<Self, SwitchKeyError> {
        let no_key = || SwitchKeyError(text.to_owned());
        let (kind, name) = text.split_once(':').ok_or_else(no_key)?;
        let mut kinds = SwitchKind::ALL.into_iter();
        let kind = kinds.find(|k| k.name() == kind).ok_or_else(no_key)?;
        if name.trim().is_empty() {
            return Err(no_key());
        }
        Ok(Self::new(kind, name))
    }
}

impl TryFrom<String> for SwitchKey {
    type Error = SwitchKeyError;

    fn try_from(text: String) -> Result<Self, SwitchKeyError> {
        text.parse()
    }
}

/// The changed switches in words, `everything on` for none: `J1 absent, +3V3_SD off`
pub fn describe(set: &SwitchSet) -> String {
    if set.is_empty() {
        return erc_analysis::power_states::EVERYTHING_ON.to_owned();
    }
    let words: Vec<String> = set.iter().map(SwitchKey::changed).collect();
    words.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_reads_back_from_its_text() {
        for key in [
            SwitchKey::board("sensor@A"),
            SwitchKey::source("sensor@A/J1"),
            SwitchKey::supply("/PWR/a:b"),
        ] {
            assert_eq!(key.to_string().parse(), Ok(key));
        }
    }

    #[test]
    fn a_text_without_kind_or_name_is_refused() {
        for text in ["J1", "part:J1", "source:", "supply: "] {
            assert!(text.parse::<SwitchKey>().is_err(), "{text}");
        }
    }

    #[test]
    fn a_set_is_told_in_words() {
        let set = SwitchSet::from([SwitchKey::supply("+3V3_SD"), SwitchKey::source("J1")]);
        assert_eq!(describe(&set), "J1 absent, +3V3_SD off");
        assert_eq!(describe(&SwitchSet::new()), "everything on");
    }
}
