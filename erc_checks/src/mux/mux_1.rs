//! `MUX-1` Bus signal on a pin named for another signal

use crate::hs::can_swap;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::names::{Interface, Signal, interface_signals, name_signals};
use erc_model::class::TransceiverKind;
use erc_model::{Board, EcadPinType, NetId, NetKind, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Mux1;

static META: CheckMeta = CheckMeta {
    id: "MUX-1",
    category: "MUX",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

/// Every name a pin answers to: its own, the alternate chosen, the symbol's alternates; for a pin whose function the
/// project file states, that function alone
pub(crate) fn pin_names(b: &Board, pin: PinId) -> Vec<&str> {
    let p = b.pin(pin);
    let mut names: Vec<&str> = p.function_texts().collect();
    if p.function.is_none()
        && let Some(sym) = b.part(p.part).symbol.map(|s| &b.symbols[s.index()])
        && let Some(def) = sym.pins.iter().find(|d| d.number == p.number)
    {
        names.extend(def.alternates.iter().map(|a| a.name.as_str()));
    }
    names
}

fn shown(b: &Board, pin: PinId) -> String {
    let p = b.pin(pin);
    format!("{} {}", b.pin_name(pin), p.name)
}

impl Check for Mux1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Named nets that carry one I2C, SPI, USB or CAN signal by their name: a pin on them whose names (all its
    /// functions and alternates) carry signals of the same interface, none of them the net's, is a finding (`SDA` on
    /// `I2C1_SCL`, `MISO` on `SPI_MOSI`; `SDI`/`SDO` fit either SPI data net). A switch that carries a crossed USB
    /// pair on ([`passes_crossed`]) is left out. The pairs that a setting of a part can exchange are one warning per
    /// part. UART is judged pin against pin ([`uart_fault`])
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let nets = || (0..b.nets.len()).map(NetId::from_index);
        let mut nets_wrong: Vec<Misplaced> = nets().filter_map(|n| misplaced(cx, n)).collect();
        let swaps = take_swappable(cx, &mut nets_wrong);
        let mut out: Vec<Finding> = nets_wrong.iter().map(|m| wrong_net(cx, m)).collect();
        out.extend(
            swaps
                .iter()
                .map(|(part, pins)| undone_by_setting(cx, *part, pins)),
        );
        out.extend(nets().filter_map(|n| uart_fault(cx, n)));
        out
    }
}

/// A pin on a net named for another signal of the interface
struct Wrong {
    pin: PinId,
    signals: Vec<Signal>,
}

/// A named net with the pins that carry another signal than its own
struct Misplaced {
    net: NetId,
    signals: Vec<Signal>,
    wrong: Vec<Wrong>,
}

/// The pins of a named net whose names carry signals of the net's interface, none of them the net's
fn misplaced(cx: &Ctx, n: NetId) -> Option<Misplaced> {
    let b = cx.board();
    let net = b.net(n);
    if !matches!(net.kind, NetKind::Named) {
        return None;
    }
    let mut signals = name_signals(&net.name);
    signals.retain(|s| s.interface() != Interface::Uart);
    let mut wrong = Vec::new();
    for signal in &signals {
        let interface = signal.interface();
        // A name with two signals of one interface (`SCL_SDA`) says nothing about either
        if signals
            .iter()
            .filter(|s| s.interface() == interface)
            .count()
            > 1
        {
            continue;
        }
        for pin in net_pins(b, n) {
            let theirs: Vec<Signal> = interface_signals(pin_names(b, pin))
                .into_iter()
                .filter(|s| s.interface() == interface)
                .collect();
            let elsewhere = !theirs.is_empty() && !theirs.iter().any(|s| signal.fits(*s));
            if elsewhere && !(interface == Interface::Usb && passes_crossed(cx, b.pin(pin).part)) {
                wrong.push(Wrong {
                    pin,
                    signals: theirs,
                });
            }
        }
    }
    (!wrong.is_empty()).then_some(Misplaced {
        net: n,
        signals,
        wrong,
    })
}

/// The USB data line of a switch's pin: its common pins (`D+`, `D-`) and its channels (`D1+`, `1D-`, `HSD2+`)
fn switch_line(name: &str) -> Option<Signal> {
    let plain: String = name.chars().filter(|c| !c.is_ascii_digit()).collect();
    match plain.trim_start_matches("HS") {
        "D+" => Some(Signal::UsbDp),
        "D-" => Some(Signal::UsbDm),
        _ => None,
    }
}

/// Whether an analog switch only passes a crossed USB pair on: the names of the nets on its data pins say the other
/// line at every pin, on both of its sides. Crossed on one side only, it exchanges the lines
fn passes_crossed(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    if cx.classes().get(part) != PartClass::AnalogSwitch {
        return false;
    }
    let (mut common, mut channels) = (0, 0);
    for pin in &b.part(part).pins {
        let name = &b.pin(*pin).name;
        let (Some(line), Some(net)) = (switch_line(name), b.pin(*pin).net) else {
            continue;
        };
        let stated: Vec<Signal> = name_signals(&b.net(net).name)
            .into_iter()
            .filter(|s| s.interface() == Interface::Usb)
            .collect();
        let [stated] = stated[..] else {
            continue;
        };
        if stated == line {
            return false;
        }
        if name.contains(|c: char| c.is_ascii_digit()) {
            channels += 1;
        } else {
            common += 1;
        }
    }
    common >= 2 && channels >= 2
}

/// The port of a USB data pin: its name without the first word for the line (`USBDP_DN2` and `USBDM_DN2` are
/// `USB_DN2`). Of several functions only the first with such a word counts: a strap on the pin (`USBDP_DN2/PRT_DIS_P2`)
/// has the line in its name too
fn usb_port(name: &str, line: Signal) -> String {
    let name = name.to_uppercase();
    let words: &[&str] = if line == Signal::UsbDp {
        &["DP", "D+", "D_P"]
    } else {
        &["DM", "D-", "D_M", "D_N", "DN"]
    };
    let port = |function: &str| {
        let word = words.iter().find(|word| function.contains(**word))?;
        Some(function.replacen(word, "", 1))
    };
    name.split('/').find_map(port).unwrap_or(name)
}

/// Takes out of `nets` the crossed USB pins that a setting of their part exchanges, by part. A port with one line of
/// its pair crossed and not the other keeps its errors: exchanging the two would not mend it
fn take_swappable(cx: &Ctx, nets: &mut Vec<Misplaced>) -> BTreeMap<PartId, Vec<(NetId, PinId)>> {
    let b = cx.board();
    let swappable = |w: &Wrong| {
        let usb = matches!(w.signals[..], [Signal::UsbDp | Signal::UsbDm]);
        usb && can_swap(cx, w.pin)
    };
    let port = |w: &Wrong| {
        let pin = b.pin(w.pin);
        (pin.part, usb_port(&pin.name, w.signals[0]))
    };
    let mut lines: BTreeMap<(PartId, String), (usize, usize)> = BTreeMap::new();
    for w in nets.iter().flat_map(|m| &m.wrong).filter(|w| swappable(w)) {
        let (dp, dm) = lines.entry(port(w)).or_default();
        if w.signals[..] == [Signal::UsbDp] {
            *dp += 1;
        } else {
            *dm += 1;
        }
    }
    lines.retain(|_, (dp, dm)| dp == dm);
    let mut out: BTreeMap<PartId, Vec<(NetId, PinId)>> = BTreeMap::new();
    for m in nets.iter_mut() {
        let net = m.net;
        m.wrong.retain(|w| {
            let taken = swappable(w) && lines.contains_key(&port(w));
            if taken {
                out.entry(b.pin(w.pin).part).or_default().push((net, w.pin));
            }
            !taken
        });
    }
    nets.retain(|m| !m.wrong.is_empty());
    out
}

/// The finding of a net that lands on pins named for another signal
fn wrong_net(cx: &Ctx, m: &Misplaced) -> Finding {
    let b = cx.board();
    let signals: Vec<&str> = m.signals.iter().map(|s| s.name()).collect();
    let what: Vec<String> = m
        .wrong
        .iter()
        .map(|w| {
            let names: Vec<&str> = w.signals.iter().map(|s| s.name()).collect();
            format!("{} ({})", shown(b, w.pin), names.join("/"))
        })
        .collect();
    cx.finding(&META)
        .net(m.net)
        .parts(m.wrong.iter().map(|w| b.pin(w.pin).part))
        .related_pins(m.wrong.iter().map(|w| w.pin))
        .message(format!(
            "net {} ({}) lands on {}",
            b.net(m.net).name,
            signals.join(", "),
            what.join(", ")
        ))
        .fix("swap the connection, or rename the net if the name is the error")
        .build()
}

/// The warning of a part whose crossed USB pairs its own setting can exchange
fn undone_by_setting(cx: &Ctx, part: PartId, pins: &[(NetId, PinId)]) -> Finding {
    let b = cx.board();
    let what: Vec<String> = pins
        .iter()
        .map(|(net, pin)| format!("{} on {}", shown(b, *pin), b.net(*net).name))
        .collect();
    cx.finding(&META)
        .part(part)
        .nets(pins.iter().map(|(net, _)| *net))
        .related_pins(pins.iter().map(|(_, pin)| *pin))
        .severity(Severity::Warning)
        .message(format!(
            "{} has D+ and D- crossed ({}): a setting of the part exchanges them, and until it is made the link does not work",
            b.part(part).designator,
            what.join(", ")
        ))
        .fix("swap the pair, or make the setting and note it on the sheet")
        .build()
}

/// Words of a controller's pin functions that belong to a CAN transceiver (`FDCAN1_RX`, `TXCAN`, `TWAI_TX`)
const CAN_WORDS: &[&str] = &["CAN", "TWAI"];

/// Words of a controller's pin functions that belong to an Ethernet PHY (`ETH_TXD0`, `RMII_RXD1`, `GMAC_TX0`)
const ETHERNET_WORDS: &[&str] = &["ETH", "MII", "EMAC", "GMAC", "ENET"];

/// The kind of a transceiver. An Ethernet PHY whose symbol does not say so shows by the part data or by its
/// management pins beside `TXD0`
fn transceiver(cx: &Ctx, part: PartId) -> Option<TransceiverKind> {
    let class = cx.classes().get(part);
    if let PartClass::Transceiver { kind: Some(kind) } = class {
        return Some(kind);
    }
    let known = cx.part_data().get(part);
    let phy = known.is_some_and(|e| e.data.ethernet_phy.is_some()) || {
        let b = cx.board();
        let has = |function: &str| {
            let mut pins = b.part(part).pins.iter();
            pins.any(|p| b.pin(*p).name.split('/').any(|f| f == function))
        };
        ["MDC", "MDIO", "TXD0"].into_iter().all(has)
    };
    (phy && !class.is_programmable()).then_some(TransceiverKind::EthPhy)
}

/// The words of the functions that the fitted CAN transceivers and Ethernet PHYs among `pins` need of a controller;
/// empty on a net without one
fn peer_words(cx: &Ctx, pins: &[PinId]) -> Vec<&'static str> {
    let b = cx.board();
    pins.iter()
        .map(|p| b.pin(*p).part)
        .filter(|part| cx.fitted(*part))
        .filter_map(|part| match transceiver(cx, part) {
            Some(TransceiverKind::Can) => Some(CAN_WORDS),
            Some(TransceiverKind::EthPhy) => Some(ETHERNET_WORDS),
            _ => None,
        })
        .flatten()
        .copied()
        .collect()
}

