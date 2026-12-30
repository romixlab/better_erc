//! `LVL-6` Better suited IO bank free for the net's voltage

use super::control_pins::is_passive;
use super::level_links::{Network, Rail, logic_drive, rail};
use super::rail_text;
use crate::mem::line_nets;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, named_pins};
use erc_model::part_data::{IoBank, PartEntry};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lvl6;

static META: CheckMeta = CheckMeta {
    id: "LVL-6",
    category: "LVL",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The part of the higher of two voltages by which they differ at least to be two levels
const APART_MIN: f64 = 0.05;

/// An FPGA bank with its supply and its pins that nothing is connected to
struct Bank<'c> {
    data: &'c IoBank,
    rail: NetId,
    volts: f64,
    free: Vec<PinId>,
}

/// An FPGA whose banks the part data gives
struct Fpga<'c> {
    part: PartId,
    entry: &'c PartEntry,
    banks: Vec<Bank<'c>>,
}

/// Lines of an FPGA with a level of their own at the far end of what shifts them
struct Shifted {
    /// The translator, or the resistors of the dividers
    by: BTreeSet<PartId>,
    /// The FPGA's pins
    pins: BTreeSet<PinId>,
    far: Rail,
}

impl Check for Lvl6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The translators whose lines all go from one FPGA to one rail, and the dividers in front of an FPGA's inputs,
    /// when the FPGA has enough free pins on banks supplied from that same rail. Pins with a further function are
    /// left out on both sides, so that every free pin can carry every line. A free pin counts for one finding only.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            if !cx.fitted(*part) || entry.data.io_banks.is_empty() {
                continue;
            }
            let fpga = Fpga::new(cx, *part, entry);
            let translators = cx.view().fitted_components().filter_map(|translator| {
                matches!(cx.classes().get(translator), PartClass::Translator { .. })
                    .then(|| translated(cx, &fpga, translator))
                    .flatten()
            });
            // The free pins that the findings before have given away, by rail
            let mut taken: BTreeMap<NetId, usize> = BTreeMap::new();
            for shifted in translators.chain(divided(cx, &fpga)) {
                let free = fpga.free_at(shifted.far.net);
                let taken = taken.entry(shifted.far.net).or_default();
                if free.len() >= *taken + shifted.pins.len() {
                    *taken += shifted.pins.len();
                    out.push(finding(cx, &fpga, &shifted, &free));
                }
            }
        }
        out
    }
}

impl<'c> Fpga<'c> {
    fn new(cx: &Ctx, part: PartId, entry: &'c PartEntry) -> Fpga<'c> {
        let b = cx.board();
        let banks = entry
            .data
            .io_banks
            .iter()
            .filter_map(|data| {
                let supplies: BTreeSet<NetId> =
                    named_pins(cx.view(), part, std::slice::from_ref(&data.supply))
                        .into_iter()
                        .filter_map(|pin| b.pin(pin).net)
                        .collect();
                let rail = supplies.first().copied().filter(|_| supplies.len() == 1)?;
                let free = b
                    .part(part)
                    .pins
                    .iter()
                    .copied()
                    .filter(|pin| {
                        data.has_plain(&b.pin(*pin).name) && connected(cx, *pin).is_none()
                    })
                    .collect();
                Some(Bank {
                    data,
                    rail,
                    volts: cx.power_tree().volts(rail)?,
                    free,
                })
            })
            .collect();
        Fpga { part, entry, banks }
    }

    /// The bank of a pin without a further function
    fn bank_of(&self, cx: &Ctx, pin: PinId) -> Option<&Bank<'c>> {
        let name = &cx.board().pin(pin).name;
        self.banks.iter().find(|bank| bank.data.has_plain(name))
    }

    /// The free pins of the banks on a rail
    fn free_at(&self, rail: NetId) -> Vec<PinId> {
        self.banks
            .iter()
            .filter(|bank| bank.rail == rail)
            .flat_map(|bank| bank.free.iter().copied())
            .collect()
    }
}

/// Whether two voltages are two logic levels
fn apart(a: f64, b: f64) -> bool {
    (a - b).abs() > APART_MIN * a.abs().max(b.abs())
}

/// The lines of a translator when each channel in use joins a pin of the FPGA to the same rail at another voltage;
/// `None` when one does not, since the translator then stays
fn translated(cx: &Ctx, fpga: &Fpga, translator: PartId) -> Option<Shifted> {
    let mut pins = BTreeSet::new();
    let mut far: Option<Rail> = None;
    for edge in &cx.conduction().edges {
        if edge.part != translator || !matches!(edge.element, Element::PassGate | Element::Buffered)
        {
            continue;
        }
        let ends = [edge.pins.0, edge.pins.1];
        if ends.iter().any(|end| !in_use(cx, *end)) {
            continue;
        }
        let (pin, other) = match ends.map(|end| line_to(cx, fpga.part, end)) {
            [Some(pin), None] => (pin, ends[1]),
            [None, Some(pin)] => (pin, ends[0]),
            _ => return None,
        };
        let bank = fpga.bank_of(cx, pin)?;
        let other = rail(cx, other)?;
        if !apart(bank.volts, other.volts) || far.as_ref().is_some_and(|f| f.net != other.net) {
            return None;
        }
        pins.insert(pin);
        far = Some(other);
    }
    Some(Shifted {
        by: BTreeSet::from([translator]),
        pins,
        far: far?,
    })
}

/// Whether a translator's pin carries a line: on a net with another part, and not held at a rail or ground
fn in_use(cx: &Ctx, pin: PinId) -> bool {
    connected(cx, pin).is_some_and(|net| !cx.power().is_power_net(net))
}

