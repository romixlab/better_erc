//! The ends of a transistor, a diode or a shunt reference that a pin name states: what `LIB-11` and `BOM-23` compare

use erc_model::PartClass;
use std::collections::BTreeSet;

/// An end of a semiconductor that must not change places with another
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Terminal {
    Anode,
    Cathode,
    Gate,
    Drain,
    Source,
    Base,
    Collector,
    Emitter,
    /// The input of an adjustable shunt reference
    Reference,
    /// Connected to nothing inside the part
    Open,
}

/// The letters a pin name can use: `C` is a collector or a cathode, `G` a gate or the green of an LED
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    Mosfet,
    Bjt,
    /// A transistor of unknown kind
    Transistor,
    Diode,
    /// An IC, which is judged only when its datasheet names a cathode: a shunt reference
    Reference,
}

impl Family {
    pub fn of(class: PartClass) -> Option<Family> {
        match class {
            PartClass::Mosfet { .. } => Some(Family::Mosfet),
            PartClass::Bjt { .. } => Some(Family::Bjt),
            PartClass::Transistor => Some(Family::Transistor),
            PartClass::Diode { .. } => Some(Family::Diode),
            c if c.is_ic() => Some(Family::Reference),
            _ => None,
        }
    }
}

/// The ends a pin is, each with the number of its transistor or diode where the name gives one (`A1/K2`)
pub(crate) type Ends = BTreeSet<(Terminal, Option<u32>)>;

/// The one end a word names, with its number
fn end(word: &str, family: Family) -> Option<(Terminal, Option<u32>)> {
    let plain: String = word
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-'))
        .collect();
    let plain = plain.strip_prefix("COMMON").unwrap_or(&plain);
    let letters = plain.trim_matches(|c: char| c.is_ascii_digit());
    let front =
        &plain[..plain.len() - plain.trim_start_matches(|c: char| c.is_ascii_digit()).len()];
    let back = &plain[front.len() + letters.len()..];
    let number = match (front, back) {
        ("", "") => None,
        (n, "") | ("", n) => Some(n.parse().ok()?),
        _ => return None,
    };
    let mosfet = |w: &str| match w {
        "G" | "GATE" => Some(Terminal::Gate),
        "D" | "DRAIN" => Some(Terminal::Drain),
        "S" | "SOURCE" => Some(Terminal::Source),
        _ => None,
    };
    let bjt = |w: &str| match w {
        "B" | "BASE" => Some(Terminal::Base),
        "C" | "COLLECTOR" => Some(Terminal::Collector),
        "E" | "EMITTER" => Some(Terminal::Emitter),
        _ => None,
    };
    let terminal = match (family, letters) {
        (_, "NC") => Some(Terminal::Open),
        (Family::Mosfet, w) => mosfet(w),
        (Family::Bjt, w) => bjt(w),
        (Family::Transistor, w) => mosfet(w).or_else(|| bjt(w)),
        (Family::Diode | Family::Reference, "A" | "ANODE") => Some(Terminal::Anode),
        (Family::Diode | Family::Reference, "K" | "CATHODE") => Some(Terminal::Cathode),
        (Family::Diode, "C" | "-") => Some(Terminal::Cathode),
        (Family::Diode, "+") => Some(Terminal::Anode),
        (Family::Reference, "VZ") => Some(Terminal::Cathode),
        (Family::Reference, "GND") => Some(Terminal::Anode),
        (Family::Reference, "REF" | "VREF") => Some(Terminal::Reference),
        _ => None,
    }?;
    Some((terminal, number))
}

/// The ends that a pin name states: one, or several written together (`K1, K2`, `A1/K2`). `None` when any part of the
/// name says something else.
pub(crate) fn ends(name: &str, family: Family) -> Option<Ends> {
    if let Some(one) = end(name, family) {
        return Some(BTreeSet::from([one]));
    }
    let words: Vec<&str> = name
        .split([',', '/', '&', ' '])
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() < 2 {
        return None;
    }
    words.into_iter().map(|w| end(w, family)).collect()
}

/// Whether two pins have an end in common, whichever transistor or diode it belongs to
pub(crate) fn alike(one: &Ends, other: &Ends) -> bool {
    one.iter().any(|(t, _)| other.iter().any(|(u, _)| t == u))
}

/// The number that all ends of a pin share; `None` for a pin that several transistors or diodes share, or without one
pub(super) fn number(ends: &Ends) -> Option<u32> {
    let numbers: BTreeSet<Option<u32>> = ends.iter().map(|(_, n)| *n).collect();
    match (numbers.first(), numbers.len()) {
        (Some(n), 1) => *n,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_ends() {
        use Terminal::*;
        let read =
            |name: &str, family| ends(name, family).map(|e| e.into_iter().collect::<Vec<_>>());
        for (name, family, wanted) in [
            ("G", Family::Mosfet, vec![(Gate, None)]),
            ("Source", Family::Mosfet, vec![(Source, None)]),
            ("D2", Family::Mosfet, vec![(Drain, Some(2))]),
            ("1G", Family::Mosfet, vec![(Gate, Some(1))]),
            ("C1", Family::Bjt, vec![(Collector, Some(1))]),
            ("C", Family::Diode, vec![(Cathode, None)]),
            (
                "K1, K2",
                Family::Diode,
                vec![(Cathode, Some(1)), (Cathode, Some(2))],
            ),
            (
                "K1/A2",
                Family::Diode,
                vec![(Anode, Some(2)), (Cathode, Some(1))],
            ),
            ("Anode 1", Family::Diode, vec![(Anode, Some(1))]),
            ("n.c.", Family::Diode, vec![(Open, None)]),
            ("VREF", Family::Reference, vec![(Reference, None)]),
        ] {
            assert_eq!(read(name, family), Some(wanted), "{name}");
        }
        for (name, family) in [
            ("G", Family::Diode),
            ("COM", Family::Diode),
            ("", Family::Mosfet),
            ("~", Family::Mosfet),
            ("3", Family::Transistor),
            ("KS", Family::Mosfet),
            ("1G1", Family::Mosfet),
            ("K1/RED", Family::Diode),
        ] {
            assert_eq!(read(name, family), None, "{name}");
        }
    }

    #[test]
    fn shared_pins() {
        let of = |name| ends(name, Family::Diode).unwrap();
        assert!(alike(&of("K1/A2"), &of("K")));
        assert!(!alike(&of("K1"), &of("A1")));
        assert_eq!(number(&of("K1")), Some(1));
        assert_eq!(number(&of("K1/A2")), None);
        assert_eq!(number(&of("K")), None);
    }
}
