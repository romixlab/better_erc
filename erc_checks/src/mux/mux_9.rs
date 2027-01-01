//! `MUX-9` Pin of the module's own flash, or an input-only pin, used as an IO

use super::mux_pins::shown;
use crate::boot::boot_pins::{Level, level};
use crate::meta::*;
use crate::rate::rate_11_supply::database;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::Node;
use erc_analysis::pins::{Drive, PinUse, named_pins};
use erc_model::class::ConnectorKind;
use erc_model::part_data::{GpioLimit, GpioLimitKind, PartEntry};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Mux9;

static META: CheckMeta = CheckMeta {
    id: "MUX-9",
    category: "MUX",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &["IO-1"],
    params: &[],
};

/// A pin that is no plain GPIO, and what its part's data says of it
struct Limited<'c> {
    pin: PinId,
    net: NetId,
    limit: &'c GpioLimit,
    entry: &'c PartEntry,
}

/// What shares a net with the part's own memory
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum User {
    /// The pin sits on this rail or ground
    Power(NetId),
    Parts(Vec<PartId>),
}

/// What an input-only pin would have to drive
enum Load {
    Led(PartId),
    /// A transistor's gate or base
    Control(PinId),
    /// An input of another IC
    Input(PinId),
    /// A line of an I2C bus
    I2c(&'static str),
}

impl Check for Mux9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins that the part data marks as no plain GPIO. A pin with the part's own flash or PSRAM on it is reported
    /// when another part uses it or a rail holds it; off-package memory shares these pins on purpose, and a connector
    /// or a pull resistor alone uses nothing. A pin without an output driver is reported when its net needs a driver
    /// and nothing else on it can be one.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let limited = limited(cx);
        let mut out = on_memory(cx, &limited);
        out.extend(
            limited
                .iter()
                .filter(|l| l.limit.limit == GpioLimitKind::InputOnly)
                .filter_map(|l| {
                    let level = level(cx, l.net);
                    undriven(cx, l, &level).map(|load| no_driver(cx, l, &level, &load))
                }),
        );
        out
    }
}

/// The fitted parts' pins with a limit, in order of part and table
fn limited<'c>(cx: &'c Ctx<'_>) -> Vec<Limited<'c>> {
    let b = cx.board();
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        if !cx.fitted(*part) {
            continue;
        }
        for limit in &entry.data.gpio_limits {
            for pin in named_pins(cx.view(), *part, &limit.names) {
                if let Some(net) = b.pin(pin).net {
                    out.push(Limited {
                        pin,
                        net,
                        limit,
                        entry,
                    });
                }
            }
        }
    }
    out
}

/// The pins of the own memory that something else uses, one finding for each part and what uses its pins
fn on_memory(cx: &Ctx, limited: &[Limited]) -> Vec<Finding> {
    let mut found: BTreeMap<(PartId, User), Vec<&Limited>> = BTreeMap::new();
    for l in limited {
        if l.limit.limit == GpioLimitKind::OwnMemory
            && let Some(user) = user(cx, l)
        {
            let part = cx.board().pin(l.pin).part;
            found.entry((part, user)).or_default().push(l);
        }
    }
    found
        .iter()
        .filter_map(|((part, user), pins)| shared(cx, *part, user, pins))
        .collect()
}

/// What uses a pin besides the memory inside: a rail or ground on the pin itself, or the parts behind its resistors
fn user(cx: &Ctx, l: &Limited) -> Option<User> {
    if cx.power().is_power_net(l.net) {
        return Some(User::Power(l.net));
    }
    let b = cx.board();
    let parts: BTreeSet<PartId> = level(cx, l.net)
        .others(cx, l.pin)
        .filter(|p| uses(cx, *p))
        .map(|p| b.pin(p).part)
        .collect();
    (!parts.is_empty()).then(|| User::Parts(parts.into_iter().collect()))
}

/// Whether a pin makes its net a signal of its own: an IC's whose direction is known, an LED's, a transistor's, a
/// switch's or a card socket's. A memory belongs there: the lines of the memory inside also lead to one outside.
fn uses(cx: &Ctx, pin: PinId) -> bool {
    let class = cx.classes().get(cx.board().pin(pin).part);
    match class {
        PartClass::Memory { .. } => false,
        PartClass::Connector { kind } => kind == Some(ConnectorKind::Card),
        _ if class.is_ic() => cx.pins().drive(pin).is_some(),
        _ => class.is_led() || class.is_transistor() || class.is_switch(),
    }
}

