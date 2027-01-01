//! `WIRE` - Connectivity hygiene

mod bus_names;
mod label_ties;
mod pin_point;
mod wire_1;
mod wire_10;
mod wire_11;
mod wire_12;
mod wire_13;
mod wire_14;
mod wire_15;
mod wire_16;
mod wire_17;
mod wire_18;
mod wire_19;
mod wire_2;
mod wire_3;
mod wire_4;
mod wire_5;
mod wire_6;
mod wire_7;
mod wire_8;
mod wire_9;

pub(crate) use wire_8::undecided_pins;
pub(crate) use wire_14::inverted_output;
#[cfg(feature = "import")]
pub(crate) use wire_19::{REPORTS as KICAD_REPORTS, RUN as KICAD_RUN};

/// Whether a pin's name says that nothing connects inside: `NC`, `N.C.`, `DNC`, `NC3`. On a switch or relay, which has
/// a `COM` or `NO` pin too, `NC` is the closed contact.
pub(crate) fn names_no_connect(b: &erc_model::Board, pin: erc_model::PinId) -> bool {
    let stem = |name: &str| {
        let name = name.to_uppercase().replace('.', "");
        name.trim_end_matches(|c: char| c.is_ascii_digit())
            .to_owned()
    };
    let p = b.pin(pin);
    matches!(stem(&p.name).as_str(), "NC" | "DNC")
        && !b
            .part(p.part)
            .pins
            .iter()
            .any(|q| matches!(stem(&b.pin(*q).name).as_str(), "COM" | "NO"))
}
