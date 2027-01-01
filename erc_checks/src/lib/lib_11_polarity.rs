//! The polarity of a transistor's symbol against that of its part: an N-channel symbol for a P-channel MOSFET, an NPN
//! symbol for a PNP transistor. A part of `LIB-11`.

use super::lib_11::META;
use crate::meta::Severity;
use crate::package_pins::from_entry;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::class::{BjtPolarity, Channel};
use erc_model::{PartClass, PartId, Provenance};
use std::collections::BTreeMap;

/// What conducts when the gate or the base goes up, and what when it goes down
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    N,
    P,
}

/// The two kinds of transistor, each with words of its own for the sides
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Mosfet,
    Bjt,
}

impl Kind {
    fn of(class: PartClass) -> Option<Kind> {
        match class {
            PartClass::Mosfet { .. } => Some(Kind::Mosfet),
            PartClass::Bjt { .. } => Some(Kind::Bjt),
            _ => None,
        }
    }

    /// `N-channel MOSFET`, `PNP BJT`
    fn class(self, side: Side) -> PartClass {
        match self {
            Kind::Mosfet => PartClass::Mosfet {
                channel: Some(match side {
                    Side::N => Channel::N,
                    Side::P => Channel::P,
                }),
            },
            Kind::Bjt => PartClass::Bjt {
                polarity: Some(match side {
                    Side::N => BjtPolarity::Npn,
                    Side::P => BjtPolarity::Pnp,
                }),
            },
        }
    }
}

fn side_of(class: PartClass) -> Option<Side> {
    match class {
        PartClass::Mosfet { channel } => channel.map(|c| match c {
            Channel::N => Side::N,
            Channel::P => Side::P,
        }),
        PartClass::Bjt { polarity } => polarity.map(|p| match p {
            BjtPolarity::Npn => Side::N,
            BjtPolarity::Pnp => Side::P,
        }),
        _ => None,
    }
}

/// The side that a text names for this kind of transistor; `None` when it names none, or both as a complementary pair
/// does
fn said(text: &str, kind: Kind) -> Option<Side> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let names = |letter: &str, joined: &[&str]| {
        let apart = |pair: &[&str]| {
            pair[0] == letter && matches!(pair[1], "channel" | "ch" | "mosfet" | "fet" | "mos")
        };
        words.iter().any(|w| joined.contains(w))
            || (kind == Kind::Mosfet && words.windows(2).any(apart))
    };
    let (n, p) = match kind {
        Kind::Mosfet => (
            names("n", &["nmos", "nfet", "nmosfet", "nch", "nchannel"]),
            names("p", &["pmos", "pfet", "pmosfet", "pch", "pchannel"]),
        ),
        Kind::Bjt => (names("n", &["npn"]), names("p", &["pnp"])),
    };
    // `N and P-Channel`, `N/P-CH`: a complementary pair, whose words name one side in full only
    if kind == Kind::Mosfet && words.contains(&"n") && words.contains(&"p") {
        return None;
    }
    match (n, p) {
        (true, false) => Some(Side::N),
        (false, true) => Some(Side::P),
        _ => None,
    }
}

