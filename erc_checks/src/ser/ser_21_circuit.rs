//! The parts of `SER-21`: the UARTs of a USB bridge with their RTS and DTR, and the transistors between those and the
//! reset and boot pins of an MCU

use super::ser_21::META;
use crate::finding::FindingBuilder;
use crate::mux::mux_pins::{functions, reached};
use crate::rate::rate_11_supply::part_number;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::usb_data;
use erc_analysis::pin_name::{PinFunction, states};
use erc_analysis::pins::{PinUse, TransistorPins, named_pins};
use erc_model::class::{BjtPolarity, Channel};
use erc_model::part_data::ResetRole;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// Most parts between a bridge and an MCU: series resistors, a jumper, a translator
const PARTS_MAX: usize = 4;

/// The pins of a channel of FTDI's FT2232H that are TXD, RXD, RTS# and DTR# when the channel is a UART, after the
/// letter of the channel. The symbol names them for the bus of the other modes.
const FT2232H_UART: [&str; 4] = ["DBUS0", "DBUS1", "DBUS2", "DBUS4"];

const FT2232H_DOC: &str = "FT_000061 Version 2.21 section 3.2 p. 9";

/// One UART of a USB bridge
pub(super) struct Bridge {
    pub part: PartId,
    pub tx: Vec<PinId>,
    pub rx: Vec<PinId>,
    rts: Vec<PinId>,
    dtr: Vec<PinId>,
    /// The datasheet gives the pins their roles, not their names
    by_datasheet: bool,
}

impl Bridge {
    /// The UARTs of a part that is a USB-UART bridge
    pub fn all(cx: &Ctx, part: PartId) -> Vec<Bridge> {
        let b = cx.board();
        let class = cx.classes().get(part);
        if !class.is_ic() || class.is_programmable() {
            return Vec::new();
        }
        let named = |wanted: &dyn Fn(&str) -> bool| -> Vec<PinId> {
            b.part(part)
                .pins
                .iter()
                .copied()
                .filter(|p| wanted(b.pin(*p).function_text()))
                .collect()
        };
        // The FT2232H calls its USB lines DM and DP, which alone say nothing of USB
        let ft2232h = is_ft2232h(cx, part);
        if !ft2232h && named(&|n| usb_data(n).is_some()).is_empty() {
            return Vec::new();
        }
        let bridge = Bridge {
            part,
            tx: named(&|n| states(n, PinFunction::UartTx)),
            rx: named(&|n| states(n, PinFunction::UartRx)),
            rts: named(&|n| states(n, PinFunction::UartRts)),
            dtr: named(&is_dtr),
            by_datasheet: false,
        };
        let has_modem = bridge.modem().next().is_some();
        if !bridge.tx.is_empty() && !bridge.rx.is_empty() && has_modem {
            return vec![bridge];
        }
        if !ft2232h {
            return Vec::new();
        }
        ["A", "B"]
            .into_iter()
            .filter_map(|channel| {
                let [tx, rx, rts, dtr] =
                    FT2232H_UART.map(|pin| named(&|n| n == format!("{channel}{pin}")));
                let bridge = Bridge {
                    part,
                    tx,
                    rx,
                    rts,
                    dtr,
                    by_datasheet: true,
                };
                bridge.meets_a_uart(cx).then_some(bridge)
            })
            .collect()
    }

    /// RTS and DTR
    pub fn modem(&self) -> impl Iterator<Item = &PinId> {
        self.rts.iter().chain(&self.dtr)
    }

    /// Whether TXD and RXD go to an RX and a TX of one MCU. The same channel may be a JTAG or SPI port instead.
    fn meets_a_uart(&self, cx: &Ctx) -> bool {
        let mcus = |pins: &[PinId], wanted: PinFunction, signal: &str| -> BTreeSet<PartId> {
            pins.iter()
                .flat_map(|pin| connected_ends(cx, *pin, Mode::Logic))
                .filter(|pin| is_uart(cx, *pin, wanted, signal))
                .map(|pin| cx.board().pin(pin).part)
                .filter(|part| cx.classes().get(*part).is_programmable())
                .collect()
        };
        !mcus(&self.tx, PinFunction::UartRx, "RX").is_disjoint(&mcus(
            &self.rx,
            PinFunction::UartTx,
            "TX",
        ))
    }

