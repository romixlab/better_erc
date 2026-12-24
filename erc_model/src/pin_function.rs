//! What a pin is for when the project file says so: the functions it can name, and the pin name each one reads as.

use serde::{Deserialize, Serialize};

/// A function the project file can give a pin
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FunctionKind {
    /// Turns the part or one of its outputs on
    Enable,
    /// Turns the drivers of a logic part on
    OutputEnable,
    Reset,
    /// Puts the part to sleep or shuts it down
    Standby,
    /// Chip select, also SPI's
    ChipSelect,
    WriteProtect,
    Hold,
    PowerGood,
    Fault,
    Interrupt,
    /// Read once at power-up
    Strap,
    /// Sets the part's bus address
    Address,
    Mode,
    Direction,
    /// Feedback of a converter
    Feedback,
    Compensation,
    SoftStart,
    /// A resistor or voltage on it sets a limit or a rate
    Setting,
    Reference,
    /// Current or voltage sense input
    Sense,
    AnalogInput,
    AnalogOutput,
    CrystalIn,
    CrystalOut,
    ClockIn,
    ClockOut,
    Thermistor,
    /// A signal line with no other function
    Data,
    /// A port the firmware sets
    Gpio,
    Swdio,
    Swclk,
    Swo,
    Tck,
    Tms,
    Tdi,
    Tdo,
    UartTx,
    UartRx,
    UartRts,
    UartCts,
    SpiSck,
    SpiMosi,
    SpiMiso,
    I2cScl,
    I2cSda,
}

/// A row of the table of functions
struct Row {
    kind: FunctionKind,
    /// The word in the project file
    word: &'static str,
    /// The pin name it reads as: active high, or without a level
    text: &'static str,
    /// The pin name when active low and whether that is the usual level; `None` for a function without a level
    low: Option<(&'static str, bool)>,
}

const fn plain(kind: FunctionKind, word: &'static str, text: &'static str) -> Row {
    Row {
        kind,
        word,
        text,
        low: None,
    }
}

const fn level(
    kind: FunctionKind,
    word: &'static str,
    text: &'static str,
    low: &'static str,
    usually_low: bool,
) -> Row {
    Row {
        kind,
        word,
        text,
        low: Some((low, usually_low)),
    }
}

/// Every function once, in the order of [`FunctionKind`]
const ROWS: [Row; 45] = [
    level(FunctionKind::Enable, "enable", "EN", "~{EN}", false),
    level(
        FunctionKind::OutputEnable,
        "output_enable",
        "OE",
        "~{OE}",
        true,
    ),
    level(FunctionKind::Reset, "reset", "RESET", "~{RESET}", true),
    level(FunctionKind::Standby, "standby", "SHDN", "~{SHDN}", true),
    level(FunctionKind::ChipSelect, "chip_select", "CS", "~{CS}", true),
    level(
        FunctionKind::WriteProtect,
        "write_protect",
        "WP",
        "~{WP}",
        true,
    ),
    level(FunctionKind::Hold, "hold", "HOLD", "~{HOLD}", true),
    level(
        FunctionKind::PowerGood,
        "power_good",
        "PGOOD",
        "~{PGOOD}",
        false,
    ),
    level(FunctionKind::Fault, "fault", "FAULT", "~{FAULT}", true),
    level(FunctionKind::Interrupt, "interrupt", "INT", "~{INT}", true),
    plain(FunctionKind::Strap, "strap", "STRAP"),
    plain(FunctionKind::Address, "address", "ADDR"),
    plain(FunctionKind::Mode, "mode", "MODE"),
    plain(FunctionKind::Direction, "direction", "DIR"),
    plain(FunctionKind::Feedback, "feedback", "FB"),
    plain(FunctionKind::Compensation, "compensation", "COMP"),
    // Not `SS`, which is SPI's chip select
    plain(FunctionKind::SoftStart, "soft_start", "SOFTSTART"),
    plain(FunctionKind::Setting, "setting", "ISET"),
    plain(FunctionKind::Reference, "reference", "VREF"),
    plain(FunctionKind::Sense, "sense", "SENSE"),
    plain(FunctionKind::AnalogInput, "analog_input", "AIN"),
    plain(FunctionKind::AnalogOutput, "analog_output", "AOUT"),
    plain(FunctionKind::CrystalIn, "crystal_in", "XIN"),
    plain(FunctionKind::CrystalOut, "crystal_out", "XOUT"),
    plain(FunctionKind::ClockIn, "clock_in", "CLKIN"),
    plain(FunctionKind::ClockOut, "clock_out", "CLKOUT"),
    plain(FunctionKind::Thermistor, "thermistor", "NTC"),
    // Not `DATA`, which is a line of several buses
    plain(FunctionKind::Data, "data", "SIGNAL"),
    plain(FunctionKind::Gpio, "gpio", "GPIO"),
    plain(FunctionKind::Swdio, "swdio", "SWDIO"),
    plain(FunctionKind::Swclk, "swclk", "SWCLK"),
    plain(FunctionKind::Swo, "swo", "SWO"),
    plain(FunctionKind::Tck, "tck", "TCK"),
    plain(FunctionKind::Tms, "tms", "TMS"),
    plain(FunctionKind::Tdi, "tdi", "TDI"),
    plain(FunctionKind::Tdo, "tdo", "TDO"),
    plain(FunctionKind::UartTx, "uart_tx", "TXD"),
    plain(FunctionKind::UartRx, "uart_rx", "RXD"),
    plain(FunctionKind::UartRts, "uart_rts", "RTS"),
    plain(FunctionKind::UartCts, "uart_cts", "CTS"),
    plain(FunctionKind::SpiSck, "spi_sck", "SCK"),
    plain(FunctionKind::SpiMosi, "spi_mosi", "MOSI"),
    plain(FunctionKind::SpiMiso, "spi_miso", "MISO"),
    plain(FunctionKind::I2cScl, "i2c_scl", "SCL"),
    plain(FunctionKind::I2cSda, "i2c_sda", "SDA"),
];

impl FunctionKind {
    fn row(self) -> &'static Row {
        // The tests hold the table to the order of the enum
        &ROWS[self as usize]
    }