/// The direction of a data line's function with one of `stems` in its name: `FDCAN1_RX`, `CANTX0`, `TXCAN`,
/// `ETH_RXD0`, `RGMII_TX_D1`. A clock or a strobe (`ETH_TX_CLK`, `ETH_RX_DV`) is none
fn function_line(function: &str, stems: &[&str]) -> Option<Signal> {
    let name = function.to_uppercase();
    if !stems.iter().any(|stem| name.contains(stem)) {
        return None;
    }
    let mut words = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .rev();
    let last = words.next()?;
    let line = if matches!(last, "D" | "DATA") {
        words.next()?
    } else {
        let bare = stems.iter().find_map(|stem| last.strip_suffix(stem));
        bare.filter(|rest| !rest.is_empty()).unwrap_or(last)
    };
    if line.ends_with("TX") || line.ends_with("TXD") {
        Some(Signal::Tx)
    } else if line.ends_with("RX") || line.ends_with("RXD") {
        Some(Signal::Rx)
    } else {
        None
    }
}

/// What a UART pin does on its net: `Tx` drives it, `Rx` listens. With a CAN transceiver or an Ethernet PHY on the
/// net, `peer` has the words of its functions ([`peer_words`]): a programmable pin counts by those functions alone,
/// and a pin without one, or with both directions, gives no verdict (its UART alternate is not in use there). A CAN
/// or LIN transceiver and an Ethernet PHY name their pins from the controller's side (`TXD` is an input), and so
/// does any other part without firmware whose pin type contradicts the pin's name
fn uart_signal(cx: &Ctx, pin: PinId, peer: &[&str]) -> Option<Signal> {
    let b = cx.board();
    let p = b.pin(pin);
    let class = cx.classes().get(p.part);
    if class.is_programmable() && !peer.is_empty() {
        let lines: Vec<Signal> = pin_names(b, pin)
            .into_iter()
            .flat_map(|name| name.split('/'))
            .filter_map(|function| function_line(function, peer))
            .collect();
        let first = *lines.first()?;
        return lines.iter().all(|line| *line == first).then_some(first);
    }
    let signals: Vec<Signal> = interface_signals(pin_names(b, pin))
        .into_iter()
        .filter(|s| s.interface() == Interface::Uart)
        .collect();
    let [signal] = signals[..] else {
        return None;
    };
    let by_kind = matches!(
        transceiver(cx, p.part),
        Some(TransceiverKind::Can | TransceiverKind::Lin | TransceiverKind::EthPhy)
    );
    let by_type = !class.is_programmable()
        && matches!(
            (signal, p.etype.get()),
            (Signal::Tx, Some(EcadPinType::Input))
                | (
                    Signal::Rx,
                    Some(EcadPinType::Output | EcadPinType::TriState | EcadPinType::OpenCollector)
                )
        );
    Some(match signal {
        Signal::Tx if by_kind || by_type => Signal::Rx,
        Signal::Rx if by_kind || by_type => Signal::Tx,
        other => other,
    })
}

