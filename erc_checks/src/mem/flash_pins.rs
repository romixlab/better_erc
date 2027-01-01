//! The pins of a serial flash memory: SPI, QSPI and octal

use crate::Ctx;
use crate::usb::connected;
use erc_model::class::MemoryKind;
use erc_model::{PartClass, PartId, PinId};
use std::collections::BTreeMap;

const CLOCKS: &[&str] = &["C", "CK", "CLK", "SCK", "SCLK", "CKP", "CLKP", "SCLKP"];

const SELECTS: &[&str] = &["CS", "S", "CE", "SS", "NCS", "CSN", "CSB", "CS1"];

const STROBES: &[&str] = &["DQS", "DS", "RWDS", "DQSM"];

/// The data lines of an octal memory
pub(crate) const OCTAL_LINES: usize = 8;

/// The interface pins of a serial flash memory
pub(crate) struct FlashPins {
    pub part: PartId,
    pub clock: PinId,
    pub selects: Vec<PinId>,
    /// The output of the data strobe, on octal memories
    pub strobe: Option<PinId>,
    /// IO0 to IO7, as far as the memory has them
    pub data: BTreeMap<usize, PinId>,
}

impl FlashPins {
    /// The pins of a fitted flash memory with a clock and a chip select; `None` for another part and for a parallel
    /// flash
    pub(crate) fn of(cx: &Ctx, part: PartId) -> Option<FlashPins> {
        let class = PartClass::Memory {
            kind: Some(MemoryKind::Flash),
        };
        if !cx.fitted(part) || cx.classes().get(part) != class {
            return None;
        }
        let b = cx.board();
        let mut clock = None;
        let mut strobe = None;
        let mut selects = Vec::new();
        let mut data = BTreeMap::new();
        for pin in &b.part(part).pins {
            for word in words(&b.pin(*pin).name) {
                let is = |names: &[&str]| names.contains(&word.as_str());
                if is(CLOCKS) {
                    clock = clock.or(Some(*pin));
                } else if is(STROBES) {
                    strobe = strobe.or(Some(*pin));
                } else if is(SELECTS) {
                    selects.push(*pin);
                } else if let Some(line) = data_line(&word) {
                    data.entry(line).or_insert(*pin);
                }
            }
        }
        if selects.is_empty() {
            return None;
        }
        Some(FlashPins {
            part,
            clock: clock?,
            selects,
            strobe,
            data,
        })
    }

    /// How many of the data lines are on a net of a signal
    pub(crate) fn wired_lines(&self, cx: &Ctx) -> usize {
        self.data
            .values()
            .filter(|pin| {
                connected(cx, **pin).is_some_and(|net| !cx.power().is_power_net(net))
            })
            .count()
    }
}

/// The functions of a pin name without marks: `~{RESET}/DQ3` is `RESET` and `DQ3`
fn words(name: &str) -> Vec<String> {
    name.split(['/', '(', ')', ' '])
        .map(|word| {
            word.chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|c| c.to_ascii_uppercase())
                .collect::<String>()
        })
        .filter(|word| !word.is_empty())
        .collect()
}

/// The number of a data line: 3 for `DQ3`, `SIO3`, `IO3` and `D3`
fn data_line(word: &str) -> Option<usize> {
    let digits = ["SIO", "DQ", "IO", "D"]
        .iter()
        .find_map(|stem| word.strip_prefix(stem))?;
    let line = digits.parse::<usize>().ok()?;
    (line < OCTAL_LINES).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::{data_line, words};

    #[test]
    fn names_of_flash_pins() {
        assert_eq!(words("DQ2/W#"), ["DQ2", "W"]);
        assert_eq!(words("~{HOLD}/~{RESET}(IO_{3})"), ["HOLD", "RESET", "IO3"]);
        for (word, line) in [
            ("DQ7", Some(7)),
            ("SIO0", Some(0)),
            ("D3", Some(3)),
            ("DQS", None),
            ("DQ8", None),
            ("DNU", None),
        ] {
            assert_eq!(data_line(word), line, "{word}");
        }
    }
}
