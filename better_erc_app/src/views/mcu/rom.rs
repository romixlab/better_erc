//! What the table says of each pin's part in the ROM bootloader, from the part data.

use better_erc::analysis::controller::RomPorts;
use better_erc::model::part_data::PartEntry;
use better_erc::model::{Board, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// What the table says of a pin the bootloader leaves alone
pub(super) const NOT_USED: &str = "not used";

/// The pins the ROM bootloader of one part uses
pub(super) struct RomUse {
    /// `USART1, drives high`, with the document that says so
    pub pins: BTreeMap<PinId, (String, String)>,
    /// The pins of an interface that has others missing in the symbol, each with why its use is not known
    pub unsure: BTreeMap<PinId, String>,
    /// What is to know of the pins in neither map
    pub rest: String,
}

/// The use the ROM of `part` makes of its pins; `None` when the part data does not tell
pub(super) fn rom_uses(board: &Board, part: PartId, entry: &PartEntry) -> Option<RomUse> {
    let interfaces = &entry.data.rom_interfaces;
    if interfaces.is_empty() {
        return None;
    }
    let ports = RomPorts::of(board, part, interfaces);
    let mut uses: BTreeMap<PinId, (Vec<String>, BTreeSet<&str>)> = BTreeMap::new();
    for port in &ports.matched {
        for (name, pin) in port.data.pins.iter().zip(&port.pins) {
            let does = match port.data.drives_high.contains(name) {
                true => "drives high",
                false => "listens",
            };
            let (texts, docs) = uses.entry(*pin).or_default();
            texts.push(format!("{}, {does}", port.data.name));
            docs.insert(&port.data.doc);
        }
    }
    let mut unsure: BTreeMap<PinId, String> = BTreeMap::new();
    for port in &ports.unmatched {
        let why = format!(
            "The bootloader uses {} on {}, and not each of them is a pin of its own in the symbol",
            port.data.name,
            port.data.pins.join(", ")
        );
        unsure.extend(port.pins.iter().map(|pin| (*pin, why.clone())));
    }
    let pins = uses.into_iter().map(|(pin, (mut texts, docs))| {
        texts.dedup();
        let docs: Vec<&str> = docs.into_iter().collect();
        (pin, (texts.join("; "), docs.join("; ")))
    });
    Some(RomUse {
        pins: pins.collect(),
        unsure,
        rest: "Not among the pins the part data lists; it leaves out the chip select of an SPI"
            .to_owned(),
    })
}
