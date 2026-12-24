//! `SHORT-11` Two push-pull outputs on one net

use super::described;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Short11;

static META: CheckMeta = CheckMeta {
    id: "SHORT-11",
    category: "SHORT",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Variant],
    overlaps: &[],
    params: &[],
};

impl Check for Short11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Nets with two or more pins of fitted parts typed `output` (push-pull: not tri-state, open collector or
    /// open emitter); a series resistor puts them on two nets, so it breaks the count by itself.
    /// Outputs that take turns ([`take_turns`]) share the net on purpose.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for i in 0..b.nets.len() {
            let net = NetId::from_index(i);
            let mut seen = BTreeSet::new();
            let outputs: Vec<PinId> = net_pins(b, net)
                .filter(|q| {
                    let pin = b.pin(*q);
                    cx.fitted(pin.part)
                        && pin.etype.get() == Some(&EcadPinType::Output)
                        && seen.insert((pin.part, pin.number.clone()))
                })
                .collect();
            if outputs.len() < 2 || take_turns(cx, &outputs) {
                continue;
            }
            let names: Vec<String> = outputs
                .iter()
                .map(|q| format!("{} ({})", b.pin_name(*q), b.pin(*q).name))
                .collect();
            let mut f = cx.finding(&META).net(net);
            for q in &outputs {
                f = f.pin(*q).part(b.pin(*q).part);
            }
            out.push(
                f.message(format!(
                    "{}: push-pull outputs {} drive one net",
                    b.net(net).name,
                    names.join(", ")
                ))
                .fix("make one open-drain or tri-state, combine through a gate, or separate them with a series resistor; an assembly option is DNP")
                .build(),
            );
        }
        out
    }
}

/// An input that turns a part's outputs off
struct Release {
    /// The net of the pin, with the nets behind a series resistor
    nets: BTreeSet<NetId>,
    active_low: bool,
}

/// Whether at most one of the outputs drives at a time: each part has an output enable or chip select that
/// something switches, and no two parts are turned on by the same level of the same net. Whether firmware or a
/// decoder keeps to one at a time is not on the drawing. Pins whose use nothing tells release no output, so the check
/// does not ask for `Need::PinRoles`. Without a known rail or ground an enable tied active does not show, so no
/// outputs take turns then.
fn take_turns(cx: &Ctx, outputs: &[PinId]) -> bool {
    if cx.power().rails.is_empty() && cx.power().grounds.is_empty() {
        return false;
    }
    let releases: Vec<Vec<Release>> = outputs.iter().map(|q| releases(cx, *q)).collect();
    releases.iter().enumerate().all(|(i, of_one)| {
        !of_one.is_empty()
            && releases[i + 1..].iter().flatten().all(|other| {
                of_one.iter().all(|one| {
                    one.active_low != other.active_low || one.nets.is_disjoint(&other.nets)
                })
            })
    })
}

