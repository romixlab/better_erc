//! `ERR-1` Known hardware erratum touches this circuit

use super::err_1_mcu::{backup_supply, jtag_without_reset, own_reference_beside_signal, phy_on};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::Node;
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::value::format_si;
use erc_model::part_data::{Erratum, ErratumWhen};
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, Provenance, Unit};
use erc_parts::mpn::mpns;
use std::collections::BTreeSet;

pub struct Err1;

static META: CheckMeta = CheckMeta {
    id: "ERR-1",
    category: "ERR",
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
    params: &[],
};

/// Most parts between a pin and the switch, the rail or the part at the far end of its line
const LINE: Limits = Limits {
    parts_max: 3,
    stop_at_power: true,
};

impl Check for Err1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The errata in the part data whose circuit is on the board. A part whose number names a stepping without the
    /// fault is left out; one that names no stepping is reported.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter_map(|part| Some((part, cx.part_data().get(part)?)))
            .flat_map(|(part, entry)| {
                let source = Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: entry.entry.clone(),
                };
                entry
                    .data
                    .errata
                    .iter()
                    .filter(move |erratum| !fixed(cx, part, erratum))
                    .filter_map(move |erratum| {
                        let shown = circuit(cx, part, &erratum.when)?;
                        Some(finding(cx, part, erratum, shown, source.clone()))
                    })
            })
            .collect()
    }
}

/// Whether a part number of the part ends with a stepping that has the fault no more
fn fixed(cx: &Ctx, part: PartId, erratum: &Erratum) -> bool {
    let view = cx.view();
    let value = view.value_text(part).unwrap_or_default();
    mpns(view, part)
        .into_iter()
        .map(|(_, mpn)| mpn)
        .chain([value])
        .any(|number| {
            let number = number.trim().to_uppercase();
            erratum
                .fixed_in
                .iter()
                .any(|s| number.ends_with(s.as_str()))
        })
}

/// The circuit an erratum shows in, as found on the board
pub(super) struct Circuit {
    /// The pins of the part it is about
    pub pins: Vec<PinId>,
    /// The other pins of the part that the text names
    pub named: Vec<PinId>,
    /// The other parts the text names
    pub parts: BTreeSet<PartId>,
    /// What the pins do, to read after their list
    pub text: String,
}

fn circuit(cx: &Ctx, part: PartId, when: &ErratumWhen) -> Option<Circuit> {
    match when {
        ErratumWhen::SwitchedHigh {
            pins,
            pull_down_max,
        } => switched_high(cx, part, pins, *pull_down_max),
        ErratumWhen::BesideCrystal { crystal, signal } => beside_crystal(cx, part, crystal, signal),
        ErratumWhen::BusWithoutHeldReset { bus, reset } => {
            bus_without_held_reset(cx, part, bus, reset)
        }
        ErratumWhen::I2cController => i2c_controller(cx, part),
        ErratumWhen::JtagWithoutReset { reset } => jtag_without_reset(cx, part, reset),
        ErratumWhen::OwnReferenceBesideSignal { reference, signal } => {
            own_reference_beside_signal(cx, part, reference, signal)
        }
        ErratumWhen::BackupSupply {
            backup,
            supply,
            crystal,
            shared,
        } => backup_supply(cx, part, backup, supply, crystal, *shared),
        ErratumWhen::PhyOn { pins } => phy_on(cx, part, pins),
    }
}

fn finding(
    cx: &Ctx,
    part: PartId,
    erratum: &Erratum,
    circuit: Circuit,
    source: Provenance,
) -> Finding {
    let name = &cx.board().part(part).designator;
    let mut finding = cx
        .finding(&META)
        .part(part)
        .key(&*erratum.id)
        .related_pins(circuit.pins.iter().chain(&circuit.named).copied())
        .related_parts(circuit.parts)
        .message(format!(
            "{name} has erratum {}, which touches this circuit: {} {}; {}",
            erratum.id,
            pin_list(cx, &circuit.pins),
            circuit.text,
            erratum.effect
        ))
        .fact(format!("{name} erratum"), &erratum.doc, source)
        .input("erratum", &erratum.id)
        .input("circuit", &circuit.text)
        .fix(&*erratum.fix);
    if erratum.by_firmware {
        finding = finding.severity(Severity::Suggestion);
    }
    finding.build()
}

/// The pins that a switch takes to a supply and that no resistor strong enough takes back to ground. A pin that
/// another part may drive, or whose pull-down does not read, is left out.
fn switched_high(cx: &Ctx, part: PartId, names: &[String], pull_down_max: f64) -> Option<Circuit> {
    let b = cx.board();
    let mut pins = Vec::new();
    let mut switches = BTreeSet::new();
    for pin in named_pins(cx.view(), part, names) {
        let Some(net) = b.pin(pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
            continue;
        };
        let driven = net_pins(b, net).any(|p| {
            let other = b.pin(p).part;
            other != part && cx.fitted(other) && cx.classes().get(other).is_ic()
        });
        let to_supply = switches_to_supply(cx, net);
        if !driven && !to_supply.is_empty() && !held_low(cx, net, pull_down_max) {
            pins.push(pin);
            switches.extend(to_supply);
        }
    }
    let text = format!(
        "switched to a supply by {} with no pull-down of {} or less",
        designators(cx, switches.iter().copied()),
        format_si(pull_down_max, Unit::Ohm)
    );
    (!pins.is_empty()).then_some(Circuit {
        pins,
        named: Vec::new(),
        parts: switches,
        text,
    })
}

