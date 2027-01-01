//! Differential inputs without a bias behind coupling capacitors: for `HS-16`

use crate::meta::{CheckMeta, Severity};
use crate::rate::rate_11_supply::database;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::{PartEntry, UnbiasedInputs};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Subject};
use std::collections::BTreeSet;

/// The inputs that the part data lists as without a bias of their own, both lines of a pair behind capacitors, with
/// nothing on the input's side of them that sets a DC level
pub(super) fn findings(cx: &Ctx, meta: &'static CheckMeta) -> Vec<Finding> {
    let mut out = Vec::new();
    for (part, entry) in &cx.part_data().entries {
        let Some(inputs) = &entry.data.unbiased_inputs else {
            continue;
        };
        if !cx.fitted(*part) {
            continue;
        }
        let floating: Vec<([PinId; 2], BTreeSet<PartId>)> = inputs
            .pairs
            .iter()
            .filter_map(|names| {
                let pair = [pin(cx, *part, &names[0])?, pin(cx, *part, &names[1])?];
                Some((pair, coupling(cx, pair)?))
            })
            .collect();
        if !floating.is_empty() {
            out.push(finding(cx, meta, (*part, entry, inputs), &floating));
        }
    }
    out
}

/// The one pin of a part with this name
fn pin(cx: &Ctx, part: PartId, name: &String) -> Option<PinId> {
    let pins = named_pins(cx.view(), part, std::slice::from_ref(name));
    let mut pins = pins.into_iter();
    let first = pins.next()?;
    pins.next().is_none().then_some(first)
}

/// The capacitors that couple the two lines of a pair, when no line has a DC level
fn coupling(cx: &Ctx, pair: [PinId; 2]) -> Option<BTreeSet<PartId>> {
    let mut all = BTreeSet::new();
    for input in pair {
        let capacitors = floating_line(cx, input, pair)?;
        if capacitors.is_empty() {
            return None;
        }
        all.extend(capacitors);
    }
    Some(all)
}

/// The capacitors from the DC part of an input's line to other signal nets. `None` when something there may set the
/// level: a rail or ground over a resistor, a pin of another part, or a part whose effect is not known.
fn floating_line(cx: &Ctx, input: PinId, pair: [PinId; 2]) -> Option<BTreeSet<PartId>> {
    let b = cx.board();
    let mut open = vec![connected(cx, input)?];
    let mut nets = BTreeSet::new();
    let mut capacitors = BTreeSet::new();
    while let Some(net) = open.pop() {
        if cx.power().is_power_net(net) {
            return None;
        }
        if !nets.insert(net) {
            continue;
        }
        let sets_level = |pin: PinId| {
            let part = b.pin(pin).part;
            !pair.contains(&pin) && cx.fitted(part) && !is_passive(cx.classes().get(part))
        };
        if net_pins(b, net).any(sets_level) {
            return None;
        }
        for edge in cx.conduction().edges_at(net) {
            let far: NetId = edge.far(net);
            match edge.element {
                Element::Resistor(_) | Element::Ferrite | Element::Short | Element::Inductor => {
                    open.push(far);
                }
                Element::Capacitor(_) if !cx.power().is_power_net(far) => {
                    capacitors.insert(edge.part);
                }
                Element::Capacitor(_) | Element::Clamp => {}
                _ => return None,
            }
        }
    }
    Some(capacitors)
}

/// Whether the edges of a part of this class tell all it does to a net
fn is_passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_dc_tie()
        || matches!(class, PartClass::Inductor | PartClass::TestPoint)
}

fn finding(
    cx: &Ctx,
    meta: &'static CheckMeta,
    (part, entry, inputs): (PartId, &PartEntry, &UnbiasedInputs),
    floating: &[([PinId; 2], BTreeSet<PartId>)],
) -> Finding {
    let pins: Vec<PinId> = floating.iter().flat_map(|(pair, _)| *pair).collect();
    let capacitors: BTreeSet<PartId> = floating
        .iter()
        .flat_map(|(_, parts)| parts.iter().copied())
        .collect();
    let from = match &inputs.reference {
        Some(reference) => format!("from {reference}"),
        None => "to the input voltage that the datasheet gives".to_owned(),
    };
    let mut f = cx.finding(meta);
    for pin in &pins {
        // `IO-1` says of each line that nothing drives it
        if let Some(net) = connected(cx, *pin) {
            f = f.covers([
                Subject::Net(cx.board_id, net),
                Subject::Pin(cx.board_id, *pin),
            ]);
        }
    }
    f.severity(Severity::Error)
        .part(part)
        .pins(pins.iter().copied())
        .related_parts(capacitors.iter().copied())
        .message(format!(
            "the inputs {} are behind coupling capacitors ({}) and have no bias of their own, and nothing sets their \
             DC level",
            pin_list(cx, &pins),
            designators(cx, capacitors.iter().copied())
        ))
        .fact("inputs without a bias", "yes", database(entry))
        .fact(
            "bias",
            inputs.reference.as_deref().unwrap_or("external"),
            Provenance::Datasheet {
                doc: inputs.doc.clone(),
            },
        )
        .fix(format!(
            "on the input's side of the capacitors 50 Ω on each line {from}, or the bias network of the datasheet; or \
             connect the lines without capacitors if the levels fit"
        ))
        .build()
}
