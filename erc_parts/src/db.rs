//! The part database (CFG-5): datasheet facts per part, from TOML files embedded in the binary and the project's
//! own `parts/` directory. An entry is matched by part number, never by a check. The format is described in
//! `docs/part-database.md`.

mod circuit;
mod embedded;
mod file;
mod pattern;
mod pin_merge;

pub use circuit::is_circuit_file;

use crate::mpn::{mpn_entries, mpns};
use circuit_script::Origin;
use erc_model::PartId;
use erc_model::part_circuit::PartCircuit;
use erc_model::part_data::PartEntry;
use erc_model::view::View;
use file::Entry;
pub use pattern::Pattern;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

/// Which field of a figure is always given
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// Whichever the datasheet states
    Any,
    /// `min`: a lowest value
    Min,
    /// `max`: a limit
    Max,
}

/// A figure key an entry may use
#[derive(Clone, Copy, Debug)]
pub struct FigureKey {
    pub key: &'static str,
    /// SI base unit (`V`, `A`, `F`, `Ω`, `Hz`, `s`, `m`) or °C, empty for a ratio
    pub unit: &'static str,
    /// The field every figure of this key fills, so that a check reads it there
    pub bound: Bound,
    pub doc: &'static str,
}

const fn key(key: &'static str, unit: &'static str, bound: Bound, doc: &'static str) -> FigureKey {
    FigureKey {
        key,
        unit,
        bound,
        doc,
    }
}