    /// `found` with the roles that the datasheet gives the pins of RTS and DTR
    pub fn with_roles<'c, 'a>(
        &self,
        cx: &Ctx,
        found: FindingBuilder<'c, 'a>,
    ) -> FindingBuilder<'c, 'a> {
        if !self.by_datasheet {
            return found;
        }
        let roles = [(&self.rts, "RTS#"), (&self.dtr, "DTR#")];
        roles.into_iter().fold(found, |found, (pins, role)| {
            found.fact(
                format!("{} of a UART", pin_list(cx, pins)),
                role,
                Provenance::Datasheet {
                    doc: FT2232H_DOC.to_owned(),
                },
            )
        })
    }
}

/// `DTR`, `~{DTR}`, `DTR#`, `nDTR`, `DTR_N`
fn is_dtr(name: &str) -> bool {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| matches!(w.to_ascii_uppercase().as_str(), "DTR" | "NDTR" | "DTRN"))
}

/// An FT2232HL or FT2232HQ by its value, part number or symbol
fn is_ft2232h(cx: &Ctx, part: PartId) -> bool {
    says(cx, part, "FT2232H")
}

/// Whether the value, part number or symbol of a part has `word` in it
fn says(cx: &Ctx, part: PartId, word: &str) -> bool {
    [
        cx.board().part(part).lib_id.as_str(),
        cx.view().value_text(part).unwrap_or(""),
        part_number(cx, part),
    ]
    .into_iter()
    .any(|text| text.to_ascii_uppercase().contains(word))
}

/// Whether one of a pin name's alternates is `wanted` with the number of its UART: `RXD0/IO3`, `U0TXD`. Such a name
/// stands alone; `ETH_RXD0` is a data line of an Ethernet port.
fn is_numbered_uart(name: &str, wanted: PinFunction) -> bool {
    let digit = |c: char| c.is_ascii_digit();
    name.split('/').any(|alternate| {
        let behind = alternate
            .strip_prefix('U')
            .filter(|rest| rest.starts_with(digit))
            .map(|rest| rest.trim_start_matches(digit));
        let word = behind.unwrap_or_else(|| alternate.trim_end_matches(digit));
        word.chars().all(|c| c.is_ascii_alphabetic()) && states(word, wanted)
    })
}

/// Whether a pin is the RX or TX of a UART, by its name or by the vendor data of an MCU
fn is_uart(cx: &Ctx, pin: PinId, wanted: PinFunction, signal: &str) -> bool {
    let name = cx.board().pin(pin).function_text();
    states(name, wanted)
        || is_numbered_uart(name, wanted)
        || functions(cx, pin).is_some_and(|signals| {
            signals.iter().any(|s| {
                (s.peripheral.contains("UART") || s.peripheral.contains("USART"))
                    && s.signal == signal
            })
        })
}

/// The pins of other fitted parts that a pin's signal reaches
pub(super) fn connected_ends(cx: &Ctx, pin: PinId, mode: Mode) -> BTreeSet<PinId> {
    let b = cx.board();
    connected(cx, pin)
        .into_iter()
        .flat_map(|net| reached(cx, net, mode, PARTS_MAX))
        .flat_map(|net| net_pins(b, net))
        .filter(|p| b.pin(*p).part != b.pin(pin).part && cx.fitted(b.pin(*p).part))
        .collect()
}

/// The reset of a controller; the enable of a module such as an ESP32's is one
pub(super) fn is_reset(cx: &Ctx, pin: PinId) -> bool {
    cx.mcu_pins().at_reset(pin).contains(&ResetRole::Reset)
        || matches!(
            cx.pins().what(pin),
            Some(PinUse::Reset { .. } | PinUse::Enable { .. })
        )
}

/// A pin read at reset
pub(super) fn is_boot(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let by_role = cx.mcu_pins().at_reset(pin).iter().any(|role| {
        matches!(
            role,
            ResetRole::Boot0 | ResetRole::Boot0Ignored | ResetRole::BootLow
        )
    });
    by_role
        || cx.part_data().get(part).is_some_and(|entry| {
            entry
                .data
                .pins
                .iter()
                .filter(|data| data.strap.is_some())
                .any(|data| named_pins(cx.view(), part, &data.names).contains(&pin))
        })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    Rts,
    Dtr,
}

/// A transistor that pulls an MCU's reset or boot pin low
struct Switch {
    transistor: PartId,
    base: PinId,
    /// The line of the bridge that the base follows
    base_line: Line,
    /// `None` for an emitter at ground
    emitter_line: Option<Line>,
    /// The reset or boot pin
    input: PinId,
    resets: bool,
}