/// The switches between a net and a supply, with nothing but resistors beside them
fn switches_to_supply(cx: &Ctx, net: NetId) -> BTreeSet<PartId> {
    let conduction = cx.conduction();
    conduction
        .reach(cx.power(), net, Mode::Logic, LINE)
        .iter()
        .filter(|path| cx.power().is_power_net(path.end) && !cx.power().is_ground(path.end))
        .map(|path| -> Vec<&Edge> { path.edges.iter().map(|i| &conduction.edges[*i]).collect() })
        .filter(|edges| {
            edges.iter().all(|e| {
                matches!(
                    e.element,
                    Element::Switch | Element::Resistor(_) | Element::Short
                )
            })
        })
        .flatten()
        .filter(|e| e.element == Element::Switch)
        .map(|e| e.part)
        .collect()
}

/// Whether a path to ground of at most `ohms_max`, or of a value that does not read, holds the net low
fn held_low(cx: &Ctx, net: NetId, ohms_max: f64) -> bool {
    cx.conduction()
        .reach(cx.power(), net, Mode::Dc, LINE)
        .iter()
        .filter(|path| cx.power().is_ground(path.end))
        .any(|path| path.ohms.is_none_or(|ohms| ohms <= ohms_max))
}

/// The pins of `names` that the part runs a crystal on, and the crystals there
pub(super) fn crystals_at(
    cx: &Ctx,
    part: PartId,
    names: &[String],
) -> (Vec<PinId>, BTreeSet<PartId>) {
    let runs: Vec<PinId> = named_pins(cx.view(), part, names)
        .into_iter()
        .filter(|pin| {
            matches!(
                cx.pins().what(*pin),
                Some(PinUse::CrystalIn | PinUse::CrystalOut)
            )
        })
        .collect();
    let b = cx.board();
    let crystals: BTreeSet<PartId> = runs
        .iter()
        .filter_map(|pin| b.pin(*pin).net)
        .flat_map(|net| net_pins(b, net))
        .map(|pin| b.pin(pin).part)
        .filter(|p| cx.classes().get(*p) == PartClass::Crystal)
        .collect();
    (runs, crystals)
}

/// The pins of `names` that carry a signal
pub(super) fn signal_pins(cx: &Ctx, part: PartId, names: &[String]) -> Vec<PinId> {
    named_pins(cx.view(), part, names)
        .into_iter()
        .filter(|pin| {
            cx.board()
                .pin(*pin)
                .net
                .is_some_and(|net| carries_signal(cx, part, net))
        })
        .collect()
}

/// The signal pins that something beside passives is on, when the part runs a crystal on the crystal pins
fn beside_crystal(
    cx: &Ctx,
    part: PartId,
    crystal: &[String],
    signal: &[String],
) -> Option<Circuit> {
    let (runs, crystals) = crystals_at(cx, part, crystal);
    let pins = signal_pins(cx, part, signal);
    if crystals.is_empty() || pins.is_empty() {
        return None;
    }
    let text = format!(
        "in use beside crystal {} at {}",
        designators(cx, crystals.iter().copied()),
        pin_list(cx, &runs)
    );
    Some(Circuit {
        pins: pins.into_iter().chain(runs).collect(),
        named: Vec::new(),
        parts: crystals,
        text,
    })
}

/// Whether something that takes or makes a signal is on a net of the part, directly or behind series parts: anything
/// but passives and test points
fn carries_signal(cx: &Ctx, part: PartId, net: NetId) -> bool {
    let b = cx.board();
    if cx.power().is_power_net(net) || b.net(net).kind == NetKind::Unconnected {
        return false;
    }
    on_line(cx, part, net).into_iter().any(|other| {
        let class = cx.classes().get(other);
        class.is_ic()
            || class.is_transistor()
            || class.is_connector()
            || class.is_switch()
            || class.is_led()
    })
}

/// The other fitted parts on a net and behind its series parts, no rail in between
pub(super) fn on_line(cx: &Ctx, part: PartId, net: NetId) -> BTreeSet<PartId> {
    let b = cx.board();
    cx.conduction()
        .reach(cx.power(), net, Mode::Dc, LINE)
        .iter()
        .map(|path| path.end)
        .filter(|end| !cx.power().is_power_net(*end))
        .chain([net])
        .flat_map(|net| net_pins(b, net))
        .map(|pin| b.pin(pin).part)
        .filter(|other| *other != part && cx.fitted(*other))
        .collect()
}