/// The inputs that release `output`: the output enables of its part, else its chip select when the output is the
/// data line of a serial bus and the part is none of a chain ([`CHAINED`]). Empty when one of
/// them is tied off, so that the output drives all the time.
fn releases(cx: &Ctx, output: PinId) -> Vec<Release> {
    let b = cx.board();
    let pin = b.pin(output);
    // The output for the next part of a chain has no tri-state stage: QH' and Q7S of a shift register
    let name = pin.name.to_uppercase();
    if name.ends_with(['\'', '*']) || name == "Q7S" {
        return Vec::new();
    }
    let of_use = |level: &dyn Fn(PinUse) -> Option<bool>| -> Vec<(PinId, bool)> {
        b.part(pin.part)
            .pins
            .iter()
            .filter_map(|q| Some((*q, level(cx.pins().what(*q)?)?)))
            .collect()
    };
    let mut inputs = of_use(&|what| match what {
        PinUse::OutputEnable { active_low } => Some(active_low),
        _ => None,
    });
    if inputs.is_empty() && serial_data_out(&name) && !chained(cx, pin.part) {
        inputs = of_use(&|what| match what {
            PinUse::ChipSelect { active_low } => Some(active_low),
            _ => None,
        });
    }
    inputs
        .into_iter()
        .map(|(input, active_low)| {
            let nets = switched_by(cx, input)?;
            Some(Release { nets, active_low })
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// What a part is called whose data output feeds the next part of a chain and drives with its chip select inactive:
/// display and LED drivers, shift registers. The DOUT of a MAX7221 "is never high-impedance" (MAX7219/MAX7221
/// datasheet, pin description).
const CHAINED: &[&str] = &[
    "display driver",
    "led driver",
    "led display",
    "shift register",
    "daisy",
    "cascade",
    "cascading",
    "max7219",
    "max7221",
];

fn chained(cx: &Ctx, part: PartId) -> bool {
    let text = described(cx, part);
    CHAINED.iter().any(|word| text.contains(word))
}

/// A pin name of the data output of an SPI target, which its chip select releases
fn serial_data_out(name: &str) -> bool {
    name.split('/').any(|n| {
        matches!(
            n.trim(),
            "MISO" | "SDO" | "SO" | "DO" | "DOUT" | "CIPO" | "POCI"
        )
    })
}

/// The nets that switch an input: its own and those behind a series resistor. `None` for an input tied to a supply
/// or ground, straight or by nothing but a resistor.
fn switched_by(cx: &Ctx, input: PinId) -> Option<BTreeSet<NetId>> {
    let b = cx.board();
    let net = b.pin(input).net?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let mut nets = BTreeSet::from([net]);
    let mut switched = false;
    for q in net_pins(b, net).filter(|q| *q != input) {
        let part = b.pin(q).part;
        if !cx.fitted(part) {
            continue;
        }
        if cx.classes().get(part).is_resistor() {
            let far = far_net(cx, part, net).filter(|n| !cx.power().is_power_net(*n));
            switched |= far.is_some();
            nets.extend(far);
        } else if !super::two_terminal(cx.classes().get(part))
            && cx.classes().get(part) != PartClass::TestPoint
        {
            switched |= cx.pins().what(q) != cx.pins().what(input);
        }
    }
    switched.then_some(nets)
}

/// The net on the other side of a two-pin part
fn far_net(cx: &Ctx, part: PartId, net: NetId) -> Option<NetId> {
    let b = cx.board();
    let [a, c] = b.part(part).pins[..] else {
        return None;
    };
    [a, c]
        .into_iter()
        .filter_map(|q| b.pin(q).net)
        .find(|n| *n != net)
}

inventory::submit!(Registered(&Short11));

#[cfg(test)]
mod tests {
    #[test]
    fn output_conflict() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short11, "short-11_output_conflict"),
            ["SHORT-11:net /REF_CLK|part U1|part X1|pin U1.1|pin X1.3"]
        );
    }

    #[test]
    fn outputs_that_take_turns() {
        // U4 and U5 share one chip select, U6's output enable is tied active, U11 is a display driver whose DOUT its
        // chip select does not release. Right: U2 and U3 on /MISO, each with
        // its own chip select (U3's behind R1), and U7 and U8 on /BUS_Y, each with its own output enable
        assert_eq!(
            crate::testing::fingerprints(&super::Short11, "short-11_released_outputs"),
            [
                "SHORT-11:net /BUS_Z|part U6|part U9|pin U6.4|pin U9.4",
                "SHORT-11:net /MISO_2|part U4|part U5|pin U4.4|pin U5.4",
                "SHORT-11:net /MISO_3|part U10|part U11|pin U10.4|pin U11.4",
            ]
        );
    }

    #[test]
    fn a_design_without_rails() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short11, "short-11_no_rails"),
            ["SHORT-11:net /BUS|part U1|part U2|pin U1.2|pin U2.2"]
        );
    }
}
