//! `DBG-20` Bus peripherals not reset by an MCU-only reset

use crate::boot::boot_pins::{Level, level};
use crate::i2c::i2c_controllers::controllers;
use crate::meta::*;
use crate::mux::mux_pins::reached;
use crate::ser::spi_lines::{SpiSlave, spi_slaves};
use crate::text::{and_list, designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::{BusIdx, Node};
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Dbg20;

static META: CheckMeta = CheckMeta {
    id: "DBG-20",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The part data figure for how long SCL may stay low before the part gives up the transfer
const TIMEOUT: &str = "i2c_timeout";

/// Most series parts between a reset pin and what drives it
const SERIES_MAX: usize = 2;

/// A device that an interrupted transfer can leave stuck
struct Stuck {
    part: PartId,
    supplies: BTreeSet<NetId>,
    source: Provenance,
}

impl Check for Dbg20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The I2C buses with an MCU, SoC or FPGA: the devices whose part data gives an address and no clock timeout, with
    /// no reset, enable or shutdown pin that anything drives, on supplies that nothing on the board switches. One
    /// finding per bus. As candidates, the SPI devices of the same kind whose chip select is always low.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.i2c()
            .direct_segments
            .iter()
            .filter_map(|segment| judge(cx, segment))
            .chain(
                spi_slaves(cx)
                    .iter()
                    .filter_map(|slave| always_selected(cx, slave)),
            )
            .collect()
    }
}

fn judge(cx: &Ctx, segment: &BTreeSet<BusIdx>) -> Option<Finding> {
    let b = cx.board();
    let controllers = controllers(cx, segment);
    if controllers.is_empty() {
        return None;
    }
    let buses = || segment.iter().map(|i| &cx.i2c().buses[*i]);
    let devices: BTreeSet<PartId> = buses()
        .flat_map(|bus| &bus.nodes)
        .filter_map(|node| match node {
            Node::Device(part) if !controllers.contains(part) => Some(*part),
            _ => None,
        })
        .collect();
    let stuck: Vec<Stuck> = devices
        .into_iter()
        .filter_map(|part| stuck(cx, part))
        .collect();
    if stuck.is_empty() {
        return None;
    }
    let supplies: BTreeSet<NetId> = stuck.iter().flat_map(|s| &s.supplies).copied().collect();
    let rails: Vec<&str> = supplies.iter().map(|n| b.net(*n).name.as_str()).collect();
    let names: Vec<&str> = buses().map(|bus| bus.name.as_str()).collect();
    let (has, is) = if stuck.len() == 1 {
        ("has", "its supply")
    } else {
        ("have", "their supply")
    };
    let mut f = cx
        .finding(&META)
        .nets(buses().flat_map(|bus| [bus.scl, bus.sda]))
        .parts(stuck.iter().map(|s| s.part))
        .related_parts(controllers.iter().copied())
        .related_nets(supplies.iter().copied())
        .message(format!(
            "{} on I2C bus {} {has} no reset or enable that the board drives, and nothing switches {is} ({}): when a reset of {} cuts a transfer off, a device that holds SDA low stays that way",
            designators(cx, stuck.iter().map(|s| s.part)),
            and_list(&names),
            and_list(&rails),
            designators(cx, controllers.iter().copied()),
        ))
        .fix("reset pins on a GPIO, or a load switch for the peripherals; at the least SCL on a pin that firmware can toggle by hand, to clock the device free");
    for s in stuck {
        let name = &b.part(s.part).designator;
        f = f
            .fact(
                format!("{name} clock timeout"),
                "none in its part data",
                s.source,
            )
            .input("device", name);
    }
    Some(f.build())
}

/// An SPI device whose chip select is on ground for good, with a clock from an MCU, SoC or FPGA. Only the chip select
/// tells such a device where a word begins. Whether it has another way, a pause of the clock for one, is not known here.
fn always_selected(cx: &Ctx, slave: &SpiSlave) -> Option<Finding> {
    let b = cx.board();
    let ([select], [clock]) = (&slave.selects[..], &slave.clocks[..]) else {
        return None;
    };
    let held = level(cx, connected(cx, *select)?);
    if held.share() != Some(0.0) || held.others(cx, *select).any(|p| may_drive(cx, p)) {
        return None;
    }
    let hosts: BTreeSet<PinId> = reached(cx, connected(cx, *clock)?, Mode::Dc, SERIES_MAX)
        .into_iter()
        .flat_map(|net| net_pins(b, net))
        .filter(|p| {
            let part = b.pin(*p).part;
            cx.fitted(part) && cx.classes().get(part).is_programmable()
        })
        .collect();
    if hosts.is_empty() {
        return None;
    }
    let supplies = freed_by_power_alone(cx, slave.part)?;
    let rails: Vec<&str> = supplies.iter().map(|n| b.net(*n).name.as_str()).collect();
    let ties = Level::strongest(&held.down).map(|tie| tie.parts.clone());
    Some(
        cx.finding(&META)
            .pin(*select)
            .related_parts(ties.into_iter().flatten())
            .related_pins(hosts.iter().copied())
            .related_nets(supplies.iter().copied())
            .candidate()
            .message(format!(
                "{} is always low, so the chip select never marks the start of a word: when a reset of {} cuts a transfer off, {} counts on from the wrong bit, with no reset that the board drives and nothing that switches its supply ({})",
                pin_list(cx, &[*select]),
                designators(cx, hosts.iter().map(|p| b.pin(*p).part).collect::<BTreeSet<_>>()),
                b.part(slave.part).designator,
                and_list(&rails),
            ))
            .fix("the chip select on a GPIO, unless the datasheet of the device gives another way to start over, such as a pause of the clock")
            .build(),
    )
}