/// Where the polarity of the part is from
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Told {
    /// Its entry in the part data
    Entry,
    /// A field of the placed symbol, by its name
    Field(&'static str),
}

/// The side the part has, whatever its symbol shows: by its datasheet, else by its own fields
fn real(cx: &Ctx, part: PartId, kind: Kind) -> Option<(Side, Told)> {
    if let Some(class) = cx.part_data().get(part).and_then(|e| e.data.class) {
        let side = side_of(class).filter(|_| Kind::of(class) == Some(kind))?;
        return Some((side, Told::Entry));
    }
    ["Value", "Description"].into_iter().find_map(|field| {
        let text = cx.view().field(part, field)?;
        Some((said(text, kind)?, Told::Field(field)))
    })
}

/// The fitted transistors whose symbol shows the other polarity than the part has, one finding per symbol and source
pub(super) fn findings(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let mut found: BTreeMap<(String, Kind, Side, Told), Vec<PartId>> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        let Some(kind) = Kind::of(cx.classes().get(part)) else {
            continue;
        };
        let Some(symbol) = b.part(part).symbol.map(|s| &b.symbols[s.index()]) else {
            continue;
        };
        let text = format!("{} {} {}", symbol.name, symbol.description, symbol.keywords);
        let Some(drawn) = said(&text, kind) else {
            continue;
        };
        if let Some((side, told)) = real(cx, part, kind)
            && side != drawn
        {
            found
                .entry((symbol.name.clone(), kind, drawn, told))
                .or_default()
                .push(part);
        }
    }
    found
        .into_iter()
        .map(|((symbol, kind, drawn, told), parts)| {
            let other = match drawn {
                Side::N => Side::P,
                Side::P => Side::N,
            };
            let (drawn, real) = (kind.class(drawn).describe(), kind.class(other).describe());
            let mut finding = cx
                .finding(&META)
                .parts(parts.iter().copied())
                .key("polarity");
            let (severity, source) = match told {
                Told::Entry => (Severity::Error, "the datasheet".to_owned()),
                Told::Field(field) => (Severity::Warning, format!("the {field} field")),
            };
            let entry = parts.first().and_then(|p| cx.part_data().get(*p));
            let provenance = match (told, entry, parts.first()) {
                (Told::Entry, Some(entry), _) => Some(from_entry(entry)),
                (Told::Field(_), _, Some(p)) => Some(Provenance::Schematic {
                    file: b.sheet(b.part(*p).sheet).file.clone(),
                }),
                _ => None,
            };
            if let Some(provenance) = provenance {
                finding = finding.fact("part", &real, provenance);
            }
            finding
                .severity(severity)
                .message(format!(
                    "{} (symbol {symbol}): the symbol is an {drawn}, and the part is a {real} by {source}",
                    designators(cx, parts.iter().copied())
                ))
                .input("symbol", &symbol)
                .input("drawn", &drawn)
                .input("part", &real)
                .fix(
                    "find out which polarity the circuit needs: then change the symbol, or the part and its fields",
                )
                .build()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_for_a_side() {
        for (text, kind, wanted) in [
            ("Device:Q_PMOS_GSD", Kind::Mosfet, Some(Side::P)),
            ("30V N-Channel MOSFET", Kind::Mosfet, Some(Side::N)),
            ("N-CH 30V 5.7A", Kind::Mosfet, Some(Side::N)),
            ("P MOSFET", Kind::Mosfet, Some(Side::P)),
            ("Dual N-channel and P-channel MOSFET", Kind::Mosfet, None),
            ("Dual N and P-Channel MOSFET", Kind::Mosfet, None),
            ("N/P-CH 30V", Kind::Mosfet, None),
            ("AO3400A", Kind::Mosfet, None),
            ("NPN transistor", Kind::Mosfet, None),
            ("Q_NPN_BEC", Kind::Bjt, Some(Side::N)),
            ("PNP small signal", Kind::Bjt, Some(Side::P)),
            ("NPN/PNP pair", Kind::Bjt, None),
            ("50 N, 2 channel", Kind::Mosfet, None),
        ] {
            assert_eq!(said(text, kind), wanted, "{text}");
        }
    }

    /// Q1: an N-channel symbol for a P-channel part of the part data. Q2: an NPN symbol with PNP in its Description
    /// field. Right are Q3 (P-channel both), Q4 (a complementary pair) and Q5 (a part nothing is known of).
    #[test]
    fn symbols_of_the_other_polarity() {
        let report = crate::testing::report_with(
            &super::super::lib_11::Lib11,
            "lib-11_transistor_polarity",
            &crate::RunOptions::default(),
        );
        let mut found: Vec<(&str, Severity)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint_names(), f.severity()))
            .collect();
        found.sort_unstable();
        assert_eq!(
            found,
            [
                ("LIB-11:part Q1", Severity::Error),
                ("LIB-11:part Q2", Severity::Warning)
            ]
        );
    }
}