/// The FPGA's pin at the other end of a translator's line, when no other part than passive ones is on it
fn line_to(cx: &Ctx, fpga: PartId, end: PinId) -> Option<PinId> {
    let b = cx.board();
    let ends: BTreeSet<PinId> = line_nets(cx, b.pin(end).net?)
        .into_iter()
        .flat_map(|net| net_pins(b, net))
        .filter(|pin| {
            let part = b.pin(*pin).part;
            *pin != end && cx.fitted(part) && !is_passive(cx.classes().get(part))
        })
        .collect();
    let one = ends.first().copied().filter(|_| ends.len() == 1)?;
    (b.pin(one).part == fpga).then_some(one)
}

/// The inputs of the FPGA that a divider brings down from one output at another rail, by that rail
fn divided(cx: &Ctx, fpga: &Fpga) -> Vec<Shifted> {
    let b = cx.board();
    let mut by_rail: BTreeMap<NetId, Shifted> = BTreeMap::new();
    for pin in b.part(fpga.part).pins.iter().copied() {
        let (Some(net), Some(bank)) = (connected(cx, pin), fpga.bank_of(cx, pin)) else {
            continue;
        };
        if cx.power().is_power_net(net) {
            continue;
        }
        let Some((far, by)) = divider(cx, pin, net) else {
            continue;
        };
        if far.volts <= bank.volts || !apart(bank.volts, far.volts) {
            continue;
        }
        let shifted = by_rail.entry(far.net).or_insert_with(|| Shifted {
            by: BTreeSet::new(),
            pins: BTreeSet::new(),
            far,
        });
        shifted.by.extend(by);
        shifted.pins.insert(pin);
    }
    by_rail.into_values().collect()
}

/// The rail of the one output that drives a pin's net through a resistor, with a second one to ground; and the two
fn divider(cx: &Ctx, pin: PinId, net: NetId) -> Option<(Rail, [PartId; 2])> {
    let b = cx.board();
    let network = Network::around(cx, net)?;
    if network.nets.len() != 2 || !network.pull_up_rails(cx).is_empty() {
        return None;
    }
    let drivers: Vec<PinId> = network
        .nets
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| {
            let part = b.pin(*p).part;
            *p != pin && cx.fitted(part) && !is_passive(cx.classes().get(part))
        })
        .collect();
    let [driver] = drivers[..] else {
        return None;
    };
    if b.pin(driver).net == Some(net) || logic_drive(cx, driver) != Some(Drive::PushPull) {
        return None;
    }
    let resistors: Vec<_> = cx
        .conduction()
        .edges_at(net)
        .filter(|edge| matches!(edge.element, Element::Resistor(_)))
        .collect();
    let [one, two] = resistors[..] else {
        return None;
    };
    let grounded = [one, two].map(|edge| cx.power().is_ground(edge.far(net)));
    (grounded[0] != grounded[1]).then_some(())?;
    Some((rail(cx, driver)?, [one.part, two.part]))
}

fn finding(cx: &Ctx, fpga: &Fpga, shifted: &Shifted, free: &[PinId]) -> Finding {
    let b = cx.board();
    let name = &b.part(fpga.part).designator;
    let who = designators(cx, shifted.by.iter().copied());
    let pins: Vec<PinId> = shifted.pins.iter().copied().collect();
    let (rail, count) = (rail_text(cx, shifted.far.net), pins.len());
    let banks: Vec<&Bank> = fpga
        .banks
        .iter()
        .filter(|bank| bank.rail == shifted.far.net && !bank.free.is_empty())
        .collect();
    let supplies: Vec<&str> = banks.iter().map(|bank| bank.data.supply.as_str()).collect();
    let lines = if count == 1 { "line" } else { "lines" };
    let brings = if shifted.by.len() == 1 {
        "brings"
    } else {
        "bring"
    };
    let mut f = cx
        .finding(&META)
        .parts(shifted.by.iter().copied())
        .related_parts([fpga.part])
        .related_pins(pins.iter().copied())
        .related_nets([shifted.far.net])
        .message(format!(
            "{who} {brings} {} to {rail}, but {name} has {} free {} on {} at that rail: the {lines} would need no shifting there",
            pin_list(cx, &pins),
            free.len(),
            if free.len() == 1 { "pin" } else { "pins" },
            crate::text::and_list(&supplies),
        ))
        .input("free pins", free.len().to_string());
    for bank in banks {
        f = f.fact(
            format!("{name} {}", bank.data.supply),
            &bank.data.doc,
            Provenance::PartDb {
                file: fpga.entry.file.clone(),
                entry: fpga.entry.entry.clone(),
            },
        );
    }
    f.fix(format!(
        "move the {lines} to free pins of a bank at {rail} and drop {who}, once the clock and register features of that bank are checked"
    ))
    .build()
}

inventory::submit!(Registered(&Lvl6));

#[cfg(test)]
mod tests {
    use super::Lvl6;
    use crate::testing::fingerprints;

    #[test]
    fn free_pins_on_a_bank_at_the_voltage() {
        // U2 brings two lines to 1.8 V beside free pins at 1.8 V, R1 and R2 divide a 3.3 V output for a 1.8 V bank
        // beside free pins at 3.3 V. Quiet: U4 has a second line from the MCU, U6 goes to a rail that no bank is on
        let found = fingerprints(&Lvl6, "lvl-6_free_bank");
        assert_eq!(
            found,
            ["LVL-6:part R1|part R2", "LVL-6:part U2"],
            "{found:?}"
        );
    }

    #[test]
    fn a_free_pin_serves_one_translator() {
        // U2 and U4 bring two lines each to 1.8 V, where two pins are free
        let found = fingerprints(&Lvl6, "lvl-6_shared_free_pins");
        assert_eq!(found, ["LVL-6:part U2"], "{found:?}");
    }
}