/// Outputs of two parts on one net, or inputs of two parts with no output and no connector to bring one.
/// Connectors and test points are not judged: their names may be from either side
fn uart_fault(cx: &Ctx, n: NetId) -> Option<Finding> {
    let b = cx.board();
    let class = |pin: PinId| cx.classes().get(b.pin(pin).part);
    let pins: Vec<PinId> = net_pins(b, n).collect();
    let peer = peer_words(cx, &pins);
    let uart: Vec<(PinId, Signal)> = pins
        .iter()
        .filter(|p| !class(**p).is_connector() && class(**p) != PartClass::TestPoint)
        .filter_map(|p| Some((*p, uart_signal(cx, *p, &peer)?)))
        .collect();
    let of = |sig: Signal| -> Vec<PinId> {
        uart.iter()
            .filter(|(_, s)| *s == sig)
            .map(|(p, _)| *p)
            .collect()
    };
    let parts = |ps: &[PinId]| {
        ps.iter()
            .map(|p| b.pin(*p).part)
            .collect::<BTreeSet<_>>()
            .len()
    };
    let (tx, rx) = (of(Signal::Tx), of(Signal::Rx));
    let (ps, why) = if parts(&tx) > 1 {
        (tx, "outputs of two parts meet: both drive the line")
    } else if tx.is_empty() && parts(&rx) > 1 && !pins.iter().any(|p| class(*p).is_connector()) {
        (rx, "inputs meet with no output: nothing drives the line")
    } else {
        return None;
    };
    let what: Vec<String> = ps.iter().map(|p| shown(b, *p)).collect();
    Some(
        cx.finding(&META)
            .net(n)
            .parts(ps.iter().map(|p| b.pin(*p).part))
            .related_pins(ps.iter().copied())
            .message(format!("net {}: {why} ({})", b.net(n).name, what.join(", ")))
            .fix("join an output to an input: TX to RX between UARTs, TXD to TXD at a CAN transceiver or Ethernet PHY")
            .build(),
    )
}

