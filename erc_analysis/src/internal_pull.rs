//! Internal pulls of known parts: pins a datasheet gives a permanent pull-up or pull-down, so an open pin or a
//! missing external resistor is the part's intended circuit. A small table keyed by library symbol or value text
//! and pin name; extend it from the datasheet, with the table and revision named in `source`.

use erc_model::{Board, PinId};

/// Which way an internal pull holds its pin
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullDirection {
    Up,
    Down,
}

/// A permanent internal pull of one pin
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InternalPull {
    pub direction: PullDirection,
    pub kohm_min: f64,
    pub kohm_max: f64,
    /// The datasheet table the numbers come from
    pub source: &'static str,
}

/// How the pin name of a table row is matched, case-insensitively
enum PinMatch {
    Exact(&'static str),
    Prefix(&'static str),
    Contains(&'static str),
}

struct Row {
    /// Prefixes of the library symbol name or the Value field
    parts: &'static [&'static str],
    pin: PinMatch,
    pull: InternalPull,
}

/// A pull whose resistance the datasheet does not state
const fn unsized_pull(direction: PullDirection, source: &'static str) -> InternalPull {
    InternalPull {
        direction,
        kohm_min: 0.0,
        kohm_max: f64::INFINITY,
        source,
    }
}

static TABLE: &[Row] = &[
    Row {
        parts: &["STM32G0B1", "STM32G0C1"],
        pin: PinMatch::Contains("NRST"),
        pull: InternalPull {
            direction: PullDirection::Up,
            kohm_min: 25.0,
            kohm_max: 55.0,
            source: "DS13560 rev 6 Table 60, RPU on NRST",
        },
    },
    Row {
        parts: &["USB2514"],
        pin: PinMatch::Prefix("PRTPWR"),
        pull: unsized_pull(
            PullDirection::Down,
            "USB2514B datasheet: PRTPWR/BC_EN has an internal pull-down",
        ),
    },
    Row {
        parts: &["STM32H742", "STM32H743", "STM32H753"],
        pin: PinMatch::Contains("NRST"),
        pull: unsized_pull(
            PullDirection::Up,
            "DS12110 rev 11 p. 144, permanent pull-up on NRST",
        ),
    },
    Row {
        parts: &[
            "STM32H723",
            "STM32H725",
            "STM32H730",
            "STM32H733",
            "STM32H735",
        ],
        pin: PinMatch::Contains("NRST"),
        pull: unsized_pull(PullDirection::Up, "RM0468 p. 312, RPU on NRST"),
    },
    Row {
        parts: &["USB2512", "USB2513", "USB2514"],
        pin: PinMatch::Prefix("OCS_N"),
        pull: unsized_pull(
            PullDirection::Up,
            "DS00001692 p. 4 and 12, OCS_N is of type IPU",
        ),
    },
    Row {
        parts: &["USB3315"],
        pin: PinMatch::Exact("ID"),
        pull: unsized_pull(
            PullDirection::Up,
            "USB3315 datasheet p. 29, integrated weak pull-up on ID",
        ),
    },
    Row {
        parts: &["Raspberry_Pi_CM4", "CM4"],
        pin: PinMatch::Prefix("GLOBAL_EN"),
        pull: unsized_pull(
            PullDirection::Up,
            "RP-008168-DS-4 p. 27, GLOBAL_EN is pulled up on the module",
        ),
    },
    Row {
        parts: &["Raspberry_Pi_CM4", "CM4"],
        pin: PinMatch::Prefix("EEPROM_"),
        pull: unsized_pull(
            PullDirection::Up,
            "RP-008168-DS-4 p. 17, EEPROM_nWP is pulled up on the module",
        ),
    },
    Row {
        parts: &["TPD12S016"],
        pin: PinMatch::Prefix("SCL"),
        pull: unsized_pull(
            PullDirection::Up,
            "SLLSE96F p. 15 and 16, internal pull-ups of the DDC lines",
        ),
    },
    Row {
        parts: &["TPD12S016"],
        pin: PinMatch::Prefix("SDA"),
        pull: unsized_pull(
            PullDirection::Up,
            "SLLSE96F p. 15 and 16, internal pull-ups of the DDC lines",
        ),
    },
    Row {
        parts: &["TPD12S016"],
        pin: PinMatch::Exact("HPD_B"),
        // The table gives the typical value only
        pull: unsized_pull(
            PullDirection::Down,
            "SLLSE96F p. 8, internal pull-down of HPD_B, 11 kohm typical",
        ),
    },
    Row {
        parts: &["RP2350"],
        pin: PinMatch::Prefix("SW"),
        pull: unsized_pull(
            PullDirection::Up,
            "RP-008373-DS-4 p. 1335, SWCLK and SWDIO are pulled up from reset",
        ),
    },
];

/// The permanent internal pull of `pin` on a part in the table, if any
pub fn internal_pull(board: &Board, pin: PinId) -> Option<InternalPull> {
    let p = board.pin(pin);
    let part = board.part(p.part);
    let symbol = part.lib_id.rsplit(':').next().unwrap_or("");
    let value = part.field("Value").unwrap_or("");
    let name = p.name.to_ascii_uppercase();
    let starts = |text: &str, prefix: &str| {
        text.get(..prefix.len())
            .is_some_and(|t| t.eq_ignore_ascii_case(prefix))
    };
    TABLE
        .iter()
        .find(|r| {
            r.parts
                .iter()
                .any(|prefix| starts(symbol, prefix) || starts(value, prefix))
                && match r.pin {
                    PinMatch::Exact(s) => name == s,
                    PinMatch::Prefix(s) => name.starts_with(s),
                    PinMatch::Contains(s) => name.contains(s),
                }
        })
        .map(|r| r.pull)
}
