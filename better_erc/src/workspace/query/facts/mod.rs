//! What is known of one item beyond its row in a list: the ratings of a part, what a pin can do and takes, the levels
//! and pulls of a net, what a drawn thing shows. Each query is about one item, for a panel that shows it in full.

mod bus;
mod circuit;
mod drawn;
mod logic;
mod mention;
mod net;
mod part;
mod pin;
mod sheet;

pub use bus::{BusFacts, BusMember};
pub use circuit::{CircuitFacts, CircuitPicture, NoCircuit, WayFact, WayState};
pub use drawn::{DrawnFacts, LabelFacts, LabelPlace, LineFacts};
pub use logic::{LogicLevels, OutputLevel};
pub use net::{DriverFact, LineLevel, NetFacts, PullFact, PullSide, SeriesFact};
pub use part::{OnBoard, PartFacts, Rating, RoleFact};
pub use pin::{PinFacts, PinSupply};
pub use sheet::{PageFacts, SheetFacts, SheetPinFacts};

use erc_analysis::value::format_si;
use erc_model::Unit;

/// A number in the unit of a part file or a parameter (`100 nF`, `125 °C`, `0.5`)
fn quantity(value: f64, unit: &str) -> String {
    let si = match unit {
        "V" => Unit::Volt,
        "A" => Unit::Ampere,
        "W" => Unit::Watt,
        "F" => Unit::Farad,
        "H" => Unit::Henry,
        "Hz" => Unit::Hertz,
        "Ω" => Unit::Ohm,
        _ => {
            // Four digits: a part file has no more, and `0.1 + 0.2` shows none of its noise
            let digits = (value * 1e4).round() / 1e4;
            let shown = if digits == 0.0 { value } else { digits };
            return format!("{shown} {unit}").trim_end().to_owned();
        }
    };
    format_si(value, si)
}

/// A key of a part file as words (`rated_voltage`: `Rated voltage`)
fn title(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quantity_has_its_unit() {
        assert_eq!(quantity(1e-7, "F"), "100 nF");
        assert_eq!(quantity(125.0, "°C"), "125 °C");
        assert_eq!(quantity(0.30000000000000004, ""), "0.3");
        assert_eq!(quantity(2e-6, "T/A"), "0.000002 T/A");
    }

    #[test]
    fn a_key_reads_as_words() {
        assert_eq!(title("rated_voltage"), "Rated voltage");
        assert_eq!(title(""), "");
    }
}