/// Every figure key, sorted
pub const FIGURES: &[FigureKey] = &[
    key(
        "adc_bits",
        "",
        Bound::Any,
        "the resolution of an ADC, in bits",
    ),
    key(
        "adc_error",
        "",
        Bound::Max,
        "an ADC's total unadjusted error over supply and temperature, as a fraction of its full scale",
    ),
    key(
        "adc_gain_max",
        "",
        Bound::Max,
        "the highest gain of the programmable amplifier before an ADC",
    ),
    key(
        "adc_in_max",
        "V",
        Bound::Max,
        "the absolute maximum of an MCU pin that its ADC reads, which can be lower than that of the digital input",
    ),
    key(
        "adc_noise",
        "V",
        Bound::Any,
        "an ADC's own input noise at a gain of 1, RMS: `min` and `max` over its data rates",
    ),
    key(
        "adc_noise_low_frequency",
        "V",
        Bound::Any,
        "an ADC's input-referred noise from 0.1 Hz to 10 Hz, RMS",
    ),
    key(
        "adc_sample_cap",
        "F",
        Bound::Any,
        "the sampling capacitance of an MCU's ADC",
    ),
    key(
        "adc_source_ohms",
        "Ω",
        Bound::Max,
        "the highest source resistance an MCU's ADC converts at 12 bits, with its longest sampling time",
    ),
    key(
        "ambient_range",
        "°C",
        Bound::Any,
        "the ambient temperatures a part is specified for",
    ),
    key(
        "body_length",
        "m",
        Bound::Any,
        "the longer side of a part's body seen from above, without its leads",
    ),
    key(
        "body_width",
        "m",
        Bound::Any,
        "the shorter side of a part's body seen from above, without its leads",
    ),
    key(
        "bus_short_current",
        "A",
        Bound::Max,
        "the highest steady current a bus transceiver drives into a line shorted to a supply",
    ),
    key(
        "cap_load",
        "F",
        Bound::Any,
        "a crystal's specified load capacitance CL",
    ),
    key(
        "cap_load_max",
        "F",
        Bound::Max,
        "the load capacitance an amplifier's output is stable with",
    ),
    key(
        "cap_shunt",
        "F",
        Bound::Max,
        "a crystal's shunt capacitance C0",
    ),
    key(
        "cc_capacitance",
        "F",
        Bound::Any,
        "the capacitance a port protector or a Type-C controller puts on one CC line, to ground",
    ),
    key(
        "clamp_current",
        "A",
        Bound::Max,
        "the pulse current a TVS's clamping voltage is given at",
    ),
    key(
        "clamp_pulse",
        "s",
        Bound::Max,
        "the time that pulse takes to fall to half its peak",
    ),
    key(
        "clamp_voltage",
        "V",
        Bound::Max,
        "a TVS's clamping voltage at its rated pulse current",
    ),
    key(
        "clock_error_can",
        "",
        Bound::Max,
        "the error of the best internal clock an MCU can run CAN from, as a fraction",
    ),
    key(
        "clock_error_max",
        "",
        Bound::Max,
        "the largest error of the clock a part may be given, tolerance, drift and ageing together, as a fraction",
    ),
    key(
        "clock_error_usb",
        "",
        Bound::Max,
        "the error of the best internal clock an MCU can run USB from, clock recovery included, as a fraction",
    ),
    key(
        "clock_tolerance_max",
        "",
        Bound::Max,
        "the largest error at 25 °C of the crystal a part may be given, as a fraction",
    ),
    key(
        "contact_current",
        "A",
        Bound::Max,
        "the current one contact of a connector is rated for",
    ),
    key(
        "contact_current_min",
        "A",
        Bound::Min,
        "the smallest current a relay contact switches reliably",
    ),
    key(
        "contact_switch_current",
        "A",
        Bound::Max,
        "the largest current a relay contact may switch",
    ),
    key(
        "contact_switch_power",
        "W",
        Bound::Max,
        "the largest power a relay contact may switch at DC with a resistive load",
    ),
    key(
        "contact_switch_voltage",
        "V",
        Bound::Max,
        "the largest DC voltage a relay contact may switch",
    ),
    key(
        "contact_voltage_min",
        "V",
        Bound::Min,
        "the smallest voltage a relay contact switches reliably",
    ),
    key(
        "core_flux_per_amp",
        "T/A",
        Bound::Any,
        "the flux swing in the core of an inductor for each ampere of ripple, both from peak to peak",
    ),
    key(
        "core_loss",
        "W",
        Bound::Any,
        "the core loss of an inductor at 1 MHz and a flux swing of 0.1 T from peak to peak",
    ),
    key(
        "core_loss_b_exp",
        "",
        Bound::Any,
        "the power of the flux swing that the core loss grows with",
    ),
    key(
        "core_loss_f_exp",
        "",
        Bound::Any,
        "the power of the frequency that the core loss grows with",
    ),
    key(
        "ctr",
        "",
        Bound::Min,
        "an optocoupler's current transfer ratio, output over LED current",
    ),
    key(
        "dac_load_cap",
        "F",
        Bound::Max,
        "the capacitance a DAC's output is stable with, its output buffer on",
    ),
    key(
        "dac_load_ohms",
        "Ω",
        Bound::Min,
        "the lowest load resistance a DAC's output drives, its output buffer on",
    ),
    key(
        "dac_out_ohms",
        "Ω",
        Bound::Max,
        "the output resistance of a DAC with its output buffer off",
    ),
    key(
        "data_rate_max",
        "bit/s",
        Bound::Max,
        "the highest bit rate a bus transceiver is specified for, in the data phase for CAN FD",
    ),
    key(
        "dropout",
        "V",
        Bound::Any,
        "a linear regulator's dropout at its full load",
    ),
    key(
        "duty_max",
        "",
        Bound::Max,
        "the highest duty cycle a converter reaches, as a fraction",
    ),
    key(
        "enable_hysteresis",
        "V",
        Bound::Any,
        "how far a converter's enable has to fall below the level that turned it on before it turns off",
    ),
    key(
        "esr",
        "Ω",
        Bound::Max,
        "a crystal's equivalent series resistance",
    ),
    key(
        "feedback_bias",
        "A",
        Bound::Any,
        "the current into a regulator's feedback pin",
    ),
    key(
        "feedback_bottom",
        "Ω",
        Bound::Any,
        "the recommended resistor from the feedback pin to ground",
    ),
    key(
        "feedback_top",
        "Ω",
        Bound::Any,
        "the recommended resistor from the output to the feedback pin",
    ),
    key(
        "flash_in_package",
        "B",
        Bound::Any,
        "the flash memory in an MCU's package, for a family that also has parts without one",
    ),
    key(
        "forward_current_max",
        "A",
        Bound::Max,
        "the continuous or average forward current a diode or LED is rated for",
    ),
    key(
        "forward_voltage",
        "V",
        Bound::Any,
        "a diode's or LED's forward voltage",
    ),
    key(
        "frequency",
        "Hz",
        Bound::Any,
        "a converter's switching frequency",
    ),
    key(
        "frequency_ageing",
        "",
        Bound::Max,
        "how far a crystal's frequency moves in its first year, as a fraction",
    ),
    key(
        "frequency_in",
        "Hz",
        Bound::Any,
        "the crystal frequencies an oscillator takes",
    ),
    key(
        "frequency_resistor",
        "Hz·Ω",
        Bound::Any,
        "the switching frequency times the resistor that sets it",
    ),
    key(
        "frequency_stability",
        "",
        Bound::Max,
        "how far a crystal's frequency moves over its temperature range, as a fraction",
    ),
    key(
        "frequency_tolerance",
        "",
        Bound::Max,
        "how far off a crystal's frequency is at 25 °C, as a fraction",
    ),
    key(
        "fuse_rerating_70",
        "",
        Bound::Any,
        "the current a one-time fuse carries at 70 °C, as a fraction of what it carries at 25 °C",
    ),
    key(
        "gain",
        "",
        Bound::Any,
        "a fixed-gain amplifier's gain, volts per volt",
    ),
    key(
        "gain_bandwidth",
        "Hz",
        Bound::Any,
        "an op-amp's gain-bandwidth product, typical unless `min` gives the lowest",
    ),
    key(
        "gain_drift",
        "1/K",
        Bound::Any,
        "how far an amplifier's or ADC's gain moves per kelvin, as a fraction",
    ),
    key(
        "gain_error",
        "",
        Bound::Any,
        "how far an amplifier's or ADC's gain is off, as a fraction",
    ),
    key(
        "gate_charge",
        "C",
        Bound::Any,
        "a MOSFET's total gate charge at the lowest gate voltage the datasheet gives it for",
    ),
    key(
        "gate_current",
        "A",
        Bound::Any,
        "the current that a driver's charge pump gives the gate of a MOSFET to turn it on",
    ),
    key(
        "gate_drive",
        "V",
        Bound::Any,
        "the gate-source voltage that a driver with a charge pump holds a MOSFET on with",
    ),
    key(
        "gate_uvlo",
        "V",
        Bound::Any,
        "the supply voltage of a gate driver below which it may hold its outputs off",
    ),
    key(
        "hold_current",
        "A",
        Bound::Max,
        "the current a resettable fuse carries without tripping at 20 to 25 °C",
    ),
    key(
        "hold_current_85",
        "A",
        Bound::Max,
        "the current a resettable fuse carries without tripping at 85 °C",
    ),
    key(
        "i2c_timeout",
        "s",
        Bound::Any,
        "how long SCL may stay low before an SMBus or I2C part resets its bus interface",
    ),
    key(
        "in_footroom",
        "V",
        Bound::Max,
        "how far above its negative supply an op-amp's input common-mode range begins, negative where it begins below",
    ),
    key(
        "in_headroom",
        "V",
        Bound::Max,
        "how far below its positive supply an op-amp's input common-mode range ends, negative where it ends above",
    ),
    key(
        "inductance",
        "H",
        Bound::Any,
        "the recommended inductor of a converter",
    ),
    key(
        "injection_current",
        "A",
        Bound::Max,
        "the current that may flow through the clamp diode of one input into the supply",
    ),
    key(
        "injection_current_total",
        "A",
        Bound::Max,
        "the highest sum of the currents through the clamp diodes of all inputs of a part",
    ),
    key(
        "input_cap_effective",
        "F",
        Bound::Any,
        "the capacitance a converter needs at its supply input with what DC bias, tolerance and temperature take off already gone, where the datasheet asks for an effective value",
    ),
    key(
        "io_sink_total",
        "A",
        Bound::Max,
        "the absolute maximum of the current an MCU's pins sink together",
    ),
    key(
        "io_source_total",
        "A",
        Bound::Max,
        "the absolute maximum of the current an MCU's pins source together",
    ),
    key(
        "iout_max",
        "A",
        Bound::Max,
        "the output current a regulator or switch is rated for",
    ),
    key(
        "isolation_dc",
        "V",
        Bound::Max,
        "the DC voltage an isolation barrier withstands for one minute, where the datasheet gives no RMS one",
    ),
    key(
        "isolation_rms",
        "V",
        Bound::Max,
        "the RMS voltage an isolation barrier withstands for one minute (VISO)",
    ),
    key(
        "isolation_working_rms",
        "V",
        Bound::Max,
        "the RMS voltage that may stand across an isolation barrier all the time (VIOWM)",
    ),
    key(
        "junction_max",
        "°C",
        Bound::Max,
        "a regulator's or MOSFET's highest junction temperature",
    ),
    key(
        "led_trigger_current",
        "A",
        Bound::Max,
        "the LED current that certainly turns on the output of a photorelay or of an optocoupler with a logic output",
    ),
    key(
        "line_capacitance",
        "F",
        Bound::Any,
        "the capacitance a TVS or ESD array puts on one line, to ground",
    ),
    key(
        "load_min",
        "",
        Bound::Max,
        "the least load that a converter without feedback from its output needs, as a fraction of its full output",
    ),
    key(
        "loss_rise_40k",
        "W",
        Bound::Any,
        "the total loss that heats an inductor by 40 K",
    ),
    key(
        "low_speed_cap_load",
        "F",
        Bound::Max,
        "the highest load capacitance of a crystal that a low-speed (32.768 kHz) oscillator drives",
    ),
    key(
        "low_speed_esr",
        "Ω",
        Bound::Max,
        "the highest series resistance of a crystal that a low-speed (32.768 kHz) oscillator drives",
    ),
    key(
        "low_speed_gm_crit",
        "S",
        Bound::Max,
        "the highest critical gain of a crystal that a low-speed (32.768 kHz) oscillator drives: `min` at its lowest drive level, `max` at its highest",
    ),
    key(
        "luminous_current",
        "A",
        Bound::Any,
        "the forward current an LED's luminous intensity is given at",
    ),
    key(
        "luminous_intensity",
        "cd",
        Bound::Any,
        "an LED's luminous intensity on its axis",
    ),
    key(
        "melting_i2t",
        "A²s",
        Bound::Any,
        "a one-time fuse's melting integral (I²t) for a pulse too short for the heat to leave the element",
    ),
    key("memory_size", "B", Bound::Any, "what a memory part holds"),
    key(
        "noise_low_frequency",
        "V",
        Bound::Any,
        "an amplifier's input noise from 0.1 Hz to 10 Hz, from peak to peak",
    ),
    key(
        "offset_drift",
        "V/K",
        Bound::Any,
        "how far an amplifier's or ADC's input offset moves per kelvin",
    ),
    key(
        "offset_voltage",
        "V",
        Bound::Max,
        "the largest input offset voltage of an op-amp, as a magnitude",
    ),
    key(
        "on_resistance",
        "Ω",
        Bound::Max,
        "the highest resistance of a load switch between its input and its output, over temperature",
    ),
    key(
        "on_time_min",
        "s",
        Bound::Any,
        "the shortest on-time of a converter's switch",
    ),
    key(
        "osc_gm",
        "S",
        Bound::Min,
        "the least transconductance of an MCU's main crystal oscillator, for a datasheet that gives no critical gain",
    ),
    key(
        "osc_gm_crit",
        "S",
        Bound::Max,
        "the highest critical gain of a crystal that an MCU's main crystal oscillator starts",
    ),
    key(
        "osc_series_resistor",
        "Ω",
        Bound::Any,
        "the resistor the maker asks for between the main crystal oscillator's output and the crystal, against overdriving it",
    ),
    key(
        "out_footroom",
        "V",
        Bound::Max,
        "how far above its negative supply an amplifier's output stops",
    ),
    key(
        "out_headroom",
        "V",
        Bound::Max,
        "how far below its positive supply an amplifier's output stops",
    ),
    key(
        "output_cap",
        "F",
        Bound::Any,
        "the output capacitance a regulator is stable with",
    ),
    key(
        "output_cap_effective",
        "F",
        Bound::Any,
        "the capacitance a regulator needs at its output with what DC bias, tolerance and temperature take off already gone, where the datasheet asks for an effective value",
    ),
    key(
        "output_discharge",
        "Ω",
        Bound::Any,
        "the resistance a load switch or regulator puts from its output to ground while it is off",
    ),
    key(
        "output_esr",
        "Ω",
        Bound::Any,
        "the series resistance the output capacitor of a regulator needs or allows",
    ),
    key(
        "output_volts_i2c",
        "V",
        Bound::Any,
        "the output voltages that a regulator can be set to over I2C while it runs",
    ),
    key(
        "phy_address_reserved",
        "",
        Bound::Any,
        "an MDIO address that an Ethernet PHY gives a special meaning when strapped to it",
    ),
    key(
        "power_max",
        "W",
        Bound::Max,
        "the power a zener is rated to dissipate at 25 °C",
    ),
    key(
        "power_off_volts",
        "V",
        Bound::Max,
        "the voltage a supply has to fall below before the next power-on resets the part for certain",
    ),
    key(
        "rds_on",
        "Ω",
        Bound::Max,
        "a MOSFET's highest on-resistance at 25 °C at the gate voltage `rds_on_vgs`",
    ),
    key(
        "rds_on_10v",
        "Ω",
        Bound::Max,
        "the same at a gate voltage of 10 V",
    ),
    key(
        "rds_on_4v5",
        "Ω",
        Bound::Max,
        "the same at a gate voltage of 4.5 V",
    ),
    key(
        "rds_on_vgs",
        "V",
        Bound::Min,
        "the lowest gate voltage the on-resistance is specified at",
    ),
    key(
        "receiver_threshold",
        "V",
        Bound::Max,
        "the differential voltage above which a bus receiver certainly reads high",
    ),
    key(
        "ref_ohms",
        "Ω",
        Bound::Any,
        "the resistance between an amplifier's reference pin and each of its inputs",
    ),
    key(
        "ref_source_ohms",
        "Ω",
        Bound::Max,
        "the highest source resistance the datasheet allows at an amplifier's reference pin",
    ),
    key(
        "reference_drift",
        "1/K",
        Bound::Any,
        "how far a voltage reference's output moves per kelvin, as a fraction",
    ),
    key(
        "reference_error",
        "",
        Bound::Max,
        "how far a voltage reference's output is off at 25 °C, as a fraction",
    ),
    key(
        "reference_noise",
        "",
        Bound::Any,
        "a voltage reference's noise from 0.1 Hz to 10 Hz, from peak to peak, as a fraction of its output",
    ),
    key(
        "reference_voltage",
        "V",
        Bound::Any,
        "the output of a voltage reference",
    ),
    key(
        "reset_delay",
        "s",
        Bound::Any,
        "how long an MCU holds itself in reset after its supply has risen",
    ),
    key(
        "reset_threshold",
        "V",
        Bound::Any,
        "the falling voltage at which a supply supervisor resets, over temperature",
    ),
    key(
        "reverse_leakage",
        "A",
        Bound::Max,
        "the highest reverse leakage current of a zener or TVS at `reverse_leakage_volts`",
    ),
    key(
        "reverse_leakage_volts",
        "V",
        Bound::Max,
        "the reverse voltage that leakage is given at, for a TVS without it the stand-off voltage",
    ),
    key(
        "reverse_recovery",
        "s",
        Bound::Any,
        "a diode's reverse recovery time",
    ),
    key(
        "reverse_voltage_max",
        "V",
        Bound::Max,
        "the reverse voltage a diode or LED is rated for",
    ),
    key(
        "ripple_ratio",
        "",
        Bound::Any,
        "the recommended inductor ripple current as a fraction of the rated output current",
    ),
    key(
        "rise_time",
        "s",
        Bound::Any,
        "how long the edge of a clock part's output takes, by the datasheet's own thresholds",
    ),
    key(
        "soft_start_time",
        "s",
        Bound::Any,
        "the time a regulator takes to raise its output at start-up, where nothing on the board sets it",
    ),
    key(
        "sparkover",
        "V",
        Bound::Min,
        "the voltage at which a gas discharge tube fires when it rises slowly (100 V/s)",
    ),
    key(
        "standoff",
        "V",
        Bound::Max,
        "a TVS's reverse stand-off (working) voltage",
    ),
    key(
        "stray_inductance",
        "H",
        Bound::Any,
        "the leakage inductance of a common-mode choke, in series with the differential signal",
    ),
    key(
        "supply_current",
        "A",
        Bound::Any,
        "the current an IC takes from its supplies while it runs, all its supply pins together, without what its outputs drive",
    ),
    key(
        "supply_current_sleep",
        "A",
        Bound::Any,
        "the same while the part sleeps or is shut down",
    ),
    key(
        "switch_current_max",
        "A",
        Bound::Max,
        "the continuous drain or collector current a transistor is rated for, as a magnitude",
    ),
    key(
        "switch_limit",
        "A",
        Bound::Any,
        "the current at which a converter turns its own switch off in each cycle, for one with the switch inside",
    ),
    key(
        "switch_ohms_high",
        "Ω",
        Bound::Any,
        "the on-resistance of the switch at the higher voltage that a converter has inside, at 25 °C",
    ),
    key(
        "switch_ohms_low",
        "Ω",
        Bound::Any,
        "the same of its switch to ground",
    ),
    key(
        "theta_ja",
        "°C/W",
        Bound::Max,
        "the thermal resistance from junction to ambient of a part in its package",
    ),
    key(
        "tripped_ohms",
        "Ω",
        Bound::Max,
        "the highest resistance of a resettable fuse after it has tripped once",
    ),
    key(
        "ts_resistor",
        "Ω",
        Bound::Any,
        "the fixed resistor to ground that replaces the thermistor on a charger's temperature input",
    ),
    key(
        "unit_load",
        "",
        Bound::Max,
        "the load an RS-485 transceiver puts on the bus, in unit loads",
    ),
    key(
        "usb_pull_up",
        "Ω",
        Bound::Any,
        "the external D+ pull-up a USB 2.0 device asks for, 0 when it has one built in",
    ),
    key(
        "usb_rate",
        "bit/s",
        Bound::Max,
        "the highest bit rate a USB 2.0 transceiver signals at",
    ),
    key(
        "usb_series_resistor",
        "Ω",
        Bound::Any,
        "the resistor a USB 2.0 transceiver asks for in series with D+ and D-, 0 when it needs none",
    ),
    key(
        "uvlo",
        "V",
        Bound::Max,
        "the falling input voltage at which a converter's undervoltage lockout turns it off",
    ),
    key(
        "uvlo_hysteresis",
        "V",
        Bound::Any,
        "how far the input has to rise above `uvlo` before a converter's undervoltage lockout turns it on again",
    ),
    key(
        "varistor_voltage",
        "V",
        Bound::Min,
        "a varistor's voltage at 1 mA",
    ),
    key(
        "vds_max",
        "V",
        Bound::Max,
        "a MOSFET's drain-source rating, as a magnitude",
    ),
    key("vfb", "V", Bound::Any, "a regulator's feedback reference"),
    key(
        "vgs_max",
        "V",
        Bound::Max,
        "a MOSFET's gate-source rating, as a magnitude",
    ),
    key(
        "vgs_reverse_max",
        "V",
        Bound::Max,
        "a MOSFET's gate-source rating against the direction that turns it on, as a magnitude, where it is the smaller one",
    ),
    key(
        "vgs_th",
        "V",
        Bound::Any,
        "a MOSFET's gate threshold, as a magnitude",
    ),
    key("vin", "V", Bound::Any, "the recommended supply range"),
    key(
        "vin_abs_max",
        "V",
        Bound::Max,
        "the absolute maximum of the supply input",
    ),
    key("vout", "V", Bound::Any, "a fixed regulator's output"),
    key(
        "zener_voltage",
        "V",
        Bound::Any,
        "a zener's voltage at its test current",
    ),
];