inventory::submit!(Registered(&Mux1));

#[cfg(test)]
mod tests {
    #[test]
    fn swapped_signals() {
        // U2 is wired with SCL and SDA swapped, U3 with MOSI and MISO, U4 with TX and RX; U5, U6 (SDI, SDO) and U7
        // are wired right, and J1's TX pin (a connector) on U1's TX is not judged
        assert_eq!(
            crate::testing::fingerprints(&super::Mux1, "mux-1_swapped_signals"),
            [
                "MUX-1:net /I2C1_SCL|part U2",
                "MUX-1:net /I2C1_SDA|part U2",
                "MUX-1:net /SPI_MISO|part U3",
                "MUX-1:net /SPI_MOSI|part U3",
                "MUX-1:net /UART_RX|part U1|part U4",
                "MUX-1:net /UART_TX|part U1|part U4"
            ]
        );
    }

    #[test]
    fn pins_named_from_the_other_side() {
        // Quiet: the CAN transceiver U2 (TXD is its input), the PHY U3 and the switch U7, crossed on both sides. The
        // CAN transceiver U5 is crossed. U6 is a hub whose setting exchanges its pair. U8 is crossed on one side.
        // U10 is a hub with D+ wrong on one port and D- on another, which no setting mends
        assert_eq!(
            crate::testing::fingerprints(&super::Mux1, "mux-1_transceivers_and_hubs"),
            [
                "MUX-1:net /CAN_B_RX|part U4|part U5",
                "MUX-1:net /CAN_B_TX|part U4|part U5",
                "MUX-1:net /USB_A_DM|net /USB_A_DP|part U6",
                "MUX-1:net /USB_B_DM|part U8",
                "MUX-1:net /USB_B_DP|part U8",
                "MUX-1:net /USB_E_DM|part U10",
                "MUX-1:net /USB_F_DP|part U10"
            ]
        );
    }

