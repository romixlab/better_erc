//! `HS-17` ESD array supplied below its lines

use super::pair_links::{is_usb_connector, usb_half};
use crate::lvl::level_links::{Network, rail};
use crate::lvl::rail_text;
use crate::meta::*;
use crate::rate::rate_11_supply::database;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::can_line;
use erc_analysis::pins::{Drive, PinUse, named_pins};
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Hs17;

static META: CheckMeta = CheckMeta {
    id: "HS-17",
    category: "HS",
    severity: Severity::Warning,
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
    overlaps: &[],
    params: &[Param {
        name: "above_supply_max",
        default: 0.5,
        unit: "V",
        doc: "how far a line's high level may be above the supply pin of its ESD array: the diode between them hardly conducts below that",
        choices: &[],
    }],
};

/// The high level of a full-speed USB data line, volts
const USB_HIGH: f64 = 3.3;

/// A high level that a protected line reaches
struct High {
    /// The pin of the array
    line: PinId,
    volts: f64,
    /// What sets it, for the message
    by: String,
    /// The rails that `by` names
    rails: Vec<NetId>,
    /// The driving pin, when one does
    driver: Option<PinId>,
    source: Provenance,
    /// Whether the line surely reaches it: a pin that can also be an input may never drive
    is_sure: bool,
}

/// An ESD array with the rail on its supply pin
struct Array {
    part: PartId,
    supply: PinId,
    rail: NetId,
    volts: f64,
    lines: BTreeSet<PinId>,
}

impl Check for Hs17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The ESD arrays with diodes up to a supply pin, whose rail there is below the high level of a protected line.
    /// One on a linear regulator's output, while the connector of its lines brings a higher supply, is a candidate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter_map(|part| Array::of(cx, part))
            .filter_map(|array| too_high(cx, &array).or_else(|| weak_rail(cx, &array)))
            .collect()
    }
}

impl Array {
    /// `None` without the part data, or without a rail of known voltage on the supply pin
    fn of(cx: &Ctx, part: PartId) -> Option<Array> {
        let b = cx.board();
        let clamps = cx.part_data().get(part)?.data.rail_clamps.as_ref()?;
        let pins = |name: &String| named_pins(cx.view(), part, std::slice::from_ref(name));
        let supply = *pins(&clamps.supply).first()?;
        let rail = b.pin(supply).net.filter(|n| cx.power().is_rail(*n))?;
        Some(Array {
            part,
            supply,
            rail,
            volts: cx.power_tree().volts(rail)?,
            lines: clamps.lines.iter().flat_map(pins).collect(),
        })
    }

    /// The signal network on each line pin
    fn networks<'s>(&'s self, cx: &'s Ctx) -> impl Iterator<Item = (PinId, NetId, Network)> + 's {
        self.lines.iter().filter_map(move |line| {
            let net = cx.board().pin(*line).net?;
            (!cx.power().is_power_net(net)).then_some(())?;
            Some((*line, net, Network::around(cx, net)?))
        })
    }

    /// What the part database says of the diodes
    fn diodes(&self, cx: &Ctx) -> Option<(String, Provenance)> {
        let entry = cx.part_data().get(self.part)?;
        let clamps = entry.data.rail_clamps.as_ref()?;
        Some((
            format!("from each line up to {} ({})", clamps.supply, clamps.doc),
            database(entry),
        ))
    }
}

fn volts(v: f64) -> String {
    format_si(v, Unit::Volt)
}

/// How an IC's signal pin drives its line. A bus line (CAN) and an op-amp's output are no logic levels.
fn signal_drive(cx: &Ctx, pin: PinId) -> Option<Drive> {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    let is_signal = matches!(
        cx.pins().what(pin),
        None | Some(PinUse::Data | PinUse::Gpio | PinUse::ClockOut | PinUse::Interrupt)
    );
    (class.is_ic() && class != PartClass::Opamp && can_line(&p.name).is_none() && is_signal)
        .then(|| cx.pins().drive(pin))?
}

/// The high levels that the line on `net` reaches: from its pull-ups, from each output on it, and that of a USB port
fn highs(cx: &Ctx, line: PinId, net: NetId, network: &Network) -> Vec<High> {
    let b = cx.board();
    let rail_volts = |net: NetId| cx.power_tree().volts(net);
    let mut out = Vec::new();
    let pull_ups = network.pull_up_rails(cx);
    if !pull_ups.is_empty()
        && let Some((level, _)) = network.level_with(cx, None, net, &rail_volts)
    {
        let rails: Vec<String> = pull_ups.iter().map(|n| rail_text(cx, *n)).collect();
        out.push(High {
            line,
            volts: level,
            by: format!("a pull-up to {}", crate::text::and_list(&rails)),
            rails: pull_ups.into_iter().collect(),
            driver: None,
            source: Provenance::Derived {
                rule: "resistors and rails of the line".to_owned(),
            },
            is_sure: true,
        });
    }
    let pins: BTreeSet<PinId> = network.nets.iter().flat_map(|n| net_pins(b, *n)).collect();
    for pin in pins.into_iter().filter(|p| cx.fitted(b.pin(*p).part)) {
        if is_usb_connector(cx.classes().get(b.pin(pin).part)) && usb_half(cx, pin).is_some() {
            out.push(High {
                line,
                volts: USB_HIGH,
                by: format!("the USB port at {}", pin_list(cx, &[pin])),
                rails: Vec::new(),
                driver: Some(pin),
                source: Provenance::Derived {
                    rule: "USB 2.0 table 7-7: a full-speed data line is 2.8 V to 3.6 V high"
                        .to_owned(),
                },
                is_sure: true,
            });
            continue;
        }
        let is_sure = match signal_drive(cx, pin) {
            Some(Drive::PushPull) => true,
            Some(Drive::Bidirectional | Drive::Tristate) => false,
            _ => continue,
        };
        let (Some(from), Some(supply)) = (b.pin(pin).net, rail(cx, pin)) else {
            continue;
        };
        let driven = Some((from, supply.volts));
        if let Some((level, _)) = network.level_with(cx, driven, net, &rail_volts) {
            out.push(High {
                line,
                volts: level,
                by: format!(
                    "{} on {}",
                    pin_list(cx, &[pin]),
                    rail_text(cx, supply.net)
                ),
                rails: vec![supply.net],
                driver: Some(pin),
                source: supply.source,
                is_sure,
            });
        }
    }
    out
}

