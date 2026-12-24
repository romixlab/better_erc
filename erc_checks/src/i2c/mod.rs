//! `I2C` - I2C, on the buses of [`erc_analysis::i2c`]

mod i2c_1;
mod i2c_10;
mod i2c_11;
mod i2c_12;
mod i2c_13;
mod i2c_14;
mod i2c_15;
mod i2c_16;
mod i2c_17;
mod i2c_18;
mod i2c_19;
mod i2c_2;
mod i2c_20;
mod i2c_21;
mod i2c_22;
mod i2c_3;
mod i2c_4;
mod i2c_5;
mod i2c_6;
mod i2c_7;
mod i2c_8;
mod i2c_9;
mod i2c_address;
mod i2c_capacitance;
pub(crate) mod i2c_controllers;
pub(crate) mod offbus_devices;

use crate::Ctx;
use crate::meta::Param;
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::{BusIdx, I2cBus};
use erc_analysis::value::{PartValue, format_si, value_as};
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartId, Unit};
use std::collections::BTreeSet;

/// The largest pull-up inside a part that counts for a bus ([`held_inside`])
pub(crate) const MAX_INTERNAL_PULL_UP: Param = Param {
    name: "max_internal_pull_up",
    default: 10_000.0,
    unit: "ohm",
    doc: "a pull-up inside a translator, buffer or device counts for its segment up to this resistance",
    choices: &[],
};

/// Whether a part other than a controller pulls `line` up inside (a DDC translator does, for both its sides), by a
/// pull whose resistance is not stated or at most `max` ohms. A controller's internal pull-ups are too weak for a bus.
fn pulled_up_inside(cx: &Ctx, line: NetId, max: f64) -> bool {
    let b = cx.board();
    net_pins(b, line)
        .filter(|p| !cx.classes().get(b.pin(*p).part).is_programmable())
        .filter_map(|p| cx.pins().get(p)?.pull.as_ref())
        .filter(|pull| pull.value.side == PullSide::Up)
        .any(|pull| {
            let ohms = pull.value.ohms.as_ref().and_then(|f| f.max.or(f.typ));
            ohms.is_none_or(|v| v <= max)
        })
}

/// Whether both lines of a segment are pulled up inside parts on it
fn held_inside(cx: &Ctx, segment: &BTreeSet<BusIdx>, max: f64) -> bool {
    segment.iter().any(|i| {
        lines(&cx.i2c().buses[*i])
            .iter()
            .all(|line| pulled_up_inside(cx, *line, max))
    })
}

/// A resistor's value in the variant checked
fn ohms(cx: &Ctx, part: PartId) -> PartValue {
    value_as(cx.board(), part, cx.variant, Unit::Ohm)
}

/// `4.7 kΩ`, or the text as written when it does not read as a resistance
fn shown(v: &PartValue) -> String {
    v.value
        .map_or_else(|| format!("`{}`", v.text), |r| format_si(r, Unit::Ohm))
}

/// `/I2C1_3V3 and /I2C_U7`: the bus names of a segment
fn names(cx: &Ctx, segment: &BTreeSet<BusIdx>) -> String {
    let i2c = cx.i2c();
    let names: Vec<&str> = segment
        .iter()
        .map(|i| i2c.buses[*i].name.as_str())
        .collect();
    names.join(" and ")
}

/// The line nets of a bus
fn lines(bus: &I2cBus) -> [NetId; 2] {
    [bus.scl, bus.sda]
}