/// What is wrong with the transistors of an MCU, with those of them it is about
enum Fault<'s> {
    /// The base follows a line that idles high and the emitter is at ground
    HeldAtIdle(&'s Switch),
    /// Base and emitter on one line
    NeverOn(&'s Switch),
    /// Reset and boot switched by one line in the same way
    Together(&'s Switch, &'s Switch),
    /// Reset by DTR and boot by RTS at an ESP chip, whose flashing tool does it the other way round
    Exchanged(&'s Switch, &'s Switch),
}

/// The findings on transistors between a bridge's RTS and DTR and an MCU that cannot do their work, one per MCU
pub(super) fn miswired(cx: &Ctx, bridge: &Bridge) -> Vec<Finding> {
    let mut by_mcu: BTreeMap<PartId, Vec<Switch>> = BTreeMap::new();
    for switch in switches(cx, bridge) {
        let mcu = cx.board().pin(switch.input).part;
        by_mcu.entry(mcu).or_default().push(switch);
    }
    by_mcu
        .into_iter()
        .filter_map(|(mcu, switches)| {
            let fault = fault(&switches, is_esp(cx, mcu))?;
            Some(fault_finding(cx, bridge, mcu, &fault))
        })
        .collect()
}

/// An Espressif chip or module
fn is_esp(cx: &Ctx, mcu: PartId) -> bool {
    says(cx, mcu, "ESP32") || says(cx, mcu, "ESP8266")
}

/// The first fault of an MCU's transistors
fn fault(switches: &[Switch], esp: bool) -> Option<Fault<'_>> {
    if let Some(s) = switches
        .iter()
        .find(|s| s.emitter_line == Some(s.base_line))
    {
        return Some(Fault::NeverOn(s));
    }
    let reset = switches.iter().find(|s| s.resets)?;
    if reset.emitter_line.is_none() {
        return Some(Fault::HeldAtIdle(reset));
    }
    let boot = switches.iter().find(|s| !s.resets)?;
    let same =
        |a: &Switch, b: &Switch| a.base_line == b.base_line && a.emitter_line == b.emitter_line;
    if same(reset, boot) {
        return Some(Fault::Together(reset, boot));
    }
    let exchanged = reset.emitter_line == Some(Line::Dtr) && boot.emitter_line == Some(Line::Rts);
    (esp && exchanged).then_some(Fault::Exchanged(reset, boot))
}

/// The N-type transistors whose base follows RTS or DTR and whose collector is on a reset or boot pin of an MCU. One
/// whose emitter is on anything but ground, RTS or DTR is left out: nothing says what it does.
fn switches(cx: &Ctx, bridge: &Bridge) -> Vec<Switch> {
    let b = cx.board();
    let lines = Lines::of(cx, bridge);
    let mut out = Vec::new();
    for part in cx.view().fitted_components() {
        if !is_n_type(cx.classes().get(part)) {
            continue;
        }
        for TransistorPins {
            control,
            source,
            drain,
        } in cx.pins().transistors(cx.view(), part)
        {
            let net = |pin: &PinId| b.pin(*pin).net;
            let Some(base_line) = net(&control).and_then(|n| lines.at(n)) else {
                continue;
            };
            let Some(emitter) = source.first().and_then(net) else {
                continue;
            };
            let emitter_line = lines.at(emitter);
            if emitter_line.is_none() && !cx.power().is_ground(emitter) {
                continue;
            }
            let inputs: BTreeSet<PinId> = drain
                .iter()
                .flat_map(|pin| connected_ends(cx, *pin, Mode::Dc))
                .filter(|pin| cx.classes().get(b.pin(*pin).part).is_programmable())
                .collect();
            for input in inputs {
                let resets = is_reset(cx, input) && resets_when_low(cx, input);
                if resets || is_boot(cx, input) {
                    out.push(Switch {
                        transistor: part,
                        base: control,
                        base_line,
                        emitter_line,
                        input,
                        resets,
                    });
                }
            }
        }
    }
    out
}

/// An NPN or an N-channel MOSFET, on with its base or gate high
fn is_n_type(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Bjt {
            polarity: Some(BjtPolarity::Npn)
        } | PartClass::Mosfet {
            channel: Some(Channel::N)
        }
    )
}

/// Whether a low level on a reset or enable pin stops the MCU
fn resets_when_low(cx: &Ctx, pin: PinId) -> bool {
    match cx.pins().what(pin).and_then(PinUse::runs_high) {
        Some(runs_high) => runs_high,
        None => cx.mcu_pins().at_reset(pin).contains(&ResetRole::Reset),
    }
}