    /// Every function, in the order the docs list them
    pub fn all() -> impl Iterator<Item = FunctionKind> {
        ROWS.iter().map(|r| r.kind)
    }

    /// The word in the project file (`power_good`)
    pub fn name(self) -> &'static str {
        self.row().word
    }

    /// The function of a word in the project file
    pub fn from_name(word: &str) -> Option<FunctionKind> {
        ROWS.iter().find(|r| r.word == word).map(|r| r.kind)
    }

    /// Whether the function is active at one level (an enable, a reset)
    pub fn has_level(self) -> bool {
        self.row().low.is_some()
    }
}

/// The function the project file gives a pin, with its active level
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StatedFunction {
    pub kind: FunctionKind,
    /// Always false for a function without a level
    pub active_low: bool,
}

impl StatedFunction {
    /// The function at its usual level: a reset active low, an enable active high
    pub fn usual(kind: FunctionKind) -> StatedFunction {
        StatedFunction {
            kind,
            active_low: kind.row().low.is_some_and(|(_, usually)| usually),
        }
    }

    /// The pin name the function reads as (`~{RESET}`), for everything that reads a function out of a name
    pub fn text(self) -> &'static str {
        let row = self.kind.row();
        match row.low {
            Some((low, _)) if self.active_low => low,
            _ => row.text,
        }
    }

    /// In words, for reports: `power good, active high`, `feedback`
    pub fn words(self) -> String {
        let name = self.kind.name().replace('_', " ");
        match (self.kind.has_level(), self.active_low) {
            (false, _) => name,
            (true, true) => format!("{name}, active low"),
            (true, false) => format!("{name}, active high"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_table_has_every_function_once_and_in_order() {
        for (i, row) in ROWS.iter().enumerate() {
            assert_eq!(row.kind as usize, i, "{}", row.word);
            assert_eq!(FunctionKind::from_name(row.word), Some(row.kind));
        }
        assert_eq!(FunctionKind::I2cSda as usize + 1, ROWS.len());
        let words: BTreeSet<&str> = ROWS.iter().map(|r| r.word).collect();
        let texts: BTreeSet<&str> = ROWS.iter().map(|r| r.text).collect();
        assert_eq!((words.len(), texts.len()), (ROWS.len(), ROWS.len()));
    }

    #[test]
    fn the_level_is_the_usual_one_unless_given() {
        let reset = StatedFunction::usual(FunctionKind::Reset);
        assert_eq!(
            (reset.text(), reset.words()),
            ("~{RESET}", "reset, active low".to_owned())
        );
        let high = StatedFunction {
            active_low: false,
            ..reset
        };
        assert_eq!(high.text(), "RESET");
        let good = StatedFunction::usual(FunctionKind::PowerGood);
        assert_eq!(good.words(), "power good, active high");
        let feedback = StatedFunction::usual(FunctionKind::Feedback);
        assert_eq!(
            (feedback.text(), feedback.words()),
            ("FB", "feedback".to_owned())
        );
    }
}
