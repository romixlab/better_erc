//! `NAME-4` UART nets not named by both ends

use super::named_nets;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::names::{Uart, uart_pin, uart_words};
use erc_model::{NetId, PinId};

pub struct Name4;

static META: CheckMeta = CheckMeta {
    id: "NAME-4",
    category: "NAME",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph],
    overlaps: &[],
    params: &[],
};

/// Whether a pin named as a UART's TX or RX is something else: a data lane of an Ethernet PHY or MAC (`TXD0` on a
/// part that also has a `TXEN` pin), or one half of a differential pair (`RX1-` of a USB-C connector)
fn other_bus(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let name = &b.pin(pin).name;
    let lane = |name: &str| {
        let name = name.split('/').next().unwrap_or(name).to_uppercase();
        let digit = name.strip_prefix("TXD").or(name.strip_prefix("RXD"));
        digit.is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()))
    };
    let enable = |name: &str| matches!(name.to_uppercase().as_str(), "TXEN" | "TX_EN");
    let mut pins = b.part(b.pin(pin).part).pins.iter();
    name.ends_with(['+', '-']) || lane(name) && pins.any(|q| enable(&b.pin(*q).name))
}

/// The UART line an MCU pin named by its port only (`PA9`) can be, by the vendor's data (NET-12): none when it can be
/// both, or neither
fn port_line(cx: &Ctx, pin: PinId) -> Option<Uart> {
    // A function the project file states is one by name
    if cx.board().pin(pin).function.is_some() {
        return None;
    }
    let signals = &cx.mcu_pins().pins.get(&pin)?.signals;
    let mut lines = signals
        .iter()
        .filter(|s| s.peripheral.contains("UART") || s.peripheral.contains("USART"))
        .filter_map(|s| match s.signal.as_str() {
            "TX" => Some(Uart::Tx),
            "RX" => Some(Uart::Rx),
            _ => None,
        });
    let first = lines.next()?;
    lines.all(|line| line == first).then_some(first)
}

/// The MCU pins named by their port only on a net that no pin name makes a UART's. What a port pin does is the
/// firmware's choice, so the net has to speak for a UART too: its name ends with the line (`LOG_TX`, not `TX_LED`)
/// and it goes to a connector or a second programmable part, with no other IC on it.
fn port_pins(cx: &Ctx, net: NetId) -> Vec<(PinId, Uart)> {
    let b = cx.board();
    let name = &b.net(net).name;
    let last = name.rsplit(['/', '_', '-', '.', ' ']).next();
    if last.is_none_or(|word| uart_words(word).len() != 1) {
        return Vec::new();
    }
    let pins: Vec<(PinId, Uart)> = net_pins(b, net)
        .filter_map(|q| Some((q, port_line(cx, q)?)))
        .collect();
    let Some((first, _)) = pins.first() else {
        return pins;
    };
    let mcu = b.pin(*first).part;
    let mut leads_out = false;
    for part in net_pins(b, net).map(|q| b.pin(q).part) {
        let class = cx.classes().get(part);
        if class.is_connector() || class.is_programmable() && part != mcu {
            leads_out = true;
        } else if part != mcu && b.part(part).pins.len() > 2 {
            return Vec::new();
        }
    }
    if leads_out { pins } else { Vec::new() }
}