/// A mistake in a part file: the entry it is in is not used
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartFileError {
    pub file: String,
    /// Where in the file (`part.TLV702.figures.vin`); empty when the file is not TOML
    pub key: String,
    pub message: String,
}

impl fmt::Display for PartFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.file)?;
        if !self.key.is_empty() {
            write!(f, "{}: ", self.key)?;
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for PartFileError {}

/// The database entries of a board's parts
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoardParts {
    pub entries: BTreeMap<PartId, PartEntry>,
    /// The mistakes in the part files, and the part numbers two entries match equally well
    pub errors: Vec<PartFileError>,
}

/// The files an entry may come from beside the embedded ones: name and text. A circuit file that an entry names
/// ([`is_circuit_file`]) is there in its text form.
pub type ProjectParts = BTreeMap<String, String>;

/// What the names of the embedded files begin with
const FILE_PREFIX: &str = "builtin:";

/// The text of the circuit file `circuit` beside the embedded part file `file`
fn embedded_circuit(file: &str, circuit: &str) -> Option<&'static str> {
    let (folder, _) = file.strip_prefix(FILE_PREFIX)?.rsplit_once('/')?;
    let path = format!("{folder}/{circuit}");
    let found = embedded::FILES.iter().find(|(name, _)| *name == path);
    found.map(|(_, text)| *text)
}

