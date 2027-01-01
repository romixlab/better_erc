//! What the part database (CFG-5) holds about a part: the figures, pins and required networks its datasheet
//! states. The types only; `erc_parts::db` reads the files and matches a board's parts against them.
//!
//! Every number names the document it was read from. A figure the datasheet does not state is absent, never a guess.

use crate::part_circuit::PartCircuit;
use crate::passive::{DielectricClass, ParamKind, PassiveParam, PassiveValue, Technology};
use crate::{PartClass, PartId, PinId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A datasheet figure in SI base units, with the place it was read at
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Figure {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typ: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Document, table and page (`SLVSAG6 rev D table 6.5 p. 6`)
    pub doc: String,
}

/// A voltage limit or threshold of a pin
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Volts against the part's ground
    Volts(f64),
    /// A share of the pin's supply (0.7 of VDD)
    OfSupply(f64),
    /// Volts above the pin's supply (VDD + 0.3 V)
    AboveSupply(f64),
}

impl Level {
    /// The level in volts at a supply voltage; `None` when it needs a supply that is not known
    pub fn volts(self, supply: Option<f64>) -> Option<f64> {
        match self {
            Level::Volts(v) => Some(v),
            Level::OfSupply(k) => supply.map(|s| s * k),
            Level::AboveSupply(d) => supply.map(|s| s + d),
        }
    }
}

/// What an open pin does, by the datasheet
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhenOpen {
    /// Allowed: the part holds the pin itself or ignores it
    Allowed,
    /// The datasheet forbids it
    Forbidden,
    /// The datasheet asks for it: the pin must not be connected
    Required,
}

/// Which way an internal pull holds a pin
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullSide {
    Up,
    Down,
}

/// A pull inside the part
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InnerPull {
    pub side: PullSide,
    /// Ohms; absent where the datasheet gives a current or no number
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ohms: Option<Figure>,
    pub doc: String,
}

/// What a pin does from power-up until firmware sets it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetState {
    HighZ,
    Low,
    High,
    PullUp,
    PullDown,
    Analog,
}

/// How an output drives its line
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputType {
    PushPull,
    /// Only pulls low: the line needs a pull-up
    OpenDrain,
}

/// The level a strap pin is read at
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrapLevel {
    Low,
    High,
}

impl StrapLevel {
    pub fn name(self) -> &'static str {
        match self {
            StrapLevel::Low => "low",
            StrapLevel::High => "high",
        }
    }
}

impl From<PullSide> for StrapLevel {
    /// The level a pull holds an otherwise open pin at
    fn from(side: PullSide) -> StrapLevel {
        match side {
            PullSide::Up => StrapLevel::High,
            PullSide::Down => StrapLevel::Low,
        }
    }
}

/// What a strap pin sets, where a check reads it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrapSets {
    /// This bit of an Ethernet PHY's MDIO address, 1 when the pin is high
    PhyAddress(u8),
    /// The RMII interface in place of MII, at this level
    Rmii(StrapLevel),
    /// The PHY gives the 50 MHz RMII reference clock instead of taking it, at this level
    RefClkOut(StrapLevel),
    /// The part starts with nothing set up and waits for a controller to configure it over a bus, at this level
    HostConfig(StrapLevel),
}

/// A pin whose level at reset configures the part
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strap {
    /// Absent for a setting no check reads
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sets: Option<StrapSets>,
    /// The pin drives an LED after reset, active low when it was strapped high and active high when strapped low
    #[serde(default)]
    pub led_follows: bool,
    /// The datasheet asks for an external resistor when the pin is connected to a load, whatever the internal pull
    #[serde(default)]
    pub resistor_with_load: bool,
    /// The voltages a strap of more than two levels is read at, lowest first; empty for a plain high or low
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<StrapWindow>,
    /// The level at which the part does not start as a finished board needs it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrong: Option<WrongLevel>,
}

/// The level of a strap that is only for service, or for another supply than the part has
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrongLevel {
    pub level: StrapLevel,
    /// What it does, as the end of a sentence: `the chip starts its ROM bootloader instead of the flash`
    pub effect: String,
    /// It starts the ROM bootloader, so something on the board should be able to set it
    #[serde(default)]
    pub starts_rom: bool,
    /// The fuse that, once burned, sets in place of the pin what the pin sets as delivered: `EFUSE_SDIO_FORCE`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overridden_by: Option<String>,
}

/// The range of voltages at a strap pin that the part reads as one mode, as shares of the pin's supply
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrapWindow {
    pub min: f64,
    pub max: f64,
}

/// Which way an Ethernet PHY's pin carries the 50 MHz RMII reference clock
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefClkPin {
    In,
    Out,
}

/// One line of an LVDS receiver's input pair
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LvdsInput {
    /// The other line's pin, by name
    pub pair: String,
    /// The resistor the datasheet asks for between the two lines, ohms; absent when the part has it inside
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub termination: Option<Figure>,
}

/// What the datasheet says of DC at an RF pin
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RfDc {
    /// The part has the series capacitor inside: the pin takes a DC voltage, up to its `abs_max`
    Blocked,
    /// The pin needs a series capacitor on the board
    MustBlock,
    /// The pin needs a series capacitor on the board, or a line at 0 V
    BlockOrZero,
    /// The part takes its supply through the pin, over a choke, and the signal goes on through a series capacitor
    Supplied,
}

/// How long a reset input has to stay low after the supplies are valid
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResetHold {
    /// Seconds
    pub seconds: f64,
    /// The highest voltage at which the rising input ends the reset, volts
    pub released_at: f64,
    pub doc: String,
}

