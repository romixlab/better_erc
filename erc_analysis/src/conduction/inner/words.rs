//! What a circuit says of an edge, in words for a finding, a trace step or a panel.

use super::{InnerEdge, Kind, When};
use crate::value::format_si;
use erc_model::{PinId, Unit};

impl When {
    /// The condition after `while`: `EN is high and VCCA has its supply`; empty for always
    pub fn words(&self, name: &dyn Fn(PinId) -> String) -> String {
        let list = |terms: &[When], word: &str| {
            let one = |term: &When| match term {
                When::All(_) | When::Any(_) => format!("({})", term.words(name)),
                _ => term.words(name),
            };
            terms.iter().map(one).collect::<Vec<_>>().join(word)
        };
        match self {
            When::Always => String::new(),
            When::High(pin) => format!("{} is high", name(*pin)),
            When::Low(pin) => format!("{} is low", name(*pin)),
            When::Powered(pin) => format!("{} has its supply", name(*pin)),
            When::Unpowered(pin) => format!("{} has no supply", name(*pin)),
            When::Joined(pins) => {
                let names: Vec<String> = pins.iter().map(|p| name(*p)).collect();
                format!("{} are joined", names.join(" and "))
            }
            When::All(terms) => list(terms, " and "),
            When::Any(terms) if terms.is_empty() => "nothing makes it".to_owned(),
            When::Any(terms) => list(terms, " or "),
            When::NotKnown(why) => format!("something not known holds: {why}"),
        }
    }
}

impl InnerEdge {
    /// The way in words: `switch, 278 mΩ, closed while VPWR has its supply`
    pub fn words(&self, name: &dyn Fn(PinId) -> String) -> String {
        let mut out = vec![self.names()];
        let shown = |figure: &erc_model::part_data::Figure, unit| {
            let value = figure.typ.or(figure.max).or(figure.min)?;
            Some(format_si(value, unit))
        };
        out.extend(self.ohms.as_ref().and_then(|f| shown(f, Unit::Ohm)));
        out.extend(self.volts.as_ref().and_then(|f| shown(f, Unit::Volt)));
        let while_ = self.when.words(name);
        if !while_.is_empty() {
            let does = match self.kind {
                Kind::Contact => "closed",
                Kind::Buffer { both_ways: false } => "drives",
                Kind::Buffer { both_ways: true } => "drives one way or the other",
                Kind::Resistor | Kind::Diode | Kind::Clamp => "there",
            };
            out.push(format!("{does} while {while_}"));
        }
        out.join(", ")
    }
}
