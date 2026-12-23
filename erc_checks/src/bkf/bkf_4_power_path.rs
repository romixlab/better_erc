//! The power-path MOSFET of `BKF-4` with source and drain swapped: its gate turns it off while an external supply is
//! there, and its body diode still takes that supply back into the battery or the second input

use crate::meta::CheckMeta;
use crate::pin::power_input::{InputKind, PowerInput, always_carries, power_inputs};
use crate::short::short_9::forward_biased;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_model::class::Channel;
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::BTreeMap;

const FIX: &str =
    "swap source and drain: the drain to the battery or input, the source to the load";

/// A MOSFET with source and drain swapped
pub(super) struct Reversed {
    pub part: PartId,
    /// The anode and the cathode net of its body diode
    pub nets: (NetId, NetId),
    pub finding: Finding,
}

/// The P-channel MOSFETs that an external supply turns off, with their body diodes from the rail of that supply to
/// another power input. Two rails of known voltage that the diode shorts are `SHORT-9`'s.
pub(super) fn reversed(cx: &Ctx, meta: &'static CheckMeta) -> Vec<Reversed> {
    let supplies: Vec<Supply> = power_inputs(cx)
        .into_iter()
        .filter(|input| input.kind != InputKind::Other)
        .map(|input| Supply {
            reached: cx.feeds().reach([input.port.net], &always_carries),
            input,
        })
        .collect();
    let mut out = Vec::new();
    for diode in &cx.conduction().edges {
        if diode.element != Element::BodyDiode
            || !is_p_channel(cx, diode.part)
            || forward_biased(cx, diode).is_some()
        {
            continue;
        }
        let Some(gate) = gate_of(cx, diode) else {
            continue;
        };
        let pair = supplies
            .iter()
            .filter(|from| from.reached.contains_key(&diode.a) && from.turns_off(cx, gate))
            .find_map(|from| {
                Some((
                    from,
                    supplies.iter().find(|to| from.enters(cx, to, diode.b))?,
                ))
            });
        if let Some((from, to)) = pair {
            out.push(Reversed {
                part: diode.part,
                nets: (diode.a, diode.b),
                finding: finding(cx, meta, diode, &from.input, &to.input),
            });
        }
    }
    out
}

/// A power input with the nets it always feeds
struct Supply {
    input: PowerInput,
    reached: BTreeMap<NetId, Vec<PartId>>,
}

impl Supply {
    /// Whether the supply is on the gate, straight or through one resistor
    fn turns_off(&self, cx: &Ctx, gate: NetId) -> bool {
        self.reached.contains_key(&gate)
            || cx.conduction().edges_at(gate).any(|edge| {
                matches!(edge.element, Element::Resistor(_))
                    && self.reached.contains_key(&edge.far(gate))
            })
    }

    /// Whether current into `net` gets to another input that this supply does not feed in any other way
    fn enters(&self, cx: &Ctx, other: &Supply, net: NetId) -> bool {
        let to = other.input.port.net;
        self.input.port.part != other.input.port.part
            && !self.reached.contains_key(&to)
            && cx.feeds().reach([net], &always_carries).contains_key(&to)
    }
}

fn is_p_channel(cx: &Ctx, part: PartId) -> bool {
    cx.classes().get(part)
        == PartClass::Mosfet {
            channel: Some(Channel::P),
        }
}

/// The gate net of the MOSFET a body diode belongs to
fn gate_of(cx: &Ctx, diode: &Edge) -> Option<NetId> {
    cx.conduction()
        .edges_at(diode.a)
        .find_map(|edge| match edge.element {
            Element::Transistor { control }
                if edge.part == diode.part && edge.far(diode.a) == diode.b =>
            {
                control
            }
            _ => None,
        })
}

fn finding(
    cx: &Ctx,
    meta: &'static CheckMeta,
    diode: &Edge,
    from: &PowerInput,
    to: &PowerInput,
) -> Finding {
    let b = cx.board();
    let q = &b.part(diode.part).designator;
    let port = |input: &PowerInput| {
        format!(
            "{} ({})",
            b.part(input.port.part).designator,
            b.net(input.port.net).name
        )
    };
    let way = format!("the body diode of {q}");
    let source = Provenance::Derived {
        rule: "the direction of the MOSFET".to_owned(),
    };
    cx.finding(meta)
        .nets([diode.a, diode.b])
        .part(diode.part)
        .related_parts([from.port.part, to.port.part])
        .related_nets([from.port.net, to.port.net])
        .message(format!(
            "{} turns {q} off, but still drives current from {} into {} through its body diode: source and drain are swapped",
            port(from),
            b.net(diode.a).name,
            port(to),
        ))
        .fact("path", way, source)
        .fix(FIX)
        .build()
}
