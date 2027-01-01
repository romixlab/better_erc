//! USB bridges: the ICs and modules that turn USB into a UART or a JTAG port for a PC

use super::named_pins;
use crate::Ctx;
use crate::short::described;
use erc_analysis::interface::usb_data;
use erc_analysis::names::Half;
use erc_analysis::pin_name::PinFunction;
use erc_model::{EcadPinType, PartId, PinId};
use std::collections::BTreeMap;

/// How the part numbers of USB bridges begin
const FAMILIES: &[&str] = &[
    "ft230x",
    "ft231x",
    "ft232",
    "ft234x",
    "ft2232",
    "ft4232",
    "cp2101",
    "cp2102",
    "cp2103",
    "cp2104",
    "cp2105",
    "cp2108",
    "ch340",
    "ch341",
    "ch342",
    "ch343",
    "ch344",
    "ch347",
    "ch9102",
    "pl2303",
    "mcp2200",
    "mcp2221",
    "cy7c65211",
    "cy7c65213",
    "tusb3410",
];

/// What a description calls a USB bridge. A modem or a receiver with both ports is none.
const WORDS: &[&str] = &[
    "usb to uart",
    "usb to serial",
    "usb to basic uart",
    "usb to jtag",
    "usb-to-uart",
    "usb-to-serial",
    "usb-to-jtag",
    "usb uart bridge",
    "usb serial converter",
];

/// The fitted USB bridges
pub(crate) fn usb_bridges(cx: &Ctx) -> Vec<PartId> {
    cx.view()
        .fitted_components()
        .filter(|part| is_usb_bridge(cx, *part))
        .collect()
}

fn is_usb_bridge(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let class = cx.classes().get(part);
    if !class.is_ic() || class.is_programmable() {
        return false;
    }
    let p = b.part(part);
    let value = cx.view().field(part, "Value").unwrap_or("");
    if of_family(&p.lib_id) || of_family(value) {
        return true;
    }
    let text = described(cx, part);
    let has = |half: Half| {
        p.pins
            .iter()
            .any(|pin| usb_data(&b.pin(*pin).name) == Some(half))
    };
    WORDS.iter().any(|word| text.contains(word)) && has(Half::Pos) && has(Half::Neg)
}

/// Whether a word of a library id or a value is the number of a USB bridge
fn of_family(text: &str) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| FAMILIES.iter().any(|family| word.starts_with(family)))
}

/// The UARTs of a USB bridge, each by the pin it sends on and the one it receives on
pub(crate) fn uarts(cx: &Ctx, bridge: PartId) -> Vec<(PinId, PinId)> {
    let b = cx.board();
    let mut by_channel: BTreeMap<String, [Option<PinId>; 2]> = BTreeMap::new();
    for (pin, named) in named_pins(cx, bridge) {
        let side = match named.function {
            PinFunction::UartTx => 0,
            PinFunction::UartRx => 1,
            _ => continue,
        };
        by_channel.entry(named.instance).or_default()[side] = Some(pin);
    }
    for pin in &b.part(bridge).pins {
        if let Some((channel, side)) = channel_pin(&b.pin(*pin).name) {
            by_channel.entry(channel).or_default()[side] = Some(*pin);
        }
    }
    by_channel
        .into_values()
        .filter_map(|[sends, receives]| Some((sends?, receives?)))
        // A symbol may name its pins after the lines of the MCU
        .filter(|(sends, _)| b.pin(*sends).etype.get() != Some(&EcadPinType::Input))
        .collect()
}

/// The channel of a pin named by its place in an FTDI port, and whether it sends (0) or receives (1) as a UART:
/// `BDBUS0` and `BDBUS1`
fn channel_pin(name: &str) -> Option<(String, usize)> {
    let (channel, line) = name.trim().split_once("DBUS")?;
    let side = match line {
        "0" => 0,
        "1" => 1,
        _ => return None,
    };
    matches!(channel, "A" | "B" | "C" | "D").then(|| (format!("{channel}DBUS"), side))
}

#[cfg(test)]
mod tests {
    use super::{channel_pin, of_family};

    #[test]
    fn bridges_by_number() {
        for name in [
            "Interface_USB:FT2232HL",
            "CP2102N-Axx-xQFN24",
            "Interface_USB:CH340C",
        ] {
            assert!(of_family(name), "{name}");
        }
        for name in ["Interface_USB:USB2514B_Bi", "USBLC6-2SC6", "FT601Q"] {
            assert!(!of_family(name), "{name}");
        }
    }

    #[test]
    fn channels_of_a_port() {
        assert_eq!(channel_pin("BDBUS0"), Some(("BDBUS".to_owned(), 0)));
        assert_eq!(channel_pin("ADBUS1"), Some(("ADBUS".to_owned(), 1)));
        for name in ["ADBUS2", "ACBUS0", "CDBUS", "TXD"] {
            assert_eq!(channel_pin(name), None, "{name}");
        }
    }
}