impl Check for Name4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Nets on UART pins (by pin name: `TX`, `RXD`, `USART1_TX`, `U0TXD`) whose name says `TX` or `RX` once,
    /// not by both ends; and a net named by both ends (`MCU_TX_GPS_RX`) that does not join one TX and one RX pin.
    /// MII data lanes and halves of a differential pair are no UART pins ([`other_bus`]).
    /// On a net without such a pin, MCU pins named by their port only (`PA9`) count by the vendor's data
    /// ([`port_pins`]), for the first of the two alone: which port is which line is the firmware's choice.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for net in named_nets(cx) {
            let words = uart_words(&b.net(net).name);
            if words.is_empty() {
                continue;
            }
            let both = words.contains(&Uart::Tx) && words.contains(&Uart::Rx);
            let mut pins: Vec<(PinId, Uart)> = net_pins(b, net)
                .filter_map(|q| Some((q, uart_pin(b.pin(q).function_text())?)))
                .filter(|(q, _)| !other_bus(cx, *q))
                .collect();
            if pins.is_empty() && !both {
                pins = port_pins(cx, net);
            }
            if pins.is_empty() {
                continue;
            }
            let count = |u: Uart| pins.iter().filter(|(_, x)| *x == u).count();
            let shown: Vec<String> = pins
                .iter()
                .map(|(q, _)| format!("{} ({})", b.pin_name(*q), b.pin(*q).name))
                .collect();
            let message = if !both {
                format!(
                    "{} joins {} and names one end only: whose {} is it?",
                    b.net(net).name,
                    shown.join(", "),
                    if words[0] == Uart::Tx { "TX" } else { "RX" }
                )
            } else if count(Uart::Tx) > 1 || count(Uart::Rx) > 1 {
                format!(
                    "{} is named by a driver and a receiver but joins {}: two {}s on one line",
                    b.net(net).name,
                    shown.join(", "),
                    if count(Uart::Tx) > 1 { "TX" } else { "RX" }
                )
            } else {
                continue;
            };
            let mut f = cx.finding(&META).net(net);
            for (q, _) in &pins {
                f = f.pin(*q);
            }
            out.push(
                f.message(message)
                    .fix("name UART nets by driver and receiver (`MCU_TX_GPS_RX`, `GPS_TX_MCU_RX`): a crossed wire reads wrong")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Name4));

#[cfg(test)]
mod tests {
    #[test]
    fn uart_names() {
        assert_eq!(
            crate::testing::fingerprints(&super::Name4, "name-4_uart_names"),
            [
                "NAME-4:net /DBG_TX_MCU_RX|pin U1.6|pin U4.2",
                "NAME-4:net /GPS_RX|pin U1.2|pin U2.1",
                "NAME-4:net /GPS_TX|pin U1.1|pin U2.2",
                "NAME-4:net /MCU_TX_DBG_RX|pin U1.5|pin U4.1",
            ]
        );
    }

    // U1's pins carry port names only. Findings: LOG_TX (PA9) and LOG_RX (PA10) at a connector. Right: MCU_TX_DBG_RX
    // (PA2) names both ends, TX_LED (PC6) lights an LED, RF_TX (PB6) goes to another IC.
    #[test]
    fn ports_by_vendor_data() {
        let found = crate::testing::fingerprints(&super::Name4, "name-4_port_pins");
        assert_eq!(
            found,
            [
                "NAME-4:net /LOG_RX|pin U1.32",
                "NAME-4:net /LOG_TX|pin U1.29"
            ],
            "{found:?}"
        );
    }

    /// The findings with the GPS's pins, or the MCU's first port, under other names
    fn renamed(names: &[(&str, &str)]) -> Vec<String> {
        let sheet = include_str!("../../../test_schematics/sources/name-4_uart_names.kicad_sch");
        let sheet = names.iter().fold(sheet.to_owned(), |sheet, (old, new)| {
            sheet.replace(&format!("(name \"{old}\""), &format!("(name \"{new}\""))
        });
        crate::testing::fingerprints_of(&super::Name4, &sheet)
    }

    #[test]
    fn lanes_of_other_buses_are_no_uart() {
        let gps = |found: &[String]| found.iter().filter(|f| f.contains("/GPS_")).count();
        // An Ethernet PHY has a transmit enable beside its data lanes
        let lanes = [
            ("TXD", "TXD0"),
            ("RXD", "RXD0"),
            ("UART1_TX", "TXD1"),
            ("UART1_RX", "RXD1/MODE1"),
        ];
        let mut phy = lanes.to_vec();
        phy.push(("UART3_TX", "TXEN"));
        let found = renamed(&phy);
        assert!(
            !found
                .iter()
                .any(|f| f.contains("pin U1.1") || f.contains("pin U1.2")),
            "{found:?}"
        );
        assert_eq!(gps(&renamed(&lanes)), 2);
        let pair = [
            ("TXD", "TX1+"),
            ("RXD", "RX1-"),
            ("UART1_TX", "TX1-"),
            ("UART1_RX", "RX1+"),
        ];
        assert_eq!(gps(&renamed(&pair)), 0);
    }
}
