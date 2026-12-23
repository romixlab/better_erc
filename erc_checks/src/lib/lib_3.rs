//! `LIB-3` MOSFET symbol pins not named G/D/S

use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Lib3;

static META: CheckMeta = CheckMeta {
    id: "LIB-3",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

/// What a pin name says the pin is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Terminal {
    Gate,
    Source,
    Drain,
}

/// The terminal a pin name gives, with the number of the transistor in a package of several: `G`, `GATE`, `S1`
fn terminal(name: &str) -> Option<(Terminal, &str)> {
    let word = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let terminal = match word.to_ascii_uppercase().as_str() {
        "G" | "GATE" => Terminal::Gate,
        "S" | "SOURCE" => Terminal::Source,
        "D" | "DRAIN" => Terminal::Drain,
        _ => return None,
    };
    Some((terminal, &name[word.len()..]))
}

/// Whether the names tell gate, source and drain of every transistor apart: each gate has a source and a drain with
/// its number, or one that either side leaves without a number (a drain that two transistors share)
fn tells_apart(names: &[&str]) -> bool {
    let pins: Vec<(Terminal, &str)> = names.iter().filter_map(|n| terminal(n)).collect();
    let numbers = |of: Terminal| pins.iter().filter(move |(t, _)| *t == of).map(|(_, n)| *n);
    let has = |of: Terminal, number: &str| {
        numbers(of).any(|n| n == number || n.is_empty() || number.is_empty())
    };
    let gated = |of: Terminal| numbers(of).all(|n| has(Terminal::Gate, n));
    numbers(Terminal::Gate).next().is_some()
        && numbers(Terminal::Gate).all(|n| has(Terminal::Source, n) && has(Terminal::Drain, n))
        && gated(Terminal::Source)
        && gated(Terminal::Drain)
}

impl Check for Lib3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        cx.components()
            .filter(|p| classes.get(*p).is_mosfet())
            .filter_map(|p| {
                let part = b.part(p);
                let names: Vec<&str> = part.pins.iter().map(|q| b.pin(*q).name.as_str()).collect();
                if tells_apart(&names) {
                    return None;
                }
                let shown: Vec<String> = part
                    .pins
                    .iter()
                    .map(|q| {
                        let pin = b.pin(*q);
                        if pin.name.is_empty() {
                            format!("{} unnamed", pin.number)
                        } else {
                            format!("{} {}", pin.number, pin.name)
                        }
                    })
                    .collect();
                let class = classes.fact(p);
                Some(
                    cx.finding(&META)
                        .part(p)
                        .message(format!(
                            "MOSFET {} ({}): pins not named G, D and S ({})",
                            part.designator,
                            part.lib_id,
                            shown.join(", ")
                        ))
                        .fact("class", class.value.name(), class.source.clone())
                        .fix("use a symbol with named pins in the package's order, or name them in the library")
                        .build(),
                )
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib3));

#[cfg(test)]
mod tests {
    use super::tells_apart;

    #[test]
    fn numbered_names() {
        for right in [
            &["G", "S", "D"][..],
            &["gate", "Source", "Drain"],
            &["S1", "G1", "D2", "S2", "G2", "D1"],
            &["G1", "S1", "G2", "S2", "D"],
            &["G", "S1", "S2", "S3", "D1", "D2"],
        ] {
            assert!(tells_apart(right), "{right:?}");
        }
        for wrong in [
            &["1", "2", "3"][..],
            &["G", "S"],
            &["S1", "D1"],
            &["S1", "G1", "D1", "S2", "G2", "3"],
            &["S1", "G1", "D1", "S2", "5", "D2"],
        ] {
            assert!(!tells_apart(wrong), "{wrong:?}");
        }
    }

    #[test]
    fn unnamed_pins() {
        // Q2's pins are G, S, D and Q3's S1, G1, D2, S2, G2, D1; Q4 has a pin 3 for the second drain. U1 is a
        // photorelay, whose description names a MOSFET
        assert_eq!(
            crate::testing::fingerprints(&super::Lib3, "lib-3_mosfet_pin_names"),
            ["LIB-3:part Q1", "LIB-3:part Q4"]
        );
    }
}
