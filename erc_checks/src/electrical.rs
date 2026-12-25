//! What the board does to its parts and pins, as the checks work it out, for a view that shows it beside the ratings:
//! the high level that each driver gives each input, and the voltage across each two-terminal part.

use crate::Ctx;
use crate::component::working_voltage;
use crate::lvl::level_links::{Driver, rail};
use erc_model::{Fact, NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// What a circuit does to its parts and pins
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Electrical {
    /// The high levels at the inputs, those of one input after each other
    pub levels: Vec<InputLevel>,
    /// The supply that the levels of a logic pin refer to, for the pins in `levels`
    pub supplies: BTreeMap<PinId, Supply>,
    /// The working voltage of the fitted two-terminal parts between nets of known voltage
    pub across: BTreeMap<PartId, Across>,
}

/// The high level at an input from one of its drivers
#[derive(Clone, Debug, PartialEq)]
pub struct InputLevel {
    pub driver: LevelDriver,
    pub receiver: PinId,
    /// The unloaded high level at the input, V
    pub volts: f64,
    /// The resistance the input sees it through, Ω
    pub ohms: f64,
}

/// What sets the high level of a line
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LevelDriver {
    /// An output at its supply
    Pin(PinId),
    /// Pull-up resistors alone, to these rails
    PullUp(BTreeSet<NetId>),
}

/// The supply of a pin's levels
#[derive(Clone, Debug, PartialEq)]
pub struct Supply {
    pub net: NetId,
    pub volts: f64,
}

/// The voltage across a part
#[derive(Clone, Debug, PartialEq)]
pub struct Across {
    /// The highest, V, with what it was read from
    pub volts: Fact<f64>,
    /// How it is known (`+5V (5 V) to GND (0 V)`)
    pub how: String,
}

impl Electrical {
    /// What the checks know of the circuit
    pub fn of(cx: &Ctx) -> Electrical {
        let levels: Vec<InputLevel> = cx
            .level_links()
            .iter()
            .map(|link| InputLevel {
                driver: match &link.driver {
                    Driver::Pin { pin, .. } => LevelDriver::Pin(*pin),
                    Driver::PullUp { rails } => LevelDriver::PullUp(rails.clone()),
                },
                receiver: link.receiver,
                volts: link.volts,
                ohms: link.ohms,
            })
            .collect();
        let ends = levels.iter().flat_map(|level| {
            let driver = match level.driver {
                LevelDriver::Pin(pin) => Some(pin),
                LevelDriver::PullUp(_) => None,
            };
            driver.into_iter().chain([level.receiver])
        });
        let pins: BTreeSet<PinId> = ends.collect();
        let supplies = pins.into_iter().filter_map(|pin| {
            let rail = rail(cx, pin)?;
            let (net, volts) = (rail.net, rail.volts);
            Some((pin, Supply { net, volts }))
        });
        let across = cx.view().fitted_components().filter_map(|part| {
            let working = working_voltage(cx, part)?;
            let volts = Fact::new(working.volts, working.source);
            let how = working.how;
            Some((part, Across { volts, how }))
        });
        Electrical {
            supplies: supplies.collect(),
            across: across.collect(),
            levels,
        }
    }
}