/// The datasheet facts of some pins of a part
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinData {
    /// Pin names as the datasheet writes them, compared without case, overbars and decoration
    pub names: Vec<String>,
    /// The part's own supply pin the levels refer to, by name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<String>,
    /// Absolute maximum against ground
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abs_max: Option<Level>,
    /// The highest voltage of the recommended operating range
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operating_max: Option<Level>,
    /// The lowest voltage of the recommended operating range, for a supply pin
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operating_min: Option<Level>,
    /// Lowest input voltage guaranteed to read high
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vih: Option<Level>,
    /// Highest input voltage guaranteed to read low
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vil: Option<Level>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when_open: Option<WhenOpen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<InnerPull>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset: Option<ResetState>,
    /// From reset until firmware sets it up the pin is an input that is read, with nothing inside to hold it: left open
    /// it may draw current
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_input: Option<bool>,
    /// Input safe with the part's supply off (Ioff, fail-safe)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_safe: Option<bool>,
    /// A setting of the part exchanges this pin with the other line of its differential pair
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polarity_swap: Option<bool>,
    /// The pin is read at reset to configure the part
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strap: Option<Strap>,
    /// A reset that the datasheet wants held until every supply of the part is valid
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_until_powered: Option<bool>,
    /// How long the datasheet wants this reset held after the supplies are valid
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_hold: Option<ResetHold>,
    /// The chip select of the memory a boot ROM starts the part from, where it has no flash of its own
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot_select: Option<bool>,
    /// A Type-C CC pin that shows Rd to the port while the part has no supply
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dead_battery_rd: Option<bool>,
    /// The switching node of a converter that is not synchronous: it needs a rectifier diode outside the part
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_rectifier: Option<bool>,
    /// The pin takes or gives an Ethernet PHY's 50 MHz RMII reference clock
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rmii_ref_clk: Option<RefClkPin>,
    /// The current that the pin drives into its own network: the reference current of a SET pin, the charge current of
    /// a soft-start or timing capacitor. A magnitude, with its spread as `min` and `max`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_current: Option<Figure>,
    /// The voltage that a ramp on the pin has to reach, V
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_end: Option<f64>,
    /// The current that the pin draws while it alone keeps the part's clock or memory alive (VBAT)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_current: Option<Figure>,
    /// The highest leakage current, into or out of the pin, while it reads or is off, A
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leakage: Option<f64>,
    /// The highest current the pin sinks with its low level still at 0.4 V or less, A
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sink_current: Option<f64>,
    /// The absolute maximum of the pin's output current, sunk or sourced, A
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_max: Option<f64>,
    /// `false` when the datasheet rules the pin out as a current source, such as for an LED
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_source: Option<bool>,
    /// How the pin drives its line, where its name or the symbol's pin type says it wrong or not at all
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<OutputType>,
    /// `true` for an output that tells of a fault of the part, whatever its name; `false` for a pin whose name only
    /// reads like one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fault_output: Option<bool>,
    /// The raised low that an I2C bus buffer drives on the pin, typically, to tell it from a low of another part: it
    /// takes no level as high as this for a low of its bus
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_low: Option<Level>,
    /// The pin is one line of an LVDS receiver's input
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lvds_input: Option<LvdsInput>,
    /// What the datasheet says of DC at an RF pin
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rf_dc: Option<RfDc>,
    /// What the maker says of a capacitor on a reset input, where the usual one straight on the pin is wrong
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_capacitor: Option<ResetCapacitor>,
    /// The level at which the JTAG port of the part works: a pin that turns the port on, or another use of its pins
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jtag_level: Option<StrapLevel>,
    /// What has to be so in the design inside the part for `jtag_level` to count, as it reads after "if"; without it
    /// the level always counts
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jtag_level_if: Option<String>,
    /// What the pin has to do with a restart of the whole board
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restart: Option<RestartPin>,
    /// The line of a flash controller's port that the pin is
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flash_port: Option<FlashPortPin>,
    /// The longest rise or fall time that the datasheet allows at the input, s. An input with hysteresis that takes any
    /// edge has none
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_time_max: Option<f64>,
    /// The slowest edge that the datasheet allows at the input, in seconds per volt, where one figure holds for every
    /// supply voltage of the part
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_rate_max: Option<f64>,
    /// The same where the figure depends on the supply voltage of the input, lowest supply first
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edge_rates: Vec<EdgeRate>,
    /// What it takes to change the level that a bus-hold circuit keeps on the input, lowest supply first
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bus_hold: Vec<BusHold>,
    /// The level that an output takes while the side of its input has no supply or its input is open
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_lost: Option<StrapLevel>,
    /// The highest leakage current above 85 °C, up to the temperature that `doc` names, A
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leakage_hot: Option<f64>,
    /// The pin whose voltage is the full scale of this ADC input, by name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adc_reference: Option<String>,
    /// From power-up until firmware loads the part the output is high or low by chance
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random_at_power_up: Option<bool>,
    /// A pulse that the pin drives while the part powers up
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_up_glitch: Option<Glitch>,
    /// The active level of a control or status signal, where the name of the pin does not show it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<ActiveLevel>,
    /// `false` for a clock input whose maker does not allow a clock with spread spectrum
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spread_clock: Option<bool>,
    /// Document, table and page of everything above that names none
    pub doc: String,
}

/// The part a pin takes in a restart of a processor and everything around it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestartPin {
    /// The power-on reset input of a processor, which resets nothing else on the board
    ProcessorReset,
    /// An output of a processor's watchdog
    WatchdogOutput,
    /// A reset input of a power manager, which can switch the supplies it makes off and on again
    PowerCycleInput,
    /// The input of a power manager for the processor's watchdog, which can do the same
    WatchdogInput,
}

/// A line of a flash controller's port beside its data and select lines
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlashPortPin {
    /// The port, as the datasheet names it: its lines have the same name here
    pub port: String,
    pub line: FlashPortLine,
}

/// What a pin of a flash controller's port does
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlashPortLine {
    Clock,
    /// Takes the data strobe of the flash memory, or the clock that comes back over the board
    Strobe,
    /// Gives the clock that goes back to the strobe pin over the board
    LoopbackClock,
}

/// The slowest edge that an input takes from one supply voltage up
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EdgeRate {
    /// The lowest supply voltage of the input that the limit holds for, V. It holds up to the next row
    pub from: f64,
    /// The slowest edge, seconds per volt
    pub rate: f64,
}

/// The overdrive of a bus-hold circuit at one supply voltage
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusHold {
    /// The highest supply voltage of the input that the current holds for, V
    pub supply: f64,
    /// The current that certainly changes the level, sunk or sourced, A
    pub amps: f64,
}

/// The pads of a switch that are one contact inside it, whether it is pressed or not
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JoinedPads {
    /// The pad numbers of each contact
    pub groups: Vec<Vec<String>>,
    pub doc: String,
}

/// Where the capacitor of a reset input goes that takes none straight on the pin
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetCapacitor {
    /// On the far side of a series resistor: a programmer has to move the pin fast
    BehindResistor,
    /// Nowhere: the input needs a fast edge
    None,
}

/// The kind of part a required network is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequiredKind {
    Capacitor,
    Resistor,
    Inductor,
    /// A direct connection
    Tie,
}

/// Where the far end of a required part goes
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequiredTo {
    Ground,
    /// Any rail
    Supply,
    /// Another pin of the same part, by name
    Pin(String),
}

/// A part the datasheet requires at a pin (a bootstrap capacitor, an RBIAS resistor, a VCAP capacitor)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Required {
    /// Pin names, any of them
    pub pins: Vec<String>,
    pub kind: RequiredKind,
    pub to: RequiredTo,
    /// The allowed value, in farads, ohms or henries; absent for a tie
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Figure>,
    /// The circuit works without the part: only what is fitted there has to be right
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// What kind of part it has to be
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub select: Vec<Selection>,
    pub doc: String,
}

/// What a datasheet asks of the passive at a pin beside its value: one parameter, and the values it may have
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub param: PassiveParam,
    /// The least the parameter may be, in its unit
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// The most it may be: in its unit, a tolerance in percent and a temperature coefficient in ppm/K
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// The words it may have. A dielectric also takes `class1` to `class3`; `tantalum` and `film` stand for every kind
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub any: Vec<String>,
    /// The words it must not have, written like those of `any`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not: Vec<String>,
    /// The datasheet recommends it and does not ask for it
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prefer: bool,
    /// Holds only on a board whose `[intent]` states this key
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
    /// The datasheet's own words
    pub says: String,
    pub doc: String,
}

/// Whether the word of a passive is the one a selection writes; `None` when the passive's word is too general to tell
fn word_is(param: PassiveParam, has: &str, wanted: &str) -> Option<bool> {
    match param {
        PassiveParam::Dielectric => {
            let class = match wanted {
                "class1" => DielectricClass::Class1,
                "class2" => DielectricClass::Class2,
                "class3" => DielectricClass::Class3,
                _ => {
                    return Some(crate::passive::dielectric_code(wanted).eq_ignore_ascii_case(has));
                }
            };
            DielectricClass::of(has).map(|c| c == class)
        }
        PassiveParam::Technology => {
            let (has, wanted) = (Technology::from_name(has)?, Technology::from_name(wanted)?);
            match (has, wanted) {
                _ if has == wanted => Some(true),
                (_, Technology::Tantalum) => Some(has.is_tantalum()),
                (_, Technology::Film) => Some(has.is_film_capacitor()),
                (Technology::Tantalum, _) if wanted.is_tantalum() => None,
                (Technology::Film, _) if wanted.is_film_capacitor() => None,
                _ => Some(false),
            }
        }
        _ => Some(has.eq_ignore_ascii_case(wanted)),
    }
}

