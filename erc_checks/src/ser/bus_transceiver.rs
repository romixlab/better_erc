//! The CAN and RS-485 transceivers of a board, by the names of their pins, and the nets a pin is wired to over
//! parts in series.

use crate::Ctx;
use erc_analysis::conduction::Element;
use erc_analysis::interface::{can_line, termination_pins};
use erc_analysis::names::{self, Function, Half};
use erc_model::class::TransceiverKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The functions of a pin's name, one per `/`-separated part
pub(super) fn functions(cx: &Ctx, pin: PinId) -> Vec<Function> {
    names::functions(&cx.board().pin(pin).name)
}

/// The pins of a part that state the function `name`, in pin order
fn pins_named(cx: &Ctx, part: PartId, name: &str) -> Vec<PinId> {
    let pins = &cx.board().part(part).pins;
    pins.iter()
        .copied()
        .filter(|p| functions(cx, *p).iter().any(|f| f.name == name))
        .collect()
}

/// The fitted ICs with both lines of a CAN bus
pub(super) fn can_transceivers(cx: &Ctx) -> Vec<PartId> {
    let has = |part: PartId, half: Half| can_pin(cx, part, half).is_some();
    cx.view()
        .fitted_components()
        .filter(|p| cx.classes().get(*p).is_ic())
        .filter(|p| has(*p, Half::Pos) && has(*p, Half::Neg))
        .collect()
}

/// The pin of an RS-485 bus line: `A` and `B`, or `D+` and `D-` on a part without them
fn rs485_pins(cx: &Ctx, part: PartId, half: Half) -> Vec<PinId> {
    let (letter, sign) = match half {
        Half::Pos => ("A", "D+"),
        Half::Neg => ("B", "D-"),
    };
    let lettered = pins_named(cx, part, letter);
    if !lettered.is_empty() {
        return lettered;
    }
    let b = cx.board();
    let pins = b.part(part).pins.iter().copied();
    pins.filter(|p| b.pin(*p).name.trim().eq_ignore_ascii_case(sign))
        .collect()
}

/// The fitted ICs with both lines of an RS-485 receiver or half-duplex bus, `A` and `B` or `D+` and `D-`. A part whose
/// class does not say RS-485 needs a driver enable and a receiver enable beside them; LVDS transceivers have the same
/// pins. One that says USB has its USB port on `D+` and `D-`.
pub(super) fn rs485_transceivers(cx: &Ctx) -> Vec<PartId> {
    let has = |part: PartId, name: &str| !pins_named(cx, part, name).is_empty();
    let line = |part: PartId, half: Half| !rs485_pins(cx, part, half).is_empty();
    cx.view()
        .fitted_components()
        .filter(|p| cx.classes().get(*p).is_ic())
        .filter(|p| line(*p, Half::Pos) && line(*p, Half::Neg))
        .filter(|p| match cx.classes().get(*p) {
            PartClass::Transceiver { kind: Some(kind) } => kind == TransceiverKind::Rs485,
            _ => has(*p, "DE") && has(*p, "RE") && !says(cx, *p, "lvd"),
        })
        .filter(|p| has(*p, "A") && has(*p, "B") || !says(cx, *p, "usb"))
        .collect()
}

/// Whether the symbol, value or description of a part contains `word`, lower case
fn says(cx: &Ctx, part: PartId, word: &str) -> bool {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        p.lib_id.as_str(),
        cx.view().value_text(part).unwrap_or(""),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        p.field("Description").unwrap_or(""),
    ]
    .iter()
    .any(|text| text.to_lowercase().contains(word))
}

fn can_pin(cx: &Ctx, part: PartId, half: Half) -> Option<PinId> {
    let b = cx.board();
    let mut pins = b.part(part).pins.iter().copied();
    pins.find(|p| can_line(&b.pin(*p).name) == Some(half))
}

/// The nets of a transceiver's CANH and CANL pins
pub(super) fn can_lines(cx: &Ctx, part: PartId) -> Option<[NetId; 2]> {
    let net = |half: Half| cx.board().pin(can_pin(cx, part, half)?).net;
    Some([net(Half::Pos)?, net(Half::Neg)?])
}

/// The nets of a transceiver's bus pins, `A` or `D+` first
pub(super) fn rs485_lines(cx: &Ctx, part: PartId) -> Option<[NetId; 2]> {
    let net = |half: Half| {
        let mut pins = rs485_pins(cx, part, half).into_iter();
        pins.find_map(|p| cx.board().pin(p).net)
    };
    Some([net(Half::Pos)?, net(Half::Neg)?])
}

/// Whether a transceiver has a pin that switches a termination inside it
pub(super) fn terminates_itself(cx: &Ctx, part: PartId) -> bool {
    !termination_pins(cx.board(), part).is_empty()
}

/// The nets joined to `start` by windings, ferrites, fuses, ties and resistors up to `ohms_max`, `start` among
/// them; rails, grounds and jumpers end the way
pub(super) fn wired(cx: &Ctx, start: NetId, ohms_max: f64) -> BTreeSet<NetId> {
    let mut nets = BTreeSet::from([start]);
    let mut open = vec![start];
    while let Some(net) = open.pop() {
        for edge in cx.conduction().edges_at(net) {
            let passes = match edge.element {
                Element::Resistor(Some(ohms)) => ohms <= ohms_max,
                Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse => {
                    cx.classes().get(edge.part) != PartClass::Jumper
                }
                _ => false,
            };
            let far = edge.far(net);
            if passes && !cx.power().is_power_net(far) && nets.insert(far) {
                open.push(far);
            }
        }
    }
    nets
}