/// The bus pins that share their nets with other ICs, when the reset pin rises with the supply: no capacitor and no
/// resistor to ground on it, and nothing that could drive it
fn bus_without_held_reset(cx: &Ctx, part: PartId, bus: &[String], reset: &str) -> Option<Circuit> {
    let b = cx.board();
    let mut others = BTreeSet::new();
    let pins: Vec<PinId> = named_pins(cx.view(), part, bus)
        .into_iter()
        .filter(|pin| {
            let Some(net) = b.pin(*pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
                return false;
            };
            let there: Vec<PartId> = net_pins(b, net)
                .map(|p| b.pin(p).part)
                .filter(|p| *p != part && cx.fitted(*p) && cx.classes().get(*p).is_ic())
                .collect();
            others.extend(there.iter().copied());
            !there.is_empty()
        })
        .collect();
    let [reset_pin] = named_pins(cx.view(), part, &[reset.to_owned()])[..] else {
        return None;
    };
    let net = b.pin(reset_pin).net?;
    let has_capacitor = cx.conduction().edges_at(net).any(|edge| {
        matches!(edge.element, Element::Capacitor(_)) && cx.power().is_ground(edge.far(net))
    });
    let held = cx.power().is_ground(net)
        || !cx.power().is_power_net(net)
            && (has_capacitor || held_low(cx, net, f64::INFINITY) || carries_signal(cx, part, net));
    if pins.is_empty() || held {
        return None;
    }
    let text = format!(
        "on a bus with {}, and nothing holds {} low while the supply rises",
        designators(cx, others.iter().copied()),
        pin_list(cx, &[reset_pin])
    );
    Some(Circuit {
        pins: pins.into_iter().chain([reset_pin]).collect(),
        named: Vec::new(),
        parts: others,
        text,
    })
}

/// The pins of a programmable part on I2C buses with other parts
fn i2c_controller(cx: &Ctx, part: PartId) -> Option<Circuit> {
    let b = cx.board();
    if !cx.classes().get(part).is_programmable() {
        return None;
    }
    let nets: BTreeSet<NetId> = cx
        .i2c()
        .buses
        .iter()
        .filter(|bus| {
            bus.nodes
                .iter()
                .any(|node| matches!(node, Node::Device(p) if *p == part))
        })
        .flat_map(|bus| [bus.scl, bus.sda])
        .collect();
    let pins: Vec<PinId> = b
        .part(part)
        .pins
        .iter()
        .copied()
        .filter(|pin| b.pin(*pin).net.is_some_and(|net| nets.contains(&net)))
        .collect();
    (!pins.is_empty()).then(|| Circuit {
        pins,
        named: Vec::new(),
        parts: BTreeSet::new(),
        text: "wired as an I2C controller".to_owned(),
    })
}

inventory::submit!(Registered(&Err1));

#[cfg(test)]
mod tests {
    #[test]
    fn errata_in_the_circuit() {
        // U1 (E9): the button at GPIO2 has no pull-down and the one at GPIO3 only 100 kΩ. U4: PC13 drives a transistor
        // beside the 32 kHz crystal. U7: the hub shares a bus and its reset only has a pull-up. U10: the controller of
        // an I2C bus. Right or not judged: U1 GPIO4 (4.7 kΩ) and GPIO5 (button to ground), U2 (stepping A4), U5 (PC13
        // tied to ground), U6 (a BGA package), U8 (a capacitor on its reset)
        let found = crate::testing::fingerprints(&super::Err1, "err-1_errata_in_the_circuit");
        assert_eq!(
            found,
            [
                "ERR-1:part U1",
                "ERR-1:part U10",
                "ERR-1:part U4",
                "ERR-1:part U7"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn errata_of_the_mcu_pins() {
        // U1: PB4 drives a transistor beside a JTAG connector. U4: only a capacitor on VREF+, and PB10 is in use. U7: a
        // 32 kHz crystal and VBAT on VDD. U9: a PHY on PC2_C and PC3_C, and VBAT on a cell beside the crystal. Right:
        // U2 (PB4 is NJTRST), U3 (SWD only), U5 (VREF+ on the supply), U6 (no signal on PB10 and PB13), U8 (VBAT on a
        // cell), U11 (a transistor on PC2_C)
        let found = crate::testing::fingerprints(&super::Err1, "err-1_mcu_errata");
        assert_eq!(
            found,
            [
                "ERR-1:part U1",
                "ERR-1:part U4",
                "ERR-1:part U7",
                "ERR-1:part U9",
                "ERR-1:part U9"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_phy_behind_series_resistors() {
        // U1: 33 Ω in the MII lines on PC2_C and PC3_C
        let found = crate::testing::fingerprints(&super::Err1, "err-1_mii_series_resistors");
        assert_eq!(found, ["ERR-1:part U1"], "{found:?}");
    }
}