    /// Every pin of U1 has a UART alternate that says the opposite of its CAN or Ethernet function. Quiet: PB8 and PB9
    /// at the CAN transceiver U2, PB12 at TXD0 of the PHY U3, and PA9, which has a UART function only, at RXD of the
    /// CAN transceiver U4. PC5 (ETH_RXD1) is at TXD1 of the PHY
    #[test]
    fn controller_pins_by_the_function_their_peer_needs() {
        assert_eq!(
            crate::testing::fingerprints(&super::Mux1, "mux-1_controller_functions"),
            ["MUX-1:net /ETH_TXD1|part U1|part U3"]
        );
    }

    /// The same PHY with a symbol that does not say what it is: known by its order code
    #[test]
    fn a_phy_known_by_its_part_data() {
        let sheet =
            include_str!("../../../test_schematics/sources/mux-1_controller_functions.kicad_sch");
        let sheet = sheet
            .replace("Ethernet PHY", "IC, 32 pads")
            .replace("PHY_Fixture2", "LAN8740A-EN");
        let found = crate::testing::fingerprints_of(&super::Mux1, &sheet);
        assert_eq!(found, ["MUX-1:net /ETH_TXD1|part U1|part U3"], "{found:?}");
    }

    #[test]
    fn directions_of_functions() {
        use super::{CAN_WORDS, ETHERNET_WORDS, function_line};
        use erc_analysis::names::Signal;
        for name in ["FDCAN1_TX", "CAN_TX", "CANTX0", "TXCAN", "TWAI_TX"] {
            assert_eq!(function_line(name, CAN_WORDS), Some(Signal::Tx), "{name}");
        }
        for name in ["ETH_RXD0", "ETH_RMII_RXD1", "RGMII_RX_D2", "GMAC_RX0"] {
            let line = function_line(name, ETHERNET_WORDS);
            assert_eq!(line, Some(Signal::Rx), "{name}");
        }
        for name in [
            "UART5_RX",
            "ETH_TX_CLK",
            "ETH_TX_EN",
            "ETH_RX_DV",
            "ETH_MDC",
        ] {
            assert_eq!(function_line(name, ETHERNET_WORDS), None, "{name}");
        }
    }

    #[test]
    fn a_pair_a_setting_exchanges_is_a_warning() {
        let report = crate::testing::report_with(
            &super::Mux1,
            "mux-1_transceivers_and_hubs",
            &crate::RunOptions::default(),
        );
        let warnings: Vec<&str> = report
            .findings
            .iter()
            .filter(|f| f.severity() == crate::meta::Severity::Warning)
            .map(|f| f.message.as_str())
            .collect();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].starts_with("U6 "), "{warnings:?}");
    }

    #[test]
    fn ports_of_usb_pins() {
        use erc_analysis::names::Signal;
        for (plus, minus, port) in [
            ("USBDP_DN2", "USBDM_DN2", "USB_DN2"),
            ("USBDP_UP", "USBDM_UP", "USB_UP"),
            ("USBDP_DN2/PRT_DIS_P2", "USBDM_DN2/PRT_DIS_M2", "USB_DN2"),
            ("D+", "D-", ""),
            ("USB_DP1", "USB_DN1", "USB_1"),
        ] {
            assert_eq!(super::usb_port(plus, Signal::UsbDp), port, "{plus}");
            assert_eq!(super::usb_port(minus, Signal::UsbDm), port, "{minus}");
        }
    }

    #[test]
    fn switch_pin_names() {
        use erc_analysis::names::Signal;
        for name in ["D+", "D1+", "1D+", "HSD2+"] {
            assert_eq!(super::switch_line(name), Some(Signal::UsbDp), "{name}");
        }
        assert_eq!(super::switch_line("D2-"), Some(Signal::UsbDm));
        assert_eq!(super::switch_line("S"), None);
    }
}
