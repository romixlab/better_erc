mod damage;
mod edits;
mod evolution;
mod newer;
mod old;
mod roundtrip;

use circuit_model::Library;

/// The library of a text form.
fn library(text: &str) -> Library {
    circuit_model::text::read(text)
        .unwrap_or_else(|e| panic!("{e}\n{text}"))
        .library
}

const CHIPS: &str = include_str!("../../../circuit_model/tests/data/chips.toml");
const EVERYTHING: &str = include_str!("../../../circuit_model/tests/data/everything.toml");