/// The device, when nothing but a power cycle of the board can free it
fn stuck(cx: &Ctx, part: PartId) -> Option<Stuck> {
    let entry = cx.part_data().get(part)?;
    if entry.data.i2c.is_none() || entry.data.figures.contains_key(TIMEOUT) {
        return None;
    }
    let supplies = freed_by_power_alone(cx, part)?;
    Some(Stuck {
        part,
        supplies,
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

/// The supplies of a part that nothing on the board resets: nothing drives a reset, enable or shutdown pin of it, and
/// nothing switches a supply. `None` for any other part.
fn freed_by_power_alone(cx: &Ctx, part: PartId) -> Option<BTreeSet<NetId>> {
    let b = cx.board();
    let escape = |u: PinUse| u.is_enable() || matches!(u, PinUse::Reset { .. });
    if cx
        .pins()
        .of_part(cx.view(), part, escape)
        .any(|pin| driven(cx, pin))
    {
        return None;
    }
    let supplies: BTreeSet<NetId> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Supply)
        .filter_map(|pin| b.pin(pin).net)
        .collect();
    (!supplies.is_empty() && supplies.iter().all(|net| never_switched(cx, *net)))
        .then_some(supplies)
}

/// Whether a pin of another part may set the net of `pin`: anything but resistors, capacitors, diodes and test points
pub(crate) fn driven(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let Some(net) = b.pin(pin).net else {
        return false;
    };
    let own = b.pin(pin).part;
    reached(cx, net, Mode::Dc, SERIES_MAX)
        .into_iter()
        .flat_map(|n| net_pins(b, n))
        .any(|p| b.pin(p).part != own && may_drive(cx, p))
}

/// Whether a pin is that of a fitted part other than a resistor, a capacitor, a diode or a test point
fn may_drive(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    cx.fitted(part)
        && !(class.is_resistor()
            || class.is_capacitor()
            || matches!(class, PartClass::Diode { .. } | PartClass::TestPoint))
}

/// Whether a supply comes from a known source and no pin on the board takes it off. A switch that a person operates
/// takes the whole board off as a rule.
pub(crate) fn never_switched(cx: &Ctx, net: NetId) -> bool {
    let states = cx.power_states();
    let by_hand = |driver: PinId| cx.classes().get(cx.board().pin(driver).part).is_switch();
    states.has_origin(net)
        && states.feeds.iter().all(|f| f.to != net || !f.is_unclear())
        && states.switches(net).iter().all(|f| {
            let drivers = f.drivers();
            !drivers.is_empty() && drivers.into_iter().all(by_hand)
        })
}

inventory::submit!(Registered(&Dbg20));

#[cfg(test)]
mod tests {
    #[test]
    fn devices_that_stay_stuck() {
        // U2 has no reset pin, U3 one with only a resistor and a capacitor on it. Right: U4 (reset from U1), U5 (a
        // clock timeout), U6 (its supply switched by U1), U8 (no part data)
        let found = crate::testing::fingerprints(&super::Dbg20, "dbg-20_stuck_bus");
        assert_eq!(
            found,
            ["DBG-20:net /SCL_A|net /SDA_A|part U2|part U3"],
            "{found:?}"
        );
    }

    #[test]
    fn spi_devices_that_are_always_selected() {
        // CS of U2 on ground, that of U3 pulled down by R1. Right: U4 selected by U1, U5 with a reset from U1, U6 with
        // a jumper header on its chip select
        let schematic = "dbg-20_spi_always_selected";
        let found = crate::testing::fingerprints(&super::Dbg20, schematic);
        assert_eq!(found, ["DBG-20:pin U2.5", "DBG-20:pin U3.5"], "{found:?}");
        let opts = crate::testing::with_project(schematic);
        let report = crate::testing::report_with(&super::Dbg20, schematic, &opts);
        assert!(report.findings.is_empty(), "candidates only");
    }
}
