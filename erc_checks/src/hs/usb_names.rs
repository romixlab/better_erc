//! The speed of a USB 2.0 pair that its names tell: the words `USB_FS`, `USBFS` and `OTG_FS`

use crate::Ctx;
use erc_analysis::graph::net_pins;
use erc_analysis::names::base;
use erc_model::{NetId, PinId};
use std::collections::BTreeSet;

/// The bit rate of full speed, by the USB 2.0 specification
const FULL_SPEED: f64 = 12e6;

/// The speed a name tells
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Speed {
    Full,
    /// The port belongs to a controller that can do high speed. Its pins may not: the OTG_HS of an STM32F405 has a
    /// transceiver for full speed alone, and high speed takes a PHY beside it (DS8626 section 3.31).
    MaybeHigh,
}

/// The speed that the words of a name tell: `USB_FS_DP`, `USBFS_D_P`, `USB_OTG_FS_DM`, `USB2_HS_DP`
fn speed(name: &str) -> Option<Speed> {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_uppercase)
        .collect();
    let says = |speed: &str| {
        let whole = |w: &String| matches!(w.strip_suffix(speed), Some("USB" | "OTG"));
        let parted = |w: &[String]| matches!(w[0].as_str(), "USB" | "OTG") && w[1] == speed;
        words.iter().any(whole) || words.windows(2).any(parted)
    };
    if says("HS") {
        Some(Speed::MaybeHigh)
    } else {
        says("FS").then_some(Speed::Full)
    }
}

/// What the names of a pin tell: its functions, and the USB data lines that the MCU vendor's data has on it
fn of_pin(cx: &Ctx, pin: PinId) -> Vec<Speed> {
    let texts = cx.board().pin(pin).function_texts();
    let mut out: Vec<Speed> = texts.flat_map(|t| t.split('/')).filter_map(speed).collect();
    if let Some(data) = cx.mcu_pins().pins.get(&pin) {
        let lines = data.signals.iter();
        let lines = lines.filter(|s| matches!(s.signal.as_str(), "DP" | "DM"));
        out.extend(lines.filter_map(|s| speed(&s.peripheral)));
    }
    out
}

/// The bit rate of a USB 2.0 pair by the names of its nets and of the pins on them, where nothing states it: that of
/// full speed. `None` where no name tells it, and where one of them has the word for high speed.
pub(crate) fn named_rate(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<f64> {
    let board = cx.board();
    let pins = nets.iter().flat_map(|n| net_pins(board, *n));
    let pins = pins.filter(|p| cx.fitted(board.pin(*p).part));
    let names = nets.iter().map(|n| base(&board.net(*n).name));
    let told: BTreeSet<Speed> = names
        .filter_map(speed)
        .chain(pins.flat_map(|p| of_pin(cx, p)))
        .collect();
    (told == BTreeSet::from([Speed::Full])).then_some(FULL_SPEED)
}

#[cfg(test)]
mod tests {
    use super::{Speed, speed};

    #[test]
    fn words_for_the_speed() {
        for name in [
            "USBFS_D_P",
            "USB_FS_DP",
            "USB1_FS_D+",
            "OTG_FS_DM",
            "USB_OTG_FS1",
            "usb-fs-dn",
        ] {
            assert_eq!(speed(name), Some(Speed::Full), "{name}");
        }
        for name in ["USBHS_D_P", "USB2_HS_DP", "USB_OTG_HS", "OTG_HS_DM"] {
            assert_eq!(speed(name), Some(Speed::MaybeHigh), "{name}");
        }
        for name in [
            "USB_DP",
            "I2S_FS",
            "USB_DP_FS",
            "FS_DP",
            "USB_OFFS",
            "USB_HSE",
        ] {
            assert_eq!(speed(name), None, "{name}");
        }
    }
}
