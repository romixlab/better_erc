//! Pin maps: the pads that a symbol's pins go to on a footprint, where pin and pad numbers differ (KiCad after 10).
//! A library symbol has named maps and says which footprint uses which; a placed symbol may pick another map or move
//! single pins.

use crate::design::SymbolDef;
use crate::geometry::stacked_numbers;
use serde::{Deserialize, Serialize};

/// A named map of a library symbol
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PinMap {
    pub name: String,
    /// Pin number and pad number; `[4,9]` is several pads
    pub entries: Vec<(String, String)>,
}

/// A footprint a library symbol is made for
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FootprintMap {
    /// `Library:Name`
    pub footprint: String,
    /// The map it uses; `None` when its pads have the numbers of the pins
    pub map: Option<String>,
}

/// Which map a placed symbol uses
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PinMapMode {
    /// The one the library gives its footprint
    #[default]
    Library,
    /// The map of this name; when the symbol has none of it, as [`PinMapMode::Library`]
    Named(String),
    /// None: each pin goes to the pad of its number
    Identity,
}

/// What a placed symbol says about its pin map
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinMapChoice {
    pub mode: PinMapMode,
    /// Pins moved on this symbol alone, pin number and pad number, before the map. Not used with
    /// [`PinMapMode::Identity`].
    pub edits: Vec<(String, String)>,
}

impl SymbolDef {
    /// The map in use on `footprint`
    pub fn pin_map(&self, footprint: &str, choice: &PinMapChoice) -> Option<&PinMap> {
        let named = |name: &str| self.pin_maps.iter().find(|m| m.name == name);
        let library = || {
            let mut maps = self.footprint_maps.iter();
            let used = maps.find(|f| f.footprint == footprint)?;
            named(used.map.as_deref()?)
        };
        match &choice.mode {
            PinMapMode::Identity => None,
            PinMapMode::Library => library(),
            PinMapMode::Named(name) => named(name).or_else(library),
        }
    }

    /// The pad numbers of the pin numbered `pin`, a stacked number written out
    pub fn pads_of(&self, footprint: &str, choice: &PinMapChoice, pin: &str) -> Vec<String> {
        let to = |entries: &[(String, String)]| {
            let entry = entries.iter().find(|(from, _)| from == pin);
            entry.map(|(_, pads)| stacked_numbers(pads))
        };
        let edited = match choice.mode {
            PinMapMode::Identity => None,
            PinMapMode::Library | PinMapMode::Named(_) => to(&choice.edits),
        };
        edited
            .or_else(|| to(&self.pin_map(footprint, choice)?.entries))
            .unwrap_or_else(|| stacked_numbers(pin))
    }

    /// Whether a pin may go to a pad of another number on `footprint`
    pub fn is_mapped(&self, footprint: &str, choice: &PinMapChoice) -> bool {
        self.pin_map(footprint, choice).is_some()
            || (choice.mode != PinMapMode::Identity && !choice.edits.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(pin: &str, pad: &str) -> (String, String) {
        (pin.to_owned(), pad.to_owned())
    }

    fn symbol() -> SymbolDef {
        SymbolDef {
            pin_maps: vec![
                PinMap {
                    name: "DFN".into(),
                    entries: vec![pair("1", "3"), pair("2", "[4,9]")],
                },
                PinMap {
                    name: "SOT".into(),
                    entries: vec![pair("1", "5")],
                },
            ],
            footprint_maps: vec![
                FootprintMap {
                    footprint: "P:DFN-8".into(),
                    map: Some("DFN".into()),
                },
                FootprintMap {
                    footprint: "P:SO-8".into(),
                    map: None,
                },
            ],
            ..SymbolDef::default()
        }
    }

    #[test]
    fn the_footprint_picks_the_map() {
        let (symbol, library) = (symbol(), PinMapChoice::default());
        let pads = |footprint: &str, pin: &str| symbol.pads_of(footprint, &library, pin);
        assert_eq!(pads("P:DFN-8", "1"), ["3"]);
        assert_eq!(pads("P:DFN-8", "2"), ["4", "9"]);
        // A pin the map does not name keeps its number
        assert_eq!(pads("P:DFN-8", "[6,7]"), ["6", "7"]);
        for other in ["P:SO-8", "P:QFN-16", ""] {
            assert_eq!(pads(other, "1"), ["1"], "{other}");
            assert!(!symbol.is_mapped(other, &library), "{other}");
        }
        assert!(symbol.is_mapped("P:DFN-8", &library));
    }

    #[test]
    fn the_placed_symbol_goes_before_the_library() {
        let symbol = symbol();
        let choice = |mode: PinMapMode| PinMapChoice {
            mode,
            edits: vec![pair("1", "7")],
        };
        let named = choice(PinMapMode::Named("SOT".into()));
        assert_eq!(symbol.pads_of("P:DFN-8", &named, "1"), ["7"]);
        assert_eq!(symbol.pads_of("P:DFN-8", &named, "2"), ["2"]);
        // A map the symbol does not have: the library's
        let gone = choice(PinMapMode::Named("QFN".into()));
        assert_eq!(symbol.pads_of("P:DFN-8", &gone, "2"), ["4", "9"]);
        let identity = choice(PinMapMode::Identity);
        assert_eq!(symbol.pads_of("P:DFN-8", &identity, "1"), ["1"]);
        assert!(!symbol.is_mapped("P:DFN-8", &identity));
    }
}