/// The finding on an array with a line above its supply pin: for the highest level, a sure one first
fn too_high(cx: &Ctx, array: &Array) -> Option<Finding> {
    let limit = array.volts + cx.param(&META, "above_supply_max");
    let over: Vec<High> = array
        .networks(cx)
        .flat_map(|(line, net, network)| highs(cx, line, net, &network))
        .filter(|high| high.volts > limit)
        .collect();
    let is_sure = over.iter().any(|high| high.is_sure);
    let over: Vec<High> = over.into_iter().filter(|h| h.is_sure == is_sure).collect();
    let worst = over.iter().max_by(|a, b| a.volts.total_cmp(&b.volts))?;
    let lines: BTreeSet<PinId> = over.iter().map(|high| high.line).collect();
    let lines: Vec<PinId> = lines.into_iter().collect();
    let (diodes, database) = array.diodes(cx)?;
    let f = cx
        .finding(&META)
        .pin(array.supply)
        .related_pins(lines.iter().copied())
        .related_pins(over.iter().filter_map(|high| high.driver))
        .related_nets([array.rail])
        .related_nets(worst.rails.iter().copied())
        .message(format!(
            "{} is on {}, but the level at {} {} up to {}, from {}: the ESD diodes lead the line into the rail",
            pin_list(cx, &[array.supply]),
            rail_text(cx, array.rail),
            pin_list(cx, &lines),
            if is_sure { "goes" } else { "can go" },
            volts(worst.volts),
            worst.by,
        ))
        .fact("diodes of the ESD array", diodes, database)
        .fact(
            format!("high level at {}", cx.board().pin_name(worst.line)),
            volts(worst.volts),
            worst.source.clone(),
        )
        .input("supply", array.volts)
        .input("line_high", worst.volts)
        .fix("the supply pin on a rail at least as high as the lines, or an ESD array without diodes to a supply");
    Some(if is_sure {
        f.build()
    } else {
        f.candidate().build()
    })
}

/// The candidate for an array on a linear regulator's output, while the connector of its lines has a higher rail on
/// another contact: a surge raises the output, as a linear regulator takes no current in
fn weak_rail(cx: &Ctx, array: &Array) -> Option<Finding> {
    let b = cx.board();
    let regulator = cx
        .power_tree()
        .made_by(array.rail)
        .filter(|c| c.kind == ConverterKind::Linear)?
        .part;
    let least = array.volts + cx.param(&META, "above_supply_max");
    let connectors: BTreeSet<PartId> = array
        .networks(cx)
        .flat_map(|(_, _, network)| network.nets)
        .flat_map(|net| net_pins(b, net))
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_connector())
        .collect();
    let (contact, higher) = connectors
        .iter()
        .flat_map(|part| b.part(*part).pins.iter().copied())
        .find_map(|pin| {
            let net = b.pin(pin).net.filter(|n| cx.power().is_rail(*n))?;
            (cx.power_tree().volts(net)? > least).then_some((pin, net))
        })?;
    let (diodes, database) = array.diodes(cx)?;
    Some(
        cx.finding(&META)
            .pin(array.supply)
            .related_pins([contact])
            .related_parts([regulator])
            .related_nets([array.rail, higher])
            .message(format!(
                "{} is on {}, the output of the linear regulator {}: a surge on the lines raises that rail, while {} has {}",
                pin_list(cx, &[array.supply]),
                rail_text(cx, array.rail),
                b.part(regulator).designator,
                pin_list(cx, &[contact]),
                rail_text(cx, higher),
            ))
            .fact("diodes of the ESD array", diodes, database)
            .fix("the supply pin on the supply contact of the connector, if the lines stand that level")
            .candidate()
            .build(),
    )
}

inventory::submit!(Registered(&Hs17));

#[cfg(test)]
mod tests {
    #[test]
    fn supply_pins_below_the_lines() {
        // D1 on +1V8 with a USB port, D2 on +3V3 with a pull-up to +5V, D3 on +3V3 with a 5 V output. Candidates: D4
        // on +1V8 with a 3.3 V MCU pin, D5 on the LDO output with 5 V on its connector. Right: D6 on VBUS, D7 on the
        // rail of its lines, D8 with an open supply pin
        let found = crate::testing::fingerprints(&super::Hs17, "hs-17_esd_array_supply");
        assert_eq!(
            found,
            [
                "HS-17:pin D1.5",
                "HS-17:pin D2.5",
                "HS-17:pin D3.4",
                "HS-17:pin D4.5",
                "HS-17:pin D5.5",
            ],
            "{found:?}"
        );
    }
}
