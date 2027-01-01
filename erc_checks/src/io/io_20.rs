//! `IO-20` Bus-hold input against a weak pull

use super::io_17::{Pulled, together};
use super::{net_pulls, outside_pins};
use crate::meta::*;
use crate::pin_data::pin_data;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::{NetId, PinId, Provenance, Unit};

pub struct Io20;

static META: CheckMeta = CheckMeta {
    id: "IO-20",
    category: "IO",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// An input with a bus-hold circuit
struct Held {
    pin: PinId,
    /// Its supply voltage
    volts: f64,
    /// The current that certainly changes its level
    amps: f64,
    source: Provenance,
}

fn held(cx: &Ctx, pin: PinId) -> Option<Held> {
    let (data, source) = pin_data(cx, pin, |d| !d.bus_hold.is_empty())?;
    let supply = cx.pins().get(pin)?.supply.as_ref()?.value;
    let volts = cx.power_tree().volts(supply)?;
    let row = data.bus_hold.iter().find(|row| row.supply >= volts)?;
    Some(Held {
        pin,
        volts,
        amps: row.amps,
        source,
    })
}

/// Whether the line may be left open: it leaves the board, or all that drives it can let go
fn may_be_open(cx: &Ctx, net: NetId, holds: &[Held]) -> bool {
    let b = cx.board();
    let drives: Vec<Drive> = net_pins(b, net)
        .filter(|pin| cx.fitted(b.pin(*pin).part) && holds.iter().all(|h| h.pin != *pin))
        .filter_map(|pin| cx.pins().drive(pin))
        .filter(|drive| *drive != Drive::Input)
        .collect();
    !drives.contains(&Drive::PushPull)
        && (!drives.is_empty() || !outside_pins(cx, net).is_empty())
}

impl Check for Io20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pulls on nets with bus-hold inputs: the most that the pull can carry, with the whole voltage across it,
    /// against the current that changes the level of all these inputs together. Nets pulled both ways are IO-16's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for net in (0..b.nets.len()).map(NetId::from_index) {
            if cx.power().is_power_net(net) {
                continue;
            }
            let pins: Vec<PinId> = net_pins(b, net)
                .filter(|pin| cx.fitted(b.pin(*pin).part))
                .collect();
            let holds: Vec<Held> = pins.iter().filter_map(|pin| held(cx, *pin)).collect();
            if holds.is_empty() || !may_be_open(cx, net, &holds) {
                continue;
            }
            let pulls = net_pulls(cx, net);
            if !pulls.switched.is_empty() {
                continue;
            }
            let supply = holds.iter().map(|h| h.volts).fold(0.0, f64::max);
            let pulled = match (pulls.up.is_empty(), pulls.down.is_empty()) {
                (false, true) => together(cx, &pulls.up).map(|p| (p.volts, p)),
                (true, false) => together(cx, &pulls.down).map(|p| (supply, p)),
                _ => None,
            };
            let Some((volts, pull)) = pulled else {
                continue;
            };
            let needed: f64 = holds.iter().map(|h| h.amps).sum();
            if volts / pull.ohms < needed {
                out.push(finding(cx, net, &holds, &pull, volts, needed));
            }
        }
        out
    }
}

fn finding(
    cx: &Ctx,
    net: NetId,
    holds: &[Held],
    pull: &Pulled,
    volts: f64,
    needed: f64,
) -> Finding {
    let b = cx.board();
    let pins: Vec<PinId> = holds.iter().map(|h| h.pin).collect();
    let amps = |a: f64| format_si(a, Unit::Ampere);
    let mut f = cx
        .finding(&META)
        .net(net)
        .parts(pull.parts.iter().copied())
        .pins(pins.iter().copied())
        .related_nets([pull.to])
        .related_pins(outside_pins(cx, net))
        .message(format!(
            "{} ({}) moves {} with {} at most, and the bus-hold circuit of {} may take {} to let go of its level: once open, the line keeps its last level",
            designators(cx, pull.parts.iter().copied()),
            format_si(pull.ohms, Unit::Ohm),
            b.net(net).name,
            amps(volts / pull.ohms),
            pin_list(cx, &pins),
            amps(needed),
        ))
        .input("ohms", pull.ohms)
        .input("volts", volts)
        .input("needed", needed);
    for hold in holds {
        f = f.fact(
            format!("{} bus-hold overdrive", b.pin_name(hold.pin)),
            amps(hold.amps),
            hold.source.clone(),
        );
    }
    // The circuit takes the most near its threshold, with about half the voltage left across the pull
    f.fix(format!(
        "the type without bus-hold (LVC in place of LVCH), or a pull of at most {}, which still moves the line at half the voltage",
        format_si(volts / 2.0 / needed, Unit::Ohm)
    ))
    .build()
}

inventory::submit!(Registered(&Io20));

#[cfg(test)]
mod tests {
    #[test]
    fn pulls_against_bus_hold() {
        // U1 is an LVCH type on 3.3 V. Too weak: R1 (10 kΩ up) and R2 (47 kΩ down) on lines from J1. Right: R3 (2.2 kΩ
        // down), the line without a pull, R4 on a line that the output of U2 always drives, and R5 at U3, an LVC type
        // without bus-hold
        let found = crate::testing::fingerprints(&super::Io20, "io-20_bus_hold");
        assert_eq!(
            found,
            [
                "IO-20:net /CABLE1|part R1|pin U1.47",
                "IO-20:net /CABLE2|part R2|pin U1.46",
            ],
            "{found:?}"
        );
    }
}