impl Selection {
    /// Whether a passive with this value of the parameter meets the selection; `None` when the value does not tell.
    /// `nominal` is the passive's main value, for a tolerance that is not in percent.
    pub fn met_by(&self, value: &PassiveValue, nominal: Option<f64>) -> Option<bool> {
        match value {
            PassiveValue::Word(has) => {
                let are = |words: &[String]| -> Vec<Option<bool>> {
                    words.iter().map(|w| word_is(self.param, has, w)).collect()
                };
                let (any, not) = (are(&self.any), are(&self.not));
                if not.contains(&Some(true)) {
                    return Some(false);
                }
                if not.contains(&None) {
                    return None;
                }
                if any.is_empty() || any.contains(&Some(true)) {
                    return Some(true);
                }
                (!any.contains(&None)).then_some(false)
            }
            PassiveValue::Number(n) => Some(self.takes(*n)),
            PassiveValue::Band(band) => {
                let amount = match self.param {
                    PassiveParam::Tolerance => band.percent(nominal)?,
                    _ => band.widest(),
                };
                Some(self.takes(amount))
            }
            PassiveValue::Flag(_) => None,
        }
    }

    /// Whether a number lies within the bounds, up to rounding noise
    fn takes(&self, n: f64) -> bool {
        const NOISE: f64 = 1e-6;
        self.min.is_none_or(|min| n >= min * (1.0 - NOISE))
            && self.max.is_none_or(|max| n <= max * (1.0 + NOISE))
    }

    /// `0.1 to 1 Ω`, `at most 25 ppm/K`, `C0G or X7R`, `not class2`: the values it takes, in words
    pub fn wanted(&self) -> String {
        let unit = match self.param.kind() {
            ParamKind::Number(unit) => unit,
            ParamKind::Band if self.param == PassiveParam::Tolerance => "%",
            ParamKind::Band => "ppm/K",
            _ => "",
        };
        let words = |words: &[String]| {
            let shown: Vec<&str> = words
                .iter()
                .map(|w| match w.as_str() {
                    "class1" => "class 1",
                    "class2" => "class 2",
                    "class3" => "class 3",
                    w if self.param == PassiveParam::Technology => {
                        Technology::from_name(w).map_or(w, |t| t.describe())
                    }
                    w => w,
                })
                .collect();
            shown.join(" or ")
        };
        let mut out = Vec::new();
        match (self.min, self.max) {
            (Some(min), Some(max)) => out.push(format!("{min} to {max} {unit}")),
            (Some(min), None) => out.push(format!("at least {min} {unit}")),
            (None, Some(max)) => out.push(format!("at most {max} {unit}")),
            (None, None) => {}
        }
        if !self.any.is_empty() {
            out.push(words(&self.any));
        }
        if !self.not.is_empty() {
            out.push(format!("not {}", words(&self.not)));
        }
        out.join(", ")
    }

    /// What is wrong with it as written; `None` for one a check can judge
    pub fn mistake(&self) -> Option<String> {
        let numbers = self.min.is_some() || self.max.is_some();
        let words = !self.any.is_empty() || !self.not.is_empty();
        if self.says.trim().is_empty() {
            return Some("`says` is empty".to_owned());
        }
        if [self.min, self.max]
            .into_iter()
            .flatten()
            .any(|n| !n.is_finite() || n < 0.0)
        {
            return Some("a bound is not a number of zero or more".to_owned());
        }
        if self.min.zip(self.max).is_some_and(|(min, max)| min > max) {
            return Some("`min` is above `max`".to_owned());
        }
        let known = |word: &str| match self.param {
            PassiveParam::Dielectric => {
                matches!(word, "class1" | "class2" | "class3")
                    || DielectricClass::of(word).is_some()
            }
            _ => self
                .param
                .check(PassiveValue::Word(word.to_owned()))
                .is_ok(),
        };
        match self.param.kind() {
            ParamKind::Flag => Some("a yes or no is not selected by".to_owned()),
            ParamKind::Number(_) if words || !numbers => {
                Some("this parameter takes `min` and `max`".to_owned())
            }
            ParamKind::Band if words || self.min.is_some() || self.max.is_none() => {
                Some("this parameter takes `max`".to_owned())
            }
            ParamKind::Word(_) | ParamKind::Text if numbers || !words => {
                Some("this parameter takes `any` and `not`".to_owned())
            }
            ParamKind::Word(_) | ParamKind::Text => self
                .any
                .iter()
                .chain(&self.not)
                .find(|w| !known(w))
                .map(|w| format!("unknown word `{w}`")),
            ParamKind::Number(_) | ParamKind::Band => None,
        }
    }
}

/// A resistor to ground that a strap pin of an I2C address is read by
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressResistor {
    pub ohms: f64,
    /// What it adds to the address
    pub adds: u8,
}

/// A pin that sets a share of an I2C address: what each connection the datasheet lists adds to it
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressStrap {
    pub pin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<u8>,
    /// Connected to the part's own SDA
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sda: Option<u8>,
    /// Connected to the part's own SCL
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scl: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resistors: Vec<AddressResistor>,
}

impl AddressStrap {
    /// Every share the pin can add
    pub fn shares(&self) -> impl Iterator<Item = u8> + '_ {
        [self.low, self.high, self.open, self.sda, self.scl]
            .into_iter()
            .flatten()
            .chain(self.resistors.iter().map(|r| r.adds))
    }
}

/// The buses that an I2C multiplexer or switch connects to its own
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct I2cChannels {
    /// The clock and the data pin of each channel
    pub pins: Vec<[String; 2]>,
    /// Several channels can be on at the same time: a switch, not a multiplexer
    pub together: bool,
    pub doc: String,
}

/// How a part answers on the I2C bus of its SCL and SDA pins, by 7-bit addresses
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct I2cData {
    /// The address with nothing added by the strap pins
    pub address: u8,
    /// How many addresses in a row the part answers to
    #[serde(default = "one")]
    pub count: u8,
    /// Addresses that all parts of the type answer to besides their own, as delivered
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<u8>,
    #[serde(default, rename = "strap", skip_serializing_if = "Vec::is_empty")]
    pub straps: Vec<AddressStrap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<I2cChannels>,
    /// Whether the part holds SCL low to make the controller wait (clock stretching)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretches: Option<Behaviour>,
    pub doc: String,
}

fn one() -> u8 {
    1
}

/// What the card-detect contact of a memory card socket closes to
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectSwitch {
    /// The socket's metal shell
    Shell,
    /// A second contact of its own
    Contact,
}

/// The card-detect switch of a memory card socket
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardDetect {
    pub closes_to: DetectSwitch,
    /// How many solder pads the one contact has, for a switch to the shell
    #[serde(default = "one")]
    pub pads: u8,
    /// Whether the switch is closed with a card in the socket, and open without one; `false` for the reverse
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_with_card: Option<bool>,
    pub doc: String,
}

/// Where a radio module's RF signal goes
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleAntenna {
    /// To an antenna on the module
    Onboard,
    /// To a coaxial connector on the module
    Connector,
    /// To a pin, for an antenna on the board
    Pin,
}

/// The antenna of a radio module's part number
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadioData {
    pub antenna: ModuleAntenna,
    /// The RF pins of the module and of the variants that share its symbol, by name
    pub ports: Vec<String>,
    pub doc: String,
}