fn shared(cx: &Ctx, part: PartId, user: &User, pins: &[&Limited]) -> Option<Finding> {
    let b = cx.board();
    let first = pins.first()?;
    let ids: Vec<PinId> = pins.iter().map(|l| l.pin).collect();
    let many = ids.len() > 1;
    let what = match user {
        User::Power(net) => format!(
            "{} tied to {}",
            if many { "are" } else { "is" },
            b.net(*net).name
        ),
        User::Parts(parts) => format!(
            "{} used for {}",
            if many { "are" } else { "is" },
            designators(cx, parts.iter().copied())
        ),
    };
    let mut f = cx
        .finding(&META)
        .part(part)
        .pins(ids.iter().copied())
        .message(format!(
            "{} {what}, but the flash or PSRAM inside {} is on {}",
            pin_list(cx, &ids),
            b.part(part).designator,
            if many { "them" } else { "it" }
        ))
        .fact(
            format!("{} inside the part", shown(b, first.pin)),
            format!("on the part's own memory ({})", first.limit.doc),
            database(first.entry),
        );
    f = match user {
        User::Power(net) => f.related_nets([*net]),
        User::Parts(parts) => f.related_parts(parts.iter().copied()),
    };
    Some(
        f.fix("move the signal to a free GPIO and leave the memory's pins open")
            .build(),
    )
}

/// What the net of an input-only pin needs a driver for, when nothing on it is one
fn undriven(cx: &Ctx, l: &Limited, level: &Level) -> Option<Load> {
    if cx.power().is_power_net(l.net) || !level.nets.iter().all(|net| own_pins_read(cx, l, *net)) {
        return None;
    }
    if let Some(line) = i2c_line(cx, l) {
        return Some(Load::I2c(line));
    }
    let others: Vec<PinId> = level.others(cx, l.pin).collect();
    if !others.iter().all(|p| only_listens(cx, *p, level)) {
        return None;
    }
    let (up, down) = (!level.up.is_empty(), !level.down.is_empty());
    if up && down {
        return None;
    }
    let pins = cx.pins();
    others.iter().find_map(|p| {
        let class = cx.classes().get(cx.board().pin(*p).part);
        if class.is_led() {
            return (!up && !down && lights(cx, *p, level))
                .then(|| Load::Led(cx.board().pin(*p).part));
        }
        if class.is_transistor() {
            return (!up).then_some(Load::Control(*p));
        }
        if !class.is_ic() {
            return None;
        }
        let needs = match pins.what(*p)? {
            // Held inactive it is never selected, held active a part alone on its bus works
            PinUse::ChipSelect { active_low } => {
                if active_low {
                    !down
                } else {
                    !up
                }
            }
            PinUse::Enable { .. }
            | PinUse::OutputEnable { .. }
            | PinUse::Reset { .. }
            | PinUse::WriteProtect { .. }
            | PinUse::Hold { .. }
            | PinUse::Standby { .. }
            | PinUse::ClockIn
            | PinUse::Direction
            | PinUse::Mode
            | PinUse::Data => !up,
            _ => false,
        };
        needs.then_some(Load::Input(*p))
    })
}

/// Whether the part's own pins on a net all lack an output driver: another GPIO there would drive it
fn own_pins_read(cx: &Ctx, l: &Limited, net: NetId) -> bool {
    let b = cx.board();
    let part = b.pin(l.pin).part;
    net_pins(b, net)
        .filter(|p| b.pin(*p).part == part)
        .all(|p| {
            p == l.pin
                || l.entry
                    .data
                    .gpio_limits
                    .iter()
                    .filter(|o| o.limit == GpioLimitKind::InputOnly)
                    .any(|o| named_pins(cx.view(), part, &o.names).contains(&p))
        })
}

/// Whether a pin can never set its net's level: a resistor's, a test point's, a capacitor's to a rail or ground, an
/// LED's, a gate or base, or an IC's input
fn only_listens(cx: &Ctx, pin: PinId, level: &Level) -> bool {
    let b = cx.board();
    let part = b.pin(pin).part;
    let class = cx.classes().get(part);
    if class.is_capacitor() {
        return b
            .part(part)
            .pins
            .iter()
            .filter_map(|p| b.pin(*p).net)
            .all(|n| level.nets.contains(&n) || cx.power().is_power_net(n));
    }
    if class.is_transistor() {
        return matches!(cx.pins().what(pin), Some(PinUse::Gate | PinUse::Base));
    }
    if class.is_ic() {
        return cx.pins().drive(pin) == Some(Drive::Input);
    }
    class.is_resistor()
        || class.is_led()
        || class.is_dc_tie()
        || matches!(class, PartClass::Inductor | PartClass::TestPoint)
}

/// Whether an LED on the net gets its current from it: its other end leads to a rail or ground, with a resistor on the
/// way. Without one the LED may be the light sensor.
fn lights(cx: &Ctx, pin: PinId, own: &Level) -> bool {
    let b = cx.board();
    let Some(net) = b.pin(pin).net else {
        return false;
    };
    cx.conduction().edges_at(net).any(|e| {
        if e.part != b.pin(pin).part || e.element != Element::Diode {
            return false;
        }
        let far = level(cx, e.far(net));
        let ties = || far.up.iter().chain(&far.down);
        ties().next().is_some() && (own.nets.len() > 1 || ties().all(|tie| !tie.parts.is_empty()))
    })
}