/// The embedded entries, read once, their circuits later; [`PartFileError`]s of the embedded files, none in a tested build
fn builtin() -> &'static (Vec<Entry>, Vec<PartFileError>) {
    static BUILTIN: OnceLock<(Vec<Entry>, Vec<PartFileError>)> = OnceLock::new();
    BUILTIN.get_or_init(|| {
        let mut errors = Vec::new();
        let entries = embedded::FILES
            .iter()
            .filter(|(name, _)| !is_circuit_file(name))
            .flat_map(|(name, text)| {
                let file = format!("{FILE_PREFIX}{name}");
                file::read_builtin(&file, text, embedded_circuit, &mut errors)
            })
            .collect();
        (entries, errors)
    })
}

/// The project's entries laid over the embedded ones: an entry replaces the embedded one of its name
struct Database<'a> {
    own: &'a [Entry],
    builtin: Vec<&'a Entry>,
}

/// What a part number finds
enum Found<'a> {
    Nothing,
    One(&'a Entry),
    Tie(&'a Entry, &'a Entry),
}

impl<'a> Database<'a> {
    fn new(own: &'a [Entry], builtin: &'a [Entry]) -> Database<'a> {
        Database {
            own,
            builtin: builtin
                .iter()
                .filter(|b| !own.iter().any(|o| o.name == b.name))
                .collect(),
        }
    }

    /// The entry with the longest literal prefix, a project's before an embedded one
    fn find(&self, number: &str) -> Found<'a> {
        let own = self.own.iter().map(|e| (e, true));
        let builtin = self.builtin.iter().map(|e| (*e, false));
        let mut fits: Vec<((usize, bool), &'a Entry)> = own
            .chain(builtin)
            .filter_map(|(e, own)| Some(((e.matches(number)?, own), e)))
            .collect();
        fits.sort_by_key(|(rank, _)| std::cmp::Reverse(*rank));
        match fits.as_slice() {
            [] => Found::Nothing,
            [(a, first), (b, second), ..] if a == b => Found::Tie(first, second),
            [(_, first), ..] => Found::One(first),
        }
    }
}