/// Peripherals of an MCU that share a resource, so that only one of them runs at a time
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exclusive {
    /// As the vendor's pin data names them: `USB`, `CAN`
    pub peripherals: Vec<String>,
    /// What they share, to read after "share": `one 512-byte SRAM`
    pub share: String,
    pub doc: String,
}

/// Whether a gate driver has the diode that charges its bootstrap capacitor
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BootstrapDiode {
    /// Inside the driver
    Internal,
    /// The datasheet asks for one on the board
    External,
}

/// A high side of a gate driver that is supplied from a bootstrap capacitor
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BootstrapSupply {
    /// The supply pin of the high side (HB, VB, BOOT), by name
    pub pin: String,
    /// The pin at the source of the high-side transistor, where the capacitor returns (HS, VS), by name
    pub switch: String,
    pub diode: BootstrapDiode,
    pub doc: String,
}

/// What a gate driver IC drives and how its high sides are supplied
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateDriver {
    /// The output pins that drive a gate, by name
    pub outputs: Vec<String>,
    /// The input pins that turn an output on while high, by name
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_high: Vec<String>,
    /// The input pins that turn an output on while low, by name
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_low: Vec<String>,
    /// One for each high side that needs a bootstrap capacitor
    #[serde(default, rename = "bootstrap", skip_serializing_if = "Vec::is_empty")]
    pub bootstraps: Vec<BootstrapSupply>,
    pub doc: String,
}

/// The lead of the battery that a fuel gauge measures the current in
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SenseLeg {
    /// The positive lead, between the battery and the load
    HighSide,
    /// The return, between the battery's negative terminal and the ground of the board
    LowSide,
}

/// How a battery fuel gauge measures the current through an external sense resistor
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelGauge {
    /// The sense input at the battery's end of the resistor (SRP), by name
    pub battery_pin: String,
    /// The sense input at the other end (SRN), by name
    pub load_pin: String,
    pub leg: SenseLeg,
    pub doc: String,
}

/// A current that falls with a resistor: `amps_at_1k` × (1000 Ω / R)^`power`
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResistorCurrent {
    pub amps_at_1k: f64,
    #[serde(default = "proportional")]
    pub power: f64,
}

fn proportional() -> f64 {
    1.0
}

impl ResistorCurrent {
    /// The current that `ohms` sets, amperes
    pub fn amps(&self, ohms: f64) -> f64 {
        self.amps_at_1k * (1000.0 / ohms).powf(self.power)
    }
}

/// The sense resistor that a current limit is measured across
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitSense {
    /// The two sense inputs, by name
    pub pins: [String; 2],
    /// The resistance that the datasheet gives the formula for
    pub ohms: f64,
}

/// The current limit that a resistor to ground sets
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurrentLimit {
    /// The pin of the resistor (ILIM), by name
    pub pin: String,
    /// The pin that the limited current leaves by, by name
    pub output: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<ResistorCurrent>,
    pub typ: ResistorCurrent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<ResistorCurrent>,
    /// Left out for a part that measures the current inside
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<LimitSense>,
    /// The limits that the datasheet allows to be set, amperes, with the sense resistor of the formula
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Figure>,
    /// The resistors that it allows
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resistor: Option<Figure>,
    pub doc: String,
}

/// A coil of a relay, by the pad numbers of its ends: symbols seldom name them
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoilData {
    pub pads: [String; 2],
    /// Its DC resistance, ohms
    pub ohms: Figure,
    /// Volts: at `max` every relay has pulled in, or has set or reset
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick_up: Option<Figure>,
    /// Volts: `max` is the highest voltage across the coil
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voltage: Option<Figure>,
}

/// A channel of an optocoupler, photorelay or photo-MOS, by pad numbers: symbols seldom name them
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptoChannel {
    /// The anode and the cathode of its LED
    pub led: [String; 2],
    /// The collector and the emitter of a phototransistor output; absent for an output of another kind
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transistor: Option<[String; 2]>,
    pub doc: String,
}

/// Channels of a level translator that share their direction
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelDirection {
    /// The pins of the channels on side A, by name
    pub channels: Vec<String>,
    /// The direction pins that set it, by name. The channels go from A to B while an odd number of them is high, so a
    /// single one drives A to B when it is high.
    pub pins: Vec<String>,
    pub doc: String,
}

/// What a 1-Wire device takes from the data line when the line is its only supply
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OneWire {
    /// The pin on the 1-Wire line, by name
    pub data: String,
    /// The pin tied to ground when the line supplies the part, by name; absent for a part without a supply pin
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<String>,
    /// The highest current during a conversion or a memory write, A
    pub current: f64,
    /// The lowest line voltage the part works from without another supply
    pub volts_min: f64,
    pub doc: String,
}

/// Where a PHY's datasheet connects the transformer's centre taps on its side
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CentreTaps {
    /// To the analog supply, which biases the line drivers (current mode)
    Supply,
    /// Each through a capacitor of its own to ground and to nothing else: the drivers set the common-mode voltage of
    /// each pair (voltage mode)
    Capacitors,
}

/// The line and MAC sides of an Ethernet PHY
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EthernetPhy {
    /// The pins of the twisted pairs, by name: each pair's positive line, then its negative one, in the order of the
    /// jack's pairs 1/2, 3/6, 4/5, 7/8
    pub lines: Vec<String>,
    pub centre_taps: CentreTaps,
    /// The outputs to the MAC that the datasheet wants a series resistor at, by name
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series_outputs: Vec<String>,
    /// That resistor, ohms
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_resistor: Option<Figure>,
    /// The delay the PHY adds to GTX_CLK, which clocks the data from the MAC, out of reset
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgmii_tx_delay: Option<RgmiiSkew>,
    /// The delay the PHY adds to RX_CLK, which clocks the data to the MAC, out of reset
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgmii_rx_delay: Option<RgmiiSkew>,
    /// The supply that the datasheet wants the centre taps on, for [`CentreTaps::Supply`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tap_supply: Option<TapSupply>,
    /// Of `lines` and `centre_taps`
    pub doc: String,
}

/// The supply for the centre taps of a PHY whose line drivers get their bias through them
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TapSupply {
    /// The analog supply pins of the PHY, by name: the taps may be on their rail
    pub pins: Vec<String>,
    /// The voltage of any other supply the datasheet allows for them, volts, as `min` and `max`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volts: Option<Figure>,
    pub doc: String,
}

/// The delay an Ethernet PHY adds to an RGMII clock before any register is written
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RgmiiSkew {
    /// The strap pins that select the delay, by name; none for a fixed one
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub straps: Vec<String>,
    /// The voltages of the strap modes, mode 1 first. A strap pin's own `windows` leave out the modes it does not
    /// have, so a position there is not a mode.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<StrapWindow>,
    pub delays: Vec<SkewRow>,
    pub doc: String,
}

/// One delay with the strap modes that select it
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkewRow {
    /// For each pin of [`RgmiiSkew::straps`] the modes it may be in, counted from 1
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<Vec<usize>>,
    /// Nanoseconds
    pub ns: f64,
}

impl RgmiiSkew {
    /// The delay with each strap in its mode, nanoseconds
    pub fn at(&self, modes: &[usize]) -> Option<f64> {
        let fits = |row: &&SkewRow| {
            row.modes.len() == modes.len()
                && row.modes.iter().zip(modes).all(|(any, m)| any.contains(m))
        };
        self.delays.iter().find(fits).map(|row| row.ns)
    }

