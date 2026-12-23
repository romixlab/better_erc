//! The shared `i2c.*` settings: the bus speed with the limits of its mode, and what the capacitance estimate of a bus
//! segment ([`erc_analysis::i2c_capacitance`]) assumes; and how the findings of `I2C-8` and `I2C-21` write the estimate

use crate::Ctx;
use crate::meta::{CheckMeta, Param};
use erc_analysis::i2c::BusIdx;
use erc_analysis::i2c_capacitance::{
    AssumedCapacitance, CapacitanceInputs, LineCapacitance, SegmentCapacitance,
};
use erc_model::{PartId, Provenance};
use std::collections::BTreeSet;

pub(super) const BUS_SPEED: Param = Param {
    name: "i2c.bus_speed",
    default: 0.0,
    unit: "",
    doc: "SCL frequency of the buses in Hz, which sets the longest rise time (1000 ns at 100k, 300 ns at 400k, 120 ns at 1M) and the most capacitance on a line (400 pF, 550 pF at 1M)",
    choices: &["100k", "400k", "1M"],
};

pub(super) const PIN_CAPACITANCE: Param = Param {
    name: "i2c.pin_capacitance",
    default: 10.0,
    unit: "pF",
    doc: "assumed capacitance of an IC or transistor pin on an SCL or SDA line",
    choices: &[],
};

pub(super) const TRACE_CAPACITANCE: Param = Param {
    name: "i2c.trace_capacitance",
    default: 1.5,
    unit: "pF/cm",
    doc: "assumed capacitance of the routed trace, counted when the board file is there",
    choices: &[],
};

pub(super) const CABLE_CAPACITANCE: Param = Param {
    name: "i2c.cable_capacitance",
    default: 0.0,
    unit: "pF",
    doc: "capacitance of the cable, and of what is behind it, on each line of a bus that reaches a connector",
    choices: &[],
};

/// A bus mode of UM10204, tables 10 and 11
pub(super) struct Mode {
    pub speed: &'static str,
    /// The longest rise time in seconds
    pub rise_max: f64,
    /// The most capacitance on a line in farads
    pub capacitance_max: f64,
    /// The current in amperes that every device can sink at [`LOW_MAX`]
    pub sink: f64,
}

/// The highest low level in volts that an output has at the sink current of its mode (UM10204, table 10)
pub(super) const LOW_MAX: f64 = 0.4;

/// The mode [`BUS_SPEED`] needs, which the check `meta` declares
pub(super) fn mode(cx: &Ctx, meta: &CheckMeta) -> Mode {
    let (speed, rise_max, capacitance_max, sink) = match cx.choice(meta, BUS_SPEED.name) {
        "1M" => ("1 MHz", 120e-9, 550e-12, 20e-3),
        "400k" => ("400 kHz", 300e-9, 400e-12, 3e-3),
        _ => ("100 kHz", 1000e-9, 400e-12, 3e-3),
    };
    Mode {
        speed,
        rise_max,
        capacitance_max,
        sink,
    }
}

/// A direct segment with the estimate of its lines
pub(super) struct Side<'a> {
    pub segment: &'a BTreeSet<BusIdx>,
    pub capacitance: SegmentCapacitance,
}

/// The direct segments that pass transistors join, whose capacitance adds up while a line is low; most often one
/// segment alone
pub(super) struct Network<'a> {
    pub sides: Vec<Side<'a>>,
    /// The transistors or translator ICs between the sides
    pub through: BTreeSet<PartId>,
}

impl Network<'_> {
    /// The buses of all sides
    pub fn buses(&self) -> BTreeSet<BusIdx> {
        self.sides
            .iter()
            .flat_map(|s| s.segment.iter().copied())
            .collect()
    }

    /// The lines of all sides together
    pub fn capacitance(&self) -> Option<SegmentCapacitance> {
        self.sides
            .iter()
            .map(|s| s.capacitance.clone())
            .reduce(SegmentCapacitance::joined)
    }
}

/// Every direct segment once, with the segments that pass transistors join to it
pub(super) fn networks<'a>(cx: &'a Ctx, meta: &CheckMeta) -> Vec<Network<'a>> {
    let segments = &cx.i2c().direct_segments;
    inputs(cx)
        .pass_networks()
        .into_iter()
        .map(|n| Network {
            sides: n
                .segments
                .iter()
                .map(|i| Side {
                    segment: &segments[*i],
                    capacitance: estimate(cx, meta, &segments[*i]),
                })
                .collect(),
            through: n.through,
        })
        .collect()
}

/// Both lines of the direct segment `segment`, by the capacitance settings above, which the check `meta` declares
pub(super) fn estimate(
    cx: &Ctx,
    meta: &CheckMeta,
    segment: &BTreeSet<BusIdx>,
) -> SegmentCapacitance {
    let assumed = AssumedCapacitance {
        pin: cx.param(meta, PIN_CAPACITANCE.name) * 1e-12,
        // pF/cm to F/m
        trace: cx.param(meta, TRACE_CAPACITANCE.name) * 1e-10,
        cable: cx.param(meta, CABLE_CAPACITANCE.name) * 1e-12,
    };
    inputs(cx).segment(segment, assumed)
}

fn inputs<'a>(cx: &'a Ctx) -> CapacitanceInputs<'a> {
    CapacitanceInputs {
        view: cx.view(),
        classes: cx.classes(),
        values: cx.values(),
        power: cx.power(),
        i2c: cx.i2c(),
    }
}

/// `135 pF`: whole picofarads, as an estimate deserves
pub(super) fn picofarads(farads: f64) -> String {
    format!("{:.0} pF", farads * 1e12)
}

/// `50 pF: 5 pins 50 pF, no trace length (no layout)`: a line's capacitance and what it is made of
pub(super) fn breakdown(cx: &Ctx, line: &LineCapacitance) -> String {
    let mut terms = vec![format!(
        "{} pin{} {}",
        line.pin_count,
        if line.pin_count == 1 { "" } else { "s" },
        picofarads(line.pins)
    )];
    if !line.capacitors.is_empty() {
        terms.push(format!(
            "{} {}",
            crate::text::designators(cx, line.capacitors.iter().copied()),
            picofarads(line.lumped)
        ));
    }
    if line.cable > 0.0 {
        terms.push(format!("cable {}", picofarads(line.cable)));
    }
    terms.push(match line.trace_length {
        Some(metres) => format!("{:.0} mm of trace {}", metres * 1e3, picofarads(line.trace)),
        None => "no trace length (no layout)".to_owned(),
    });
    format!("{}: {}", picofarads(line.total()), terms.join(", "))
}

/// The source of an estimated capacitance, which makes a finding resting on it an estimate
pub(super) fn assumed() -> Provenance {
    Provenance::Assumed {
        rule: "typical pin, trace and cable capacitance".to_owned(),
    }
}
