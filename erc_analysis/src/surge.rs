//! Parts that take a surge before the clamps behind them do: gas discharge tubes, spark gaps and varistors, which no
//! part class tells apart. They are known by their symbol name, its description and keywords, and the part's own
//! description.

use erc_model::{Fact, PartClass, PartId, Provenance, View};
use serde::{Deserialize, Serialize};

/// What kind of part takes the surge
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SurgeKind {
    /// Shorts the line once its gas has fired
    GasTube,
    /// The same with air between two electrodes, often on the board's own copper
    SparkGap,
    /// Conducts more and more above its voltage
    Varistor,
}

impl SurgeKind {
    /// `gas discharge tube`, `spark gap` or `varistor`
    pub fn name(self) -> &'static str {
        match self {
            SurgeKind::GasTube => "gas discharge tube",
            SurgeKind::SparkGap => "spark gap",
            SurgeKind::Varistor => "varistor",
        }
    }
}

/// The words of each kind, lower case, with one space between two words
const WORDS: &[(SurgeKind, &[&str])] = &[
    (
        SurgeKind::GasTube,
        &["gas discharge tube", "gas tube", "gdt"],
    ),
    (SurgeKind::SparkGap, &["spark gap", "sparkgap"]),
    (
        SurgeKind::Varistor,
        &["varistor", "voltage dependent resistor"],
    ),
];

/// The most pins such a part has: a gas tube for two lines has three
const PINS_MAX: usize = 3;

/// The kind of surge part that `part` is; `None` for any other part, and for one whose texts name two kinds
pub fn surge_part(view: View, class: PartClass, part: PartId) -> Option<Fact<SurgeKind>> {
    // A varistor is drawn as a resistor, the others have no class
    if !matches!(class, PartClass::Unknown | PartClass::Resistor) {
        return None;
    }
    let board = view.board;
    let p = board.part(part);
    if !(2..=PINS_MAX).contains(&p.pins.len()) {
        return None;
    }
    let symbol = p.symbol.map(|s| &board.symbols[s.index()]);
    let lib_name = p.lib_id.rsplit(':').next().unwrap_or("");
    let texts = [
        lib_name,
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        view.field(part, "Description").unwrap_or(""),
    ];
    let mut kinds = texts.iter().flat_map(|text| kinds_in(text));
    let (kind, word) = kinds.next()?;
    kinds.all(|(other, _)| other == kind).then(|| {
        Fact::new(
            kind,
            Provenance::Derived {
                rule: format!("\"{word}\" in its symbol or description"),
            },
        )
    })
}

/// The kinds a text names, each with the word that does
fn kinds_in(text: &str) -> Vec<(SurgeKind, &'static str)> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let spaced = format!(" {} ", words.join(" "));
    WORDS
        .iter()
        .filter_map(|(kind, names)| {
            let word = names.iter().find(|n| {
                spaced.contains(&format!(" {n} ")) || spaced.contains(&format!(" {n}s "))
            })?;
            Some((*kind, *word))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<SurgeKind> {
        kinds_in(text).into_iter().map(|(kind, _)| kind).collect()
    }

    #[test]
    fn the_words_of_the_library() {
        for (text, kind) in [
            ("Gas Discharge Tube with 2 Pins", SurgeKind::GasTube),
            ("GDT_2Pin", SurgeKind::GasTube),
            (
                "spark gap ESD electrostatic suppression",
                SurgeKind::SparkGap,
            ),
            ("SparkGap", SurgeKind::SparkGap),
            ("Voltage dependent resistor", SurgeKind::Varistor),
            ("Varistor_US", SurgeKind::Varistor),
            ("Metal oxide varistors, 14 mm", SurgeKind::Varistor),
        ] {
            assert_eq!(kinds(text), [kind], "{text}");
        }
    }

    #[test]
    fn other_parts_have_none() {
        for text in [
            "Resistor",
            "TVS diode",
            "",
            "VDR",
            "gdtx",
            "Discharge resistor",
        ] {
            assert_eq!(kinds(text), [], "{text}");
        }
    }
}