/// Whether an entry's documents are of this maker (`Raspberry Pi`); a name of one or two letters tells too little
fn is_of_maker(entry: &Entry, maker: &str) -> bool {
    let plain = |text: &str| {
        text.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let maker = plain(maker);
    maker.len() > 2 && entry.docs.iter().any(|d| plain(d).contains(&maker))
}

/// The entry of a Value beside MPNs that have none: some order codes do not name the part (`SC1510-A4` is an
/// RP2350). Every maker beside the MPNs has to be the entry's, or it would describe another maker's part.
fn by_value<'a>(database: &Database<'a>, value: &str, makers: &[&str]) -> Option<&'a Entry> {
    if !value.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    match database.find(value) {
        Found::One(entry) if makers.iter().all(|m| is_of_maker(entry, m)) => Some(entry),
        Found::One(_) | Found::Nothing | Found::Tie(..) => None,
    }
}

/// The part numbers a part is looked up by, the best first: its MPN fields; without one its Value; without a Value
/// that could be a part number its symbol's library name. A symbol is often drawn for another part than the one
/// fitted, so its name never speaks against a number on the part.
pub fn part_numbers<'a>(view: View<'a>, part: PartId) -> Vec<&'a str> {
    let mpns: Vec<&str> = mpns(view, part).into_iter().map(|(_, m)| m).collect();
    if !mpns.is_empty() {
        return mpns;
    }
    let value = view.value_text(part).unwrap_or_default().trim();
    if value.contains(|c: char| c.is_ascii_digit()) {
        return vec![value];
    }
    let lib_id = view.board.part(part).lib_id.as_str();
    vec![lib_id.rsplit_once(':').map_or(lib_id, |(_, name)| name)]
}