/// The line of an I2C bus that the pin is on and can never pull low. Every other part of the bus must be a plain
/// device: SDA carries the acknowledge in either role, and SCL is the pin's own when all other parts only read it.
fn i2c_line(cx: &Ctx, l: &Limited) -> Option<&'static str> {
    let b = cx.board();
    let part = b.pin(l.pin).part;
    let bus = cx
        .i2c()
        .buses
        .iter()
        .find(|bus| bus.scl == l.net || bus.sda == l.net)?;
    let plain = bus.nodes.iter().all(|node| match node {
        Node::Device(p) => *p == part || !cx.classes().get(*p).is_programmable(),
        Node::TestPoint(_) => true,
        _ => false,
    });
    let others = || {
        net_pins(b, l.net).filter(|p| {
            let other = b.pin(*p).part;
            other != part && cx.fitted(other)
        })
    };
    let devices = others()
        .filter(|p| cx.classes().get(b.pin(*p).part).is_ic())
        .collect::<Vec<_>>();
    if !plain
        || devices.is_empty()
        || others().any(|p| cx.classes().get(b.pin(p).part).is_connector())
    {
        return None;
    }
    if bus.sda == l.net {
        return Some("SDA");
    }
    devices
        .iter()
        .all(|p| cx.pins().drive(*p) == Some(Drive::Input))
        .then_some("SCL")
}

fn no_driver(cx: &Ctx, l: &Limited, level: &Level, load: &Load) -> Finding {
    let b = cx.board();
    let needs = match load {
        Load::Led(led) => format!("LED {} needs a driver", b.part(*led).designator),
        Load::Control(pin) => format!("transistor {} needs a driver", pin_list(cx, &[*pin])),
        Load::Input(pin) => format!("input {} needs a driver", pin_list(cx, &[*pin])),
        Load::I2c(line) => format!("the {line} line of an I2C bus must be pulled low"),
    };
    let mut f = cx
        .finding(&META)
        .net(l.net)
        .pin(l.pin)
        .message(format!(
            "{} is input only, but {needs} and nothing else on the net is one",
            shown(b, l.pin)
        ))
        .fact(
            format!("{} output driver", shown(b, l.pin)),
            format!("none ({})", l.limit.doc),
            database(l.entry),
        );
    f = match load {
        Load::Led(led) => f.related_parts([*led]),
        Load::Control(pin) | Load::Input(pin) => f.related_pins([*pin]),
        Load::I2c(_) => f,
    };
    let ties: Vec<&str> = level
        .up
        .iter()
        .chain(&level.down)
        .map(|t| b.net(t.to).name.as_str())
        .collect();
    if !ties.is_empty() {
        f = f.fact(
            format!("{} level", b.net(l.net).name),
            format!("held at {} by resistors", and_list(&ties)),
            erc_model::Provenance::Derived {
                rule: "the resistors on the net".to_owned(),
            },
        );
    }
    f.fix("move the signal to a GPIO with an output; keep this pin for an input")
        .build()
}

inventory::submit!(Registered(&Mux9));

#[cfg(test)]
mod tests {
    #[test]
    fn module_pins_that_are_no_gpios() {
        // U1 (ESP32-WROOM-32): LED D1 on a flash pin, a flash pin tied to ground, a card socket on two more. U2
        // (ESP32-WROOM-32E with PSRAM): the sensor U3 on IO16. U4 (ESP32-WROOM-32E): LED D2 on IO34, the gate of Q1
        // on IO35, the chip select of U5 on SENSOR_VP with its pull-up, and SDA of U6 on SENSOR_VN. Right: U7
        // without PSRAM, whose IO16 drives U8, IO34 reads a button, IO35 a divider, SENSOR_VP an output of U8 and
        // SENSOR_VN goes to a header; U9, whose flash pins go to a header only
        let found = crate::testing::fingerprints(&super::Mux9, "mux-9_module_pins");
        assert_eq!(
            found,
            [
                "MUX-9:net /CS_FLASH|pin U4.4",
                "MUX-9:net /GATE|pin U4.7",
                "MUX-9:net /LED_IN|pin U4.6",
                "MUX-9:net /SDA|pin U4.5",
                "MUX-9:part U1|pin U1.17",
                "MUX-9:part U1|pin U1.18",
                "MUX-9:part U1|pin U1.19|pin U1.20",
                "MUX-9:part U2|pin U2.27",
            ],
            "{found:?}"
        );
    }
}