/// The nets that follow RTS and DTR through resistors
struct Lines {
    /// The nets of the pins themselves
    own: BTreeMap<NetId, Line>,
    rts: BTreeSet<NetId>,
    dtr: BTreeSet<NetId>,
}

impl Lines {
    fn of(cx: &Ctx, bridge: &Bridge) -> Lines {
        let own = |pins: &[PinId]| -> BTreeSet<NetId> {
            pins.iter().filter_map(|pin| connected(cx, *pin)).collect()
        };
        let far = |nets: &BTreeSet<NetId>| -> BTreeSet<NetId> {
            nets.iter()
                .flat_map(|net| reached(cx, *net, Mode::Dc, PARTS_MAX))
                .collect()
        };
        let (rts, dtr) = (own(&bridge.rts), own(&bridge.dtr));
        let on = |nets: &BTreeSet<NetId>, line: Line| -> Vec<(NetId, Line)> {
            nets.iter().map(|net| (*net, line)).collect()
        };
        Lines {
            own: [on(&rts, Line::Rts), on(&dtr, Line::Dtr)]
                .into_iter()
                .flatten()
                .collect(),
            rts: far(&rts),
            dtr: far(&dtr),
        }
    }

    /// The line a net follows; `None` for another net and for one that resistors join to both
    fn at(&self, net: NetId) -> Option<Line> {
        if let Some(line) = self.own.get(&net) {
            return Some(*line);
        }
        match (self.rts.contains(&net), self.dtr.contains(&net)) {
            (true, false) => Some(Line::Rts),
            (false, true) => Some(Line::Dtr),
            _ => None,
        }
    }
}

fn fault_finding(cx: &Ctx, bridge: &Bridge, mcu: PartId, fault: &Fault) -> Finding {
    let pins_of = |line: Line| match line {
        Line::Rts => pin_list(cx, &bridge.rts),
        Line::Dtr => pin_list(cx, &bridge.dtr),
    };
    let who = designators(cx, [mcu]);
    let input = |s: &Switch| pin_list(cx, &[s.input]);
    let of = |s: &Switch| designators(cx, [s.transistor]);
    let (message, about): (String, Vec<&Switch>) = match fault {
        Fault::HeldAtIdle(s) => (
            format!(
                "{} pulls {} of {who} low while {} is high, the level it has with no program on the port: its emitter or source is at ground, so {who} is held in reset",
                of(s),
                input(s),
                pins_of(s.base_line)
            ),
            vec![s],
        ),
        Fault::NeverOn(s) => (
            format!(
                "{} never turns on: its base or gate and its emitter or source both follow {}, so nothing drives {} of {who}",
                of(s),
                pins_of(s.base_line),
                input(s)
            ),
            vec![s],
        ),
        Fault::Together(reset, boot) => (
            format!(
                "{} and {} switch {} and {} of {who} by {} in the same way: no order of RTS and DTR lets {who} out of reset with its boot pin held",
                of(reset),
                of(boot),
                input(reset),
                input(boot),
                pins_of(reset.base_line)
            ),
            vec![reset, boot],
        ),
        Fault::Exchanged(reset, boot) => (
            format!(
                "{} resets {who} by DTR and {} sets its boot pin {} by RTS: esptool resets by RTS and selects the bootloader by DTR, so it cannot start the bootloader of {who} by itself",
                of(reset),
                of(boot),
                input(boot)
            ),
            vec![reset, boot],
        ),
    };
    let found = cx
        .finding(&META)
        .part(bridge.part)
        .part(mcu)
        .related_parts(about.iter().map(|s| s.transistor))
        .related_pins(bridge.modem().copied())
        .related_pins(about.iter().flat_map(|s| [s.base, s.input]))
        .message(message)
        .fix("two NPN transistors: the one at the reset with its emitter on RTS and its base through a resistor on DTR, the one at the boot pin with its emitter on DTR and its base through a resistor on RTS");
    bridge.with_roles(cx, found).candidate().build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbered_uart_pins() {
        let is = is_numbered_uart;
        assert!(is("RXD0/IO3", PinFunction::UartRx));
        assert!(is("TXD0/IO1", PinFunction::UartTx));
        assert!(is("U0TXD", PinFunction::UartTx));
        assert!(!is("RXD0/IO3", PinFunction::UartTx));
        assert!(!is("ETH_RXD0", PinFunction::UartRx));
        assert!(!is("IO0", PinFunction::UartRx));
    }
}