    /// The mode a strap pin is in at a share of its supply, counted from 1
    pub fn mode(&self, share: f64) -> Option<usize> {
        self.windows
            .iter()
            .position(|w| share >= w.min && share <= w.max)
            .map(|i| i + 1)
    }
}

/// The transformer of an Ethernet port, alone or inside a jack, by pad numbers: datasheets often have several pins of
/// one name (`CT`)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Magnetics {
    /// The centre taps on the side of the PHY
    pub phy_taps: Vec<String>,
    /// The centre taps on the side of the cable that have a pad
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cable_taps: Vec<String>,
    /// The datasheet rates it for the current of power over Ethernet
    pub poe: bool,
    /// Which pads or contacts each pair of the PHY's side goes to
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windings: Vec<Winding>,
    /// The pad that the termination inside a jack returns to; `shell` when it is the jack's metal shell
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub termination: Option<String>,
    pub doc: String,
}

/// One pair of an Ethernet transformer, by pad numbers, the positive line first
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Winding {
    pub phy: [String; 2],
    /// The pads on the side of the cable, or the contacts of the jack (`1` to `8`) for a jack with the transformer
    /// inside
    pub cable: [String; 2],
}

/// The output standard of a differential clock driver
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockStandard {
    /// A current source to a resistor to ground on each line (HCSL)
    Hcsl,
    /// A push-pull driver with the levels of HCSL that needs no resistor to ground
    LowPowerHcsl,
    /// Emitter followers that need a resistor to a lower voltage on each line
    Lvpecl,
}

/// The differential clock outputs of a clock generator, buffer or oscillator
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockOutputs {
    /// The output pins, by name
    pub pins: Vec<String>,
    pub standard: ClockStandard,
    pub doc: String,
}

/// A resistor by which a PoE powered device tells the source about itself
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoeResistor {
    /// The pin it is on, by name
    pub pin: String,
    /// The pin at its other end, by name
    pub to: String,
    /// The allowed values
    pub ohms: Figure,
}

/// The interface controller of a PoE powered device
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoweredDevice {
    /// The supply pins behind the input rectifier, positive then negative, by name
    pub inputs: [String; 2],
    /// The pin of the switched negative supply, by name
    pub output: String,
    /// Absent when the part has it inside
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detection: Option<PoeResistor>,
    /// Absent when the datasheet allows the pin open
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classification: Option<PoeResistor>,
    /// The power classes by the resistor that selects them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classes: Option<PoeClasses>,
    pub doc: String,
}

/// The table of classification resistors of a PoE powered device
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoeClasses {
    /// The pin the resistor is on, by name
    pub pin: String,
    /// The pin at its other end, by name
    pub to: String,
    pub rows: Vec<PoeClass>,
    pub doc: String,
}

/// One class of a PoE powered device
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoeClass {
    pub class: u8,
    /// The nominal resistor, ohms; absent for the class of an open pin
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ohms: Option<f64>,
    /// The highest power the device may draw, watts; absent for a class that the datasheet forbids
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watts: Option<f64>,
}

/// Pins of an FPGA that its configuration reads or drives, and what the guide wants outside
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigPins {
    pub pins: Vec<String>,
    /// The pull outside the part that the guide asks for where nothing drives the pin
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<PullSide>,
    /// The part drives the pin as an open drain, so that only a resistor takes it high
    #[serde(default)]
    pub open_drain: bool,
    /// The highest pull-down that the pin reads low with, Ω
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_down_max: Option<f64>,
    pub doc: String,
}

/// The general I/O pins of an FPGA that one supply feeds
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IoBank {
    /// The supply pin
    pub supply: String,
    pub pins: Vec<PinRange>,
    pub doc: String,
}

/// Numbered pins, `GPIOL_62` to `GPIOL_75`
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinRange {
    /// What stands before the number
    pub prefix: String,
    pub first: u16,
    pub last: u16,
}

impl IoBank {
    /// Whether a pin of this name is in the bank and has no other function: `GPIOL_62`, not `GPIOL_24_CLK0`
    pub fn has_plain(&self, name: &str) -> bool {
        self.pins.iter().any(|range| {
            name.strip_prefix(range.prefix.as_str())
                .and_then(|number| number.parse::<u16>().ok())
                .is_some_and(|number| (range.first..=range.last).contains(&number))
        })
    }
}

/// How the mode pins of an FPGA choose where its configuration comes from
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigModes {
    /// The chip select of the flash memory that the FPGA loads itself from
    pub flash_select: String,
    /// The level a mode pin reads with nothing outside
    pub open: StrapLevel,
    /// The highest resistance, ohms, that is sure to take a mode pin to the other level than `open`, against the pull
    /// inside
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against_open_max: Option<f64>,
    #[serde(rename = "mode")]
    pub modes: Vec<ConfigMode>,
    pub doc: String,
}

/// One configuration mode of an FPGA and the levels of the mode pins that select it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigMode {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub high: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub low: Vec<String>,
    /// The data lines to the flash memory that the FPGA reads in this mode; none for a mode in which a controller or
    /// a cable sends the configuration
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flash_data: Vec<String>,
}

/// The pins of a USB hub that configure it, and its ports
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsbHub {
    /// The data lines to the host
    pub upstream: Vec<String>,
    /// The data lines of each port, port 1 first
    pub ports: Vec<Vec<String>>,
    /// The input that watches the host's VBUS
    pub vbus_detect: String,
    /// The pins that select where the configuration comes from, with no pull inside; none for a hub without them
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mode: Vec<String>,
    /// The mode pin that makes the hub read its straps when it is low
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub straps_when_low: Option<String>,
    /// The number of ports with soldered devices, port 1 first, as a binary number, its lowest bit first
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub non_removable: Vec<String>,
    /// The mode pin that makes a hub that reads its straps report itself as bus-powered when it is high, and as
    /// self-powered when it is low
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus_powered_when_high: Option<String>,
    /// Pull-ups on both data lines of a port turn the port off at reset
    #[serde(default)]
    pub lines_high_disable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charging: Option<HubCharging>,
    /// The output of each port that is high to turn its VBUS on, port 1 first
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub power_when_high: Vec<String>,
    pub doc: String,
}

/// The straps of a USB hub that let a port charge a device
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HubCharging {
    /// The strap of each port, on when it is high, port 1 first
    pub pins: Vec<String>,
    /// The current that VBUS of such a port has to give, amperes
    pub amps: f64,
    pub doc: String,
}

/// What the datasheet calls the pads of a part, for a symbol that gives its pins no names
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadNames {
    /// The pin name by pad number, an active low one with its overbar (`~{OE}`)
    pub names: BTreeMap<String, String>,
    pub doc: String,
}

/// The active level of a control or status signal
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveLevel {
    pub level: StrapLevel,
    pub means: ActiveMeaning,
    /// Whether the part drives the signal; an input otherwise
    #[serde(default)]
    pub drives: bool,
}

/// What a signal says at its active level
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActiveMeaning {
    /// Something runs or is good: enable, power good
    Go,
    /// Something stops or fails: shutdown, reset, fault
    Stop,
}

/// A pulse that a pin drives while its part powers up
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glitch {
    /// Whether the pulse is high
    pub high: bool,
    /// Its typical length, s
    pub seconds: f64,
}

/// An interface that the ROM bootloader of an MCU sets up and listens on, with no firmware running
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RomInterface {
    /// `USART1`, `USB`; twice for a peripheral that listens on two sets of pins
    pub name: String,
    /// The lines a host needs, by GPIO; without the chip select of an SPI, which may be tied
    pub pins: Vec<String>,
    /// Those of `pins` that the ROM drives high while it still looks for a host
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drives_high: Vec<String>,
    pub doc: String,
}