/// The entries of the project's files, each name once
fn project_entries(project: &ProjectParts, errors: &mut Vec<PartFileError>) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let named = |circuit: &str| project.get(circuit).map(String::as_str);
    let files = project.iter().filter(|(name, _)| !is_circuit_file(name));
    for (name, text) in files {
        for entry in file::read((name, Origin::Project), text, &named, errors) {
            match out.iter().find(|e| e.name == entry.name) {
                Some(first) => errors.push(PartFileError {
                    file: entry.file,
                    key: format!("part.{}", entry.name),
                    message: format!("{} already has an entry of this name", first.file),
                }),
                None => out.push(entry),
            }
        }
    }
    out
}

/// The names of the built-in entries that hold a circuit, sorted
pub fn builtin_circuits() -> Vec<&'static str> {
    let entries = builtin().0.iter();
    let own = entries.filter(|e| e.has_circuit());
    let mut names: Vec<&str> = own.map(|e| e.name.as_str()).collect();
    names.sort_unstable();
    names
}

/// An entry of a part file that holds a circuit
#[derive(Clone, Debug, PartialEq)]
pub struct CircuitEntry {
    pub name: String,
    pub file: String,
    pub circuit: Arc<PartCircuit>,
}

/// The entries that hold a circuit, sorted by name: the project's laid over the built-in ones, as for a board. With the
/// mistakes in the project's files, whose entries are left out.
pub fn circuits_of(project: &ProjectParts) -> (Vec<CircuitEntry>, Vec<PartFileError>) {
    let mut errors = Vec::new();
    let own = project_entries(project, &mut errors);
    let database = Database::new(&own, &builtin().0);
    let entries = database.own.iter().chain(database.builtin.iter().copied());
    let mut out: Vec<CircuitEntry> = entries
        .filter_map(|entry| {
            Some(CircuitEntry {
                name: entry.name.clone(),
                file: entry.file.clone(),
                circuit: Arc::clone(entry.data().circuit.as_ref()?),
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    (out, errors)
}

/// The entry of each part number, `None` for one that no entry or several match: for a part that names several, of
/// which [`BoardParts`] keeps the first
pub fn entries_of(project: &ProjectParts, numbers: &[&str]) -> Vec<Option<PartEntry>> {
    let own = project_entries(project, &mut Vec::new());
    let database = Database::new(&own, &builtin().0);
    numbers
        .iter()
        .map(|number| match database.find(number) {
            Found::One(entry) => Some(PartEntry {
                file: entry.file.clone(),
                entry: entry.name.clone(),
                data: entry.data_of(number),
            }),
            Found::Nothing | Found::Tie(..) => None,
        })
        .collect()
}

impl BoardParts {
    /// The entry of every fitted part that one matches
    pub fn of(view: View, project: &ProjectParts) -> BoardParts {
        let (builtin, builtin_errors) = builtin();
        let mut errors = builtin_errors.clone();
        let own = project_entries(project, &mut errors);
        let database = Database::new(&own, builtin);
        let mut entries = BTreeMap::new();
        for part in view.fitted_components() {
            let mut found = part_numbers(view, part)
                .into_iter()
                .map(|number| (number, database.find(number)))
                .find(|(_, found)| !matches!(found, Found::Nothing));
            if found.is_none() {
                let mpns = mpn_entries(view, part);
                let makers: Vec<&str> = mpns.iter().filter_map(|m| Some(m.maker?.1)).collect();
                let value = view.value_text(part).unwrap_or_default().trim();
                found = by_value(&database, value, &makers).map(|e| (value, Found::One(e)));
            }
            if let Some((number, found)) = found {
                match found {
                    Found::Nothing => {}
                    Found::One(entry) => {
                        entries.insert(
                            part,
                            PartEntry {
                                file: entry.file.clone(),
                                entry: entry.name.clone(),
                                data: entry.data_of(number),
                            },
                        );
                    }
                    Found::Tie(a, b) => {
                        let tie = PartFileError {
                            file: a.file.clone(),
                            key: format!("part.{}.match", a.name),
                            message: format!(
                                "`{number}` fits {} of {} equally well: neither is used",
                                b.name, b.file
                            ),
                        };
                        if !errors.contains(&tie) {
                            errors.push(tie);
                        }
                    }
                }
            }
        }
        BoardParts { entries, errors }
    }

    pub fn get(&self, part: PartId) -> Option<&PartEntry> {
        self.entries.get(&part)
    }
}

pub use crate::mcu::mcu_pins;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// The texts a part of the test schematics could be looked up by: every property value and every symbol name
    fn schematic_numbers() -> BTreeSet<String> {
        fn walk(dir: &Path, out: &mut BTreeSet<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "kicad_sch") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let quoted = |rest: &str, n: usize| rest.split('"').nth(n).map(str::to_owned);
                    out.extend(
                        text.split("(property ")
                            .skip(1)
                            .filter_map(|r| quoted(r, 3)),
                    );
                    let ids = text.split("(lib_id ").skip(1).filter_map(|r| quoted(r, 1));
                    out.extend(ids.filter_map(|id| Some(id.split_once(':')?.1.to_owned())));
                }
            }
        }
        let mut out = BTreeSet::new();
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        walk(&sources, &mut out);
        // Descriptions and links are no part numbers
        out.retain(|t| !t.contains(char::is_whitespace) && !t.contains("://"));
        out
    }

    #[test]
    fn the_prefix_rejects_only_what_the_whole_pattern_rejects() {
        let patterns: Vec<_> = builtin().0.iter().flat_map(Entry::all_patterns).collect();
        let mut numbers = schematic_numbers();
        assert!(numbers.len() > 1000 && patterns.len() > 100);
        let odd = [
            "", "*", "?", "***", "[AB]", "Ω", "µ", "é*", "ß", "TLV", "tlv702é",
        ];
        numbers.extend(odd.map(str::to_owned));
        let numbers: Vec<String> = numbers.into_iter().collect();
        let same = |p: &pattern::Pattern, number: &str| {
            let (short, full) = (p.matches(number), p.matches_in_full(number));
            assert_eq!(short, full, "{} on {number:?}", p.text);
            full
        };
        let found: usize = std::thread::scope(|s| {
            let parts = patterns.chunks(patterns.len().div_ceil(3));
            let threads: Vec<_> = parts
                .map(|part| {
                    let numbers = &numbers;
                    s.spawn(move || {
                        let on =
                            |p: &&pattern::Pattern| numbers.iter().filter(|n| same(p, n)).count();
                        part.iter().map(on).sum::<usize>()
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).sum()
        });
        assert!(found > 0);
        // Numbers made from the patterns, each on its own pattern and those beside it in the files
        for (i, p) in patterns.iter().enumerate() {
            let prefix: String = p.text.chars().take(p.literal).collect();
            let less: String = p.text.chars().take(p.literal - 1).collect();
            let filled = p.text.replace(['*', '?'], "7");
            let made = [
                p.text.clone(),
                p.text.to_lowercase(),
                format!("{prefix}{prefix}"),
                format!("{less}{prefix}"),
                format!("{prefix}é{prefix}"),
                format!("{less}Ω"),
                format!(" {prefix}"),
                filled.to_lowercase(),
                filled,
                prefix,
                less,
            ];
            for q in &patterns[i.saturating_sub(20)..(i + 20).min(patterns.len())] {
                for number in &made {
                    same(q, number);
                }
            }
        }
    }

    fn entry(name: &str, pattern: &str) -> Entry {
        let text = format!("[[part]]\nname = \"{name}\"\nmatch = [\"{pattern}\"]\n");
        let mut errors = Vec::new();
        let mut entries = file::read(
            ("test.toml", Origin::Project),
            &text,
            &|_| None,
            &mut errors,
        );
        assert_eq!(errors, []);
        entries.remove(0)
    }

    fn found(database: &Database, number: &str) -> Option<String> {
        match database.find(number) {
            Found::One(e) => Some(e.name.clone()),
            Found::Nothing | Found::Tie(..) => None,
        }
    }

    #[test]
    fn figures_sorted() {
        assert!(FIGURES.windows(2).all(|w| w[0].key < w[1].key));
    }

    #[test]
    fn embedded_files_have_no_mistakes() {
        let (entries, errors) = builtin();
        let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
        assert_eq!(errors, Vec::<String>::new());
        // Their circuits are read later, where no mistake is told: here all are
        for (name, text) in embedded::FILES {
            let file = format!("{FILE_PREFIX}{name}");
            let mut errors = Vec::new();
            let named = |circuit: &str| embedded_circuit(&file, circuit);
            if is_circuit_file(name) {
                continue;
            }
            let whole = file::read((&file, Origin::BuiltIn), text, &named, &mut errors);
            let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
            assert_eq!(errors, Vec::<String>::new());
            for entry in whole {
                let early = entries.iter().find(|e| e.name == entry.name).unwrap();
                assert_eq!(early.data(), entry.data(), "{name}");
                assert_eq!(early.has_circuit(), entry.has_circuit(), "{name}");
            }
        }
        assert_eq!(file::ties(entries), BTreeSet::new());
        let names: BTreeSet<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names.len(), entries.len(), "an entry name used twice");
    }

    #[test]
    fn every_builtin_script_has_a_table() {
        let mut names = Vec::new();
        for entry in builtin().0.iter().filter(|e| e.has_circuit()) {
            let circuit = entry.data().circuit.as_ref().unwrap();
            for object in &circuit.flat().objects {
                if matches!(object.body, circuit_model::kinds::Body::Scripted(_)) {
                    let table = circuit.script(object.id);
                    assert!(table.is_ok_and(|t| !t.pairs.is_empty()), "{}", entry.name);
                    names.push(entry.name.as_str());
                }
            }
        }
        assert!(names.contains(&"TMUX1108"), "{names:?}");
    }

    #[test]
    fn a_script_of_the_project_is_refused_also_under_a_builtin_name() {
        // The very text that runs as a built-in file
        let found = |(name, _): &&(&str, &str)| *name == "ti/tmux1108.toml";
        let (name, text) = embedded::FILES.iter().find(found).unwrap();
        let files = [("own.toml".to_owned()), format!("{FILE_PREFIX}{name}")];
        for file in files {
            let project = ProjectParts::from([(file, (*text).to_owned())]);
            let (entries, errors) = circuits_of(&project);
            assert_eq!(errors, []);
            let own = entries.iter().find(|e| e.name == "TMUX1108").unwrap();
            let mut objects = own.circuit.flat().objects.iter();
            let scripted = objects.find(|o| o.name == "MUX").unwrap();
            let why = own.circuit.script(scripted.id).unwrap_err();
            assert!(why.contains("a file of the project"), "{why}");
        }
    }

    // A number that two entries match equally well gets the data of neither, so a variant has to be as narrow as its
    // entry: what pin 1 does (E, S or N) in both, and the standard drive strength (`-`) for the rise time
    #[test]
    fn a_variant_keeps_the_data_of_its_entry() {
        let numbers = [
            "SiT8008BC-12-33E-25.000000",
            "SiT8008BC-12-33N-25.000000",
            "SiT8008BCL12-33E-25.000000",
        ];
        let entries = entries_of(&BTreeMap::new(), &numbers);
        let found: Vec<(&str, bool, bool)> = entries
            .iter()
            .map(|e| {
                let e = e.as_ref().expect("one entry matches the number");
                let has_rise_time = e.data.figures.contains_key("rise_time");
                (e.entry.as_str(), has_rise_time, e.data.pins.is_empty())
            })
            .collect();
        assert_eq!(
            found,
            [
                ("SiT8008B", true, false),
                ("SiT8008B-NC", true, false),
                ("SiT8008B", false, false)
            ]
        );
    }

    #[test]
    fn embedded_variants_do_not_tie() {
        for e in &builtin().0 {
            for (i, a) in e.variants.iter().enumerate() {
                for b in &e.variants[i + 1..] {
                    for p in &a.patterns {
                        assert!(
                            !b.patterns
                                .iter()
                                .any(|q| p.literal == q.literal && p.overlaps(q)),
                            "{}: `{}`",
                            e.name,
                            p.text
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_file_is_embedded() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("parts");
        let mut on_disk = BTreeSet::new();
        for maker in std::fs::read_dir(&root).unwrap() {
            let maker = maker.unwrap().path();
            for file in std::fs::read_dir(&maker).unwrap() {
                let file = file.unwrap().path();
                let name = file.strip_prefix(&root).unwrap();
                on_disk.insert(name.to_str().unwrap().replace('\\', "/"));
            }
        }
        let listed: BTreeSet<String> = embedded::FILES
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect();
        assert_eq!(listed, on_disk);
    }

    #[test]
    fn the_longest_literal_prefix_wins() {
        let builtin = [entry("A", "EX100*"), entry("B", "EX1003*")];
        let database = Database::new(&[], &builtin);
        assert_eq!(found(&database, "EX10033").as_deref(), Some("B"));
        assert_eq!(found(&database, "EX10018").as_deref(), Some("A"));
        let tied = [entry("A", "EX100*"), entry("B", "EX100?3")];
        let database = Database::new(&[], &tied);
        assert!(matches!(database.find("EX10033"), Found::Tie(..)));
        assert_eq!(found(&database, "EX10018").as_deref(), Some("A"));
    }

    #[test]
    fn project_entries_lie_over_the_embedded() {
        let builtin = [entry("A", "EX100*"), entry("B", "EX200*")];
        let own = [entry("A", "EX1001*"), entry("C", "EX200*")];
        let database = Database::new(&own, &builtin);
        assert_eq!(found(&database, "EX10033"), None, "the entry is replaced");
        assert_eq!(found(&database, "EX10018").as_deref(), Some("A"));
        assert_eq!(found(&database, "EX200").as_deref(), Some("C"));
    }

    #[test]
    fn the_figures_of_each_number() {
        let entries = entries_of(&BTreeMap::new(), &["TLV70218DBVR", "TLV70233DBVR", "none"]);
        let outputs: Vec<Option<f64>> = entries
            .iter()
            .map(|e| e.as_ref()?.data.figures.get("vout")?.typ)
            .collect();
        assert_eq!(outputs, [Some(1.8), Some(3.3), None]);
    }

    #[test]
    fn a_value_beside_an_order_code() {
        let mut ex = entry("A", "EX100*");
        ex.docs = vec!["Example Semi EX100, DS1 Rev. 3".to_owned()];
        let builtin = [ex];
        let database = Database::new(&[], &builtin);
        let found = |value, makers: &[&str]| by_value(&database, value, makers).is_some();
        assert!(found("EX100B", &[]));
        assert!(found("EX100B", &["Example-Semi"]));
        assert!(!found("EX100B", &["Example Semi", "Other Maker"]));
        assert!(!found("EX100B", &["EX"]), "too short to tell");
        assert!(!found("EX200", &[]));
    }

    #[test]
    fn a_project_entry_takes_the_circuit_of_the_embedded_one_away() {
        let (all, errors) = circuits_of(&BTreeMap::new());
        assert_eq!(errors, []);
        assert!(all.iter().any(|c| c.name == "TXS0102"));
        let text = "[[part]]\nname = \"TXS0102\"\nmatch = [\"TXS0102*\"]\n".to_owned();
        let (own, errors) = circuits_of(&BTreeMap::from([("a.toml".to_owned(), text)]));
        assert_eq!(errors, []);
        assert!(own.iter().all(|c| c.name != "TXS0102"));
        assert_eq!(own.len() + 1, all.len());
    }

    #[test]
    fn a_name_in_two_project_files() {
        let text = "[[part]]\nname = \"A\"\nmatch = [\"EX100*\"]\n".to_owned();
        let project = BTreeMap::from([
            ("a.toml".to_owned(), text.clone()),
            ("b.toml".to_owned(), text),
        ]);
        let mut errors = Vec::new();
        assert_eq!(project_entries(&project, &mut errors).len(), 1);
        let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
        assert_eq!(
            errors,
            ["b.toml: part.A: a.toml already has an entry of this name"]
        );
    }
}