/// How a circuit looks that an erratum shows in
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ErratumWhen {
    /// A switch or button takes one of the pins to a supply, and no resistor of at most this many ohms takes it back to
    /// ground
    SwitchedHigh {
        pins: Vec<String>,
        pull_down_max: f64,
    },
    /// A crystal is on the `crystal` pins while one of the `signal` pins carries a signal
    BesideCrystal {
        crystal: Vec<String>,
        signal: Vec<String>,
    },
    /// Another part shares the `bus` pins, and nothing holds the `reset` pin low while the supply rises
    BusWithoutHeldReset { bus: Vec<String>, reset: String },
    /// The part is the controller of an I2C bus
    I2cController,
    /// One connector carries all of TMS, TCK, TDI and TDO, while the test reset `reset` serves another purpose
    JtagWithoutReset { reset: String },
    /// Nothing but capacitors is on the pin `reference`, which the reference buffer inside the part then drives, while
    /// one of the `signal` pins carries a signal
    OwnReferenceBesideSignal {
        reference: String,
        signal: Vec<String>,
    },
    /// The pin `backup` has the net of one of the `supply` pins (`shared`), or a supply of its own, while a crystal on
    /// the `crystal` pins shows that the backup domain is in use
    BackupSupply {
        backup: String,
        supply: Vec<String>,
        crystal: Vec<String>,
        shared: bool,
    },
    /// An Ethernet PHY is on one of the pins
    PhyOn { pins: Vec<String> },
}

/// A documented fault of the silicon, with the circuit it shows in
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Erratum {
    /// The maker's name or section number of it: `RP2350-E9`, `2.2.6`
    pub id: String,
    /// The part numbers of the entry that it applies to, all when empty: a fault of some packages only
    #[serde(default, rename = "match", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    /// The steppings without the fault, as the end of an order code names them
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixed_in: Vec<String>,
    pub when: ErratumWhen,
    /// What happens, to read after a colon
    pub effect: String,
    /// The workaround
    pub fix: String,
    /// Firmware alone works around it: the circuit may stay as it is
    #[serde(default)]
    pub by_firmware: bool,
    /// The errata sheet, section and page
    pub doc: String,
}

/// Whether a part does something, by its datasheet
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Behaviour {
    pub is: bool,
    pub doc: String,
}

/// Supplies that the datasheet wants up before others
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyOrder {
    /// The supply pins that come up first, by name
    pub first: Vec<String>,
    /// The supply pins that come up together with those at the earliest, by name
    pub then: Vec<String>,
    pub doc: String,
}

/// A supply supervisor, reset generator or external watchdog. The figure `reset_threshold` belongs to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Supervisor {
    /// The pins that tell of a low supply or a missed kick, by name
    pub outputs: Vec<String>,
    /// The pin whose voltage is compared with the threshold, by name; without one the part watches its own supply
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<String>,
    /// The pin that firmware has to toggle in time, by name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watchdog_input: Option<String>,
    /// An open watchdog input turns the watchdog off
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub watchdog_off_open: bool,
    pub doc: String,
}

/// How the voltages of two supplies of a part have to stand to each other
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupplyLevel {
    Equal,
    /// The first is at least as high as the second
    NotBelow,
}

/// A relation between the voltages of two supplies of a part that holds as long as it is powered
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyRelation {
    /// The supply pins the relation is about, by name
    pub pins: Vec<String>,
    pub level: SupplyLevel,
    /// The supply pins they are compared with, by name
    pub to: Vec<String>,
    /// How far off the datasheet lets them be, volts; without it the datasheet gives no figure
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<f64>,
    /// The datasheet wants it while the supplies rise and fall too
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ramp: bool,
    pub doc: String,
}

/// How fast the supplies of a part may rise
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyRamp {
    /// The part numbers of the entry that it applies to, all when empty
    #[serde(default, rename = "match", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    /// The supply pins, by name
    pub pins: Vec<String>,
    /// The slowest (`min`) and the fastest (`max`) rise, volts per second
    pub rate: Figure,
}

/// A function of a part that needs a higher supply than the part itself
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionSupply {
    /// Its name in a message: `USB`
    pub function: String,
    /// The signal pins that only this function has, or that carry it, by name
    pub pins: Vec<String>,
    /// The supply pins it needs, by name
    pub supplies: Vec<String>,
    /// The lowest supply voltage it works at, as `min`
    pub volts: Figure,
}

/// How fast a load switch raises its output: seconds per volt, with a capacitor at one pin that slows it
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputRamp {
    /// The pin for the capacitor, by name
    pub pin: String,
    /// Seconds per volt with the pin open
    pub open: f64,
    /// What each farad at the pin adds, seconds per volt
    pub per_farad: f64,
    pub doc: String,
}

/// What keeps a pin of an MCU or a module from being a plain GPIO
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpioLimitKind {
    /// The flash or PSRAM inside the part is on it
    OwnMemory,
    /// It has no output driver
    InputOnly,
}

/// A pin of an MCU or a module that is no plain GPIO
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GpioLimit {
    /// The names of this one pin, any of them
    pub names: Vec<String>,
    pub limit: GpioLimitKind,
    /// The part numbers of the entry it holds for, all when empty: a module with PSRAM has fewer free pins
    #[serde(default, rename = "match", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    pub doc: String,
}

/// Which pins of an FPGA take a clock from outside, by the words of their names. A word is what stands between
/// `_`, `/` and other separators, and `#` in one of these stands for a number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockInputs {
    /// The words that mark a pin as clock capable: `MRCC`, `PCLKT#`
    pub marks: Vec<String>,
    /// How the names of the FPGA's user I/O begin: only these pins are judged
    pub io: Vec<String>,
    /// The words of pins that take a clock for another use than the fabric's: `EMCCLK`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other: Vec<String>,
    /// The words of the complement line of a pair, which takes no clock of its own: `L#N`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub complement: Vec<String>,
    /// The maker requires these pins for a clock; `false` where the tools can also route one from a plain pin
    pub required: bool,
    pub doc: String,
}

/// What decides whether a clock source spreads its spectrum
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpreadSetting {
    /// It always does
    Always,
    /// Registers or a memory inside, which the schematic does not show
    Programmed,
    /// Pins that are read all the time
    Pins {
        /// Names, in the order of `on`
        names: Vec<String>,
        /// The levels of these pins that turn it on, one list for each setting
        on: Vec<Vec<StrapLevel>>,
        /// What an open pin reads as, by the pull inside
        #[serde(default, skip_serializing_if = "Option::is_none")]
        open: Option<StrapLevel>,
    },
}

/// A clock source that can spread its spectrum
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadSpectrum {
    pub setting: SpreadSetting,
    /// The clock outputs it acts on, by name
    pub outputs: Vec<String>,
    /// The part numbers of the entry it holds for, all when empty
    #[serde(default, rename = "match", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    pub doc: String,
}

/// An ESD array with a diode from each line up to a supply pin: a line above that pin feeds its rail
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RailClamps {
    /// The supply pin, by name
    pub supply: String,
    /// The protected lines, by name
    pub lines: Vec<String>,
    pub doc: String,
}

/// A function of a chip that works with some crystal frequencies only, fewer than its oscillator takes
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionClock {
    /// As the finding names it: `USB`
    pub function: String,
    /// The frequencies it works with, hertz
    pub frequencies: Vec<f64>,
    /// The pins of the function, by name: it is in use when one of them is connected. None: always in use.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<String>,
    pub doc: String,
}

/// The PCIe lanes of a part
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PcieLanes {
    /// The highest rate its transmitters support, transfers per second
    pub rate_max: f64,
    pub doc: String,
}

/// Differential inputs without a bias of their own: behind coupling capacitors they need one from outside
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnbiasedInputs {
    /// The pairs, positive then negative pin, by name
    pub pairs: Vec<[String; 2]>,
    /// The pin that gives the bias voltage for them, by name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    pub doc: String,
}

/// Clock outputs that give no clock after reset, until software sets them up
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LateClock {
    /// The output pins, by name
    pub outputs: Vec<String>,
    /// The part numbers of the entry it holds for, all when empty
    #[serde(default, rename = "match", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    pub doc: String,
}

/// One entry of the part database, as matched to a part
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartData {
    /// What is inside the part, as a circuit. The facts above and below that follow from it are filled in from it
    /// (`erc_parts::db::circuit`). It has a text form of its own and is no key of this one.
    #[serde(skip)]
    pub circuit: Option<Arc<PartCircuit>>,
    /// What kind of part the datasheet describes, for a symbol that does not tell
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<PartClass>,
    /// Figures by key; `erc_parts::db::FIGURES` lists the keys with their units
    #[serde(default)]
    pub figures: BTreeMap<String, Figure>,
    #[serde(default, rename = "pin")]
    pub pins: Vec<PinData>,
    /// The pin names by pad number
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pads: Option<PadNames>,
    #[serde(default)]
    pub required: Vec<Required>,
    /// The kind of output capacitor that the loop of a switching regulator is made for
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output_select: Vec<Selection>,
    /// Whether a regulator or load switch passes no current back when its output is held above its input
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverse_blocked: Option<Behaviour>,
    /// Whether a boost converter cuts its output off from its input while it is disabled
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_disconnect: Option<Behaviour>,
    /// Whether a switching converter leaves out pulses at light load, so that its frequency falls with the load
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light_load_skips: Option<Behaviour>,
    /// The I2C controller of a processor does not wait while a target holds SCL low
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub i2c_stretch_unsupported: Option<Behaviour>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supply_order: Vec<SupplyOrder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub i2c: Option<I2cData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_driver: Option<GateDriver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuel_gauge: Option<FuelGauge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_limit: Option<CurrentLimit>,
    /// What a MOSFET stands in a single pulse
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pulse_power: Option<PulsePower>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_detect: Option<CardDetect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<RadioData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ethernet_phy: Option<EthernetPhy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnetics: Option<Magnetics>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_outputs: Option<ClockOutputs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub powered_device: Option<PoweredDevice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_wire: Option<OneWire>,
    #[serde(default, rename = "coil", skip_serializing_if = "Vec::is_empty")]
    pub coils: Vec<CoilData>,
    #[serde(default, rename = "optocoupler", skip_serializing_if = "Vec::is_empty")]
    pub optocouplers: Vec<OptoChannel>,
    /// Which direction pins set which channels of a level translator
    #[serde(default, rename = "direction", skip_serializing_if = "Vec::is_empty")]
    pub directions: Vec<ChannelDirection>,
    /// Peripherals of an MCU that cannot run at the same time
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclusive: Vec<Exclusive>,
    /// What a passive is, by the names of [`crate::passive::PassiveParam`] (`technology`, `termination`)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub passive: BTreeMap<String, StatedParam>,
    /// What a ceramic capacitor keeps under DC bias
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bias: Option<BiasCurve>,
    #[serde(default, rename = "erratum", skip_serializing_if = "Vec::is_empty")]
    pub errata: Vec<Erratum>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config_pins: Vec<ConfigPins>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usb_hub: Option<UsbHub>,
    /// The interfaces that the ROM bootloader of an MCU listens on
    #[serde(
        default,
        rename = "rom_interface",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub rom_interfaces: Vec<RomInterface>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_modes: Option<ConfigModes>,
    #[serde(default, rename = "io_bank", skip_serializing_if = "Vec::is_empty")]
    pub io_banks: Vec<IoBank>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transformer: Option<ConverterTransformer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_sense: Option<PrimarySense>,
    /// The mark of a precision part or grade
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub precision: Option<PrecisionGrade>,
    /// What is printed on the part where its number does not fit
    #[serde(default, rename = "marking", skip_serializing_if = "Vec::is_empty")]
    pub markings: Vec<Marking>,
    /// Whether the supplies of the part may come up in any order
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub any_supply_order: Option<Behaviour>,
    /// The pins of an MCU or a module that are no plain GPIOs
    #[serde(default, rename = "gpio_limit", skip_serializing_if = "Vec::is_empty")]
    pub gpio_limits: Vec<GpioLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_inputs: Option<ClockInputs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spread_spectrum: Option<SpreadSpectrum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rail_clamps: Option<RailClamps>,
    #[serde(
        default,
        rename = "function_clock",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub function_clocks: Vec<FunctionClock>,
    /// Its PCIe lanes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pcie_lanes: Option<PcieLanes>,
    /// Its differential inputs that have no bias of their own
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unbiased_inputs: Option<UnbiasedInputs>,
    /// Its clock outputs that wait for software
    #[serde(default, rename = "late_clock", skip_serializing_if = "Vec::is_empty")]
    pub late_clocks: Vec<LateClock>,
    /// The pads of a switch or button that are joined inside it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined_pads: Option<JoinedPads>,
    /// Whether a current-sense amplifier reads a current in one direction only, with no way to raise its output at no
    /// current
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_way_sense: Option<Behaviour>,
    /// Whether the boot ROM brings a flash memory back from continuous read and quad command modes before it reads it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot_ends_continuous_read: Option<Behaviour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supervisor: Option<Supervisor>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supply_relation: Vec<SupplyRelation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supply_ramp: Vec<SupplyRamp>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub function_supply: Vec<FunctionSupply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_ramp: Option<OutputRamp>,
    /// The contacts of a relay, by pad numbers: symbols seldom name them
    #[serde(default, rename = "contact", skip_serializing_if = "Vec::is_empty")]
    pub contacts: Vec<ContactData>,
    /// The loads at DC that the contacts of a relay are rated to switch
    #[serde(
        default,
        rename = "contact_load",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub contact_loads: Vec<ContactLoad>,
    /// Where the supply pins of a function go when the board does not use it
    #[serde(
        default,
        rename = "unused_supply",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub unused_supplies: Vec<UnusedSupply>,
}

/// One pole of a relay: its moving contact and the fixed ones
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactData {
    pub common: String,
    /// The pad that the moving contact reaches with the coil on, or with a latching relay set
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normally_open: Option<String>,
    /// The pad that it rests on with the coil off, or with a latching relay reset
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normally_closed: Option<String>,
    pub doc: String,
}

/// What kind of load a contact switches
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadKind {
    Resistive,
    /// A coil or a winding, whose current goes on through an arc when the contact opens
    Inductive,
    /// A motor, which takes several times its running current at the start
    Motor,
    /// A filament lamp, which takes more than ten times its current while it is cold
    Lamp,
}

/// A load at DC that a contact is rated to switch
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactLoad {
    pub kind: LoadKind,
    pub volts: f64,
    pub amperes: f64,
    pub doc: String,
}

/// Where the datasheet wants the supply pins of a function that the board does not use
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnusedTo {
    /// On their supply, as if the function were used
    Supply,
    Ground,
    /// On either
    SupplyOrGround,
}

/// What the supply pins of one function of a part want when the board does not use the function
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnusedSupply {
    /// The part numbers of the entry that it applies to, all when empty
    #[serde(default, rename = "match", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    /// Its name in a message: `USB`
    pub function: String,
    /// The supply pins, by name
    pub pins: Vec<String>,
    /// The pins that are connected only when the function is used, by name
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signals: Vec<String>,
    pub to: UnusedTo,
    pub doc: String,
}

/// The transformer or coupled inductor of a switching converter
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConverterTransformer {
    /// The inductance of the primary winding, henries
    pub primary: Figure,
    /// The turns of the primary winding for each turn of the main secondary one
    pub ratio: Figure,
}

/// A flyback converter with its switch inside that measures its output at the primary winding, without an optocoupler.
/// Its output voltage is `vref` times the feedback resistor over the reference resistor, divided by the turns ratio,
/// less the drop of the rectifier. The figure `on_time_min` belongs to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrimarySense {
    /// The pin with the feedback resistor to the switching node, by name
    pub feedback: String,
    /// The pin with the reference resistor to ground, by name
    pub reference: String,
    pub vref: Figure,
    /// The shortest time the switch stays off, seconds
    pub off_time_min: Figure,
    /// The lowest peak current of the switch, amperes
    pub peak_min: Figure,
    /// The absolute maximum voltage of the switching node
    pub switch_max: Figure,
    pub doc: String,
}

/// The mark of a part that its maker sells as a precision part, or as the better grade of its family
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrecisionGrade {
    /// The part numbers of the entry that are of that grade, all when empty
    #[serde(default, rename = "match", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    /// Where the datasheet says so
    pub doc: String,
}

/// The codes printed on the parts of some order codes
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marking {
    /// The part numbers of the entry that carry it, all when empty: a code is often for one package
    #[serde(default, rename = "match", skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    /// As the datasheet writes them; a part carries one of them. `%` stands for a character that tells the factory
    pub codes: Vec<String>,
    pub doc: String,
}

/// What a capacitor keeps of its capacitance at a DC voltage, by its maker's curve
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BiasCurve {
    /// Points of the curve, from 0 V up: volts, and the fraction of the nominal capacitance left
    pub left: Vec<[f64; 2]>,
    pub doc: String,
}

/// The power that a transistor stands in a single pulse, by its maker's curve
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulsePower {
    /// Points of the curve, shortest pulse first: seconds, and watts at 25 °C ambient
    pub watts: Vec<[f64; 2]>,
    pub doc: String,
}

impl PulsePower {
    /// The power of a pulse of `seconds`, straight between two points on logarithmic scales. `None` for a pulse
    /// shorter than the first point; past the last one its power stands.
    pub fn at(&self, seconds: f64) -> Option<f64> {
        let first = self.watts.first()?;
        if seconds < first[0] {
            return None;
        }
        for (a, b) in self.watts.iter().zip(self.watts.iter().skip(1)) {
            if seconds <= b[0] {
                let share = (seconds / a[0]).ln() / (b[0] / a[0]).ln();
                return Some(a[1] * (b[1] / a[1]).powf(share));
            }
        }
        self.watts.last().map(|p| p[1])
    }
}

/// The value of one parameter of a passive, with where the document says so
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatedParam {
    /// In the unit of the parameter
    pub is: crate::passive::PassiveValue,
    pub doc: String,
}

/// The entry of a part and where it was found
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartEntry {
    /// The file the entry is in, for its provenance
    pub file: String,
    /// The entry's name
    pub entry: String,
    pub data: PartData,
}

/// A signal of a peripheral an MCU pin can carry
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PeripheralSignal {
    /// `USART1`, `ADC1`
    pub peripheral: String,
    /// `TX`, `IN3`
    pub signal: String,
    /// The alternate function number, none for analog and additional functions
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub af: Option<u8>,
}

/// What an MCU's pin can do, by the vendor's own data (NET-12)
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuPin {
    /// `PA9`
    pub gpio: String,
    pub signals: Vec<PeripheralSignal>,
}

/// What an MCU's pin does from reset on, before the firmware sets it up and with the option bytes or fuses as
/// delivered (NET-12)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ResetRole {
    /// The chip's reset input, active low
    Reset,
    /// Read at reset: high starts another memory than the flash, the ROM bootloader as delivered (STM32 BOOT0)
    Boot0,
    /// A BOOT0 pin that is not read until an option byte says so
    Boot0Ignored,
    /// Read at reset: low starts the ROM bootloader (RP2350 QSPI_SS)
    BootLow,
    /// SWDIO, or JTMS on a chip with JTAG
    Swdio,
    /// SWCLK, or JTCK on a chip with JTAG
    Swclk,
    Jtdi,
    Jtdo,
    Jtrst,
}

impl ResetRole {
    /// Whether the pin is a debug port from reset on
    pub fn is_debug(self) -> bool {
        matches!(
            self,
            ResetRole::Swdio
                | ResetRole::Swclk
                | ResetRole::Jtdi
                | ResetRole::Jtdo
                | ResetRole::Jtrst
        )
    }
}

/// The pins of the MCUs on a board, by board pin (NET-12)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct McuPins {
    pub pins: BTreeMap<PinId, McuPin>,
    /// The pins with a role at reset, dedicated pins (`NRST`, `BOOT0`) included
    #[serde(default)]
    pub reset_roles: BTreeMap<PinId, Vec<ResetRole>>,
    /// The part numbers whose package has other GPIOs at some pin numbers than the symbol names there
    #[serde(default)]
    pub other_pinouts: Vec<OtherPinout>,
}

/// A part number the design gives an MCU that does not have the symbol's pinout
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherPinout {
    pub part: PartId,
    /// The part number as the design writes it
    pub number: String,
    pub pins: Vec<OtherPin>,
}

/// A pin number that does not carry the GPIO the symbol names there
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OtherPin {
    pub pin: PinId,
    /// What the package has at the pin number (`PA9+PA11`, `NRST`); `None` for a pin that is no GPIO (a supply)
    pub has: Option<String>,
}

impl McuPins {
    /// What a pin does from reset on: several roles on a pin that shares them (PA14 of an STM32G0 is SWCLK and
    /// BOOT0). Empty for a plain GPIO, a pin without data, and the debug pins of an STM32C5, G5 or H7P, which the
    /// source lacks.
    pub fn at_reset(&self, pin: PinId) -> &[ResetRole] {
        self.reset_roles.get(&pin).map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::{RgmiiSkew, SkewRow, StrapWindow};

    #[test]
    fn a_skew_follows_its_straps() {
        let row = |modes: &[&[usize]], ns| SkewRow {
            modes: modes.iter().map(|m| m.to_vec()).collect(),
            ns,
        };
        let skew = |delays| RgmiiSkew {
            straps: Vec::new(),
            windows: vec![
                StrapWindow { min: 0.0, max: 0.1 },
                StrapWindow { min: 0.2, max: 0.3 },
            ],
            delays,
            doc: String::new(),
        };
        let strapped = skew(vec![row(&[&[1, 3], &[1]], 2.0), row(&[&[2], &[1]], 0.0)]);
        assert_eq!(strapped.at(&[3, 1]), Some(2.0));
        assert_eq!(strapped.at(&[2, 1]), Some(0.0));
        assert_eq!(strapped.at(&[4, 1]), None);
        assert_eq!(strapped.at(&[1]), None);
        assert_eq!(
            [0.0, 0.15, 0.25].map(|share| strapped.mode(share)),
            [Some(1), None, Some(2)]
        );
        assert_eq!(skew(vec![row(&[], 1.2)]).at(&[]), Some(1.2));
    }
}
