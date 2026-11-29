//! Pull resistors: the fitted resistors from a net to a rail (pull-ups) and to a ground (pull-downs), on the net
//! itself or behind one series part much smaller than the pull. What the IO and CLK checks ask of every input,
//! button, gate and reset net.

use crate::access::series_neighbours;
use crate::class::PartClasses;
use crate::graph::net_pins;
use crate::power::Power;
use crate::value::Values;
use erc_model::{NetId, PartId, View};

/// The largest series part, as a fraction of the pull behind it, through which the pull still holds the net: a
/// 1 kΩ series resistor in front of a 10 kΩ pull-up or larger passes it. Driven against the pull, the far side
/// then stays within a sixth of the rail of the driven level.
pub const SERIES_FRACTION_MAX: f64 = 0.2;

/// A fitted two-pin resistor from a net to a rail or a ground, with the rail or ground at its far end
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pull {
    pub part: PartId,
    pub to: NetId,
    /// The series resistor, ferrite, net tie or jumper between the net and the pull; `None` for a pull on the
    /// net itself
    pub via: Option<PartId>,
}

impl Pull {
    /// The resistance from the net to the rail or ground: the pull's value plus the series part's (0 Ω for a
    /// ferrite, net tie or jumper); `None` when a value does not read
    pub fn ohms(&self, classes: &PartClasses, values: &Values) -> Option<f64> {
        let own = values.get(self.part).value?;
        match self.via {
            None => Some(own),
            Some(s) => series_ohms(classes, values, s).map(|v| own + v),
        }
    }

    /// The pull resistor and the series part in front of it, if any
    pub fn parts(&self) -> impl Iterator<Item = PartId> {
        std::iter::once(self.part).chain(self.via)
    }
}

/// The pulls on one net
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pulls {
    /// To a rail
    pub up: Vec<Pull>,
    /// To a ground
    pub down: Vec<Pull>,
}

impl Pulls {
    pub fn is_empty(&self) -> bool {
        self.up.is_empty() && self.down.is_empty()
    }

    /// The pull resistors and the series parts in front of them
    pub fn parts(&self) -> impl Iterator<Item = PartId> + '_ {
        self.up.iter().chain(&self.down).flat_map(Pull::parts)
    }
}

/// The fitted two-pin resistors from `net` to a rail or a ground, and those one series part away when the series
/// part is at most [`SERIES_FRACTION_MAX`] of the pull. A 0 Ω resistor ties the net to the rail, it does not pull
/// it, and is left out.
pub fn pulls(
    view: View,
    classes: &PartClasses,
    values: &Values,
    power: &Power,
    net: NetId,
) -> Pulls {
    let mut out = direct(view, classes, values, power, net);
    for (series, far) in series_neighbours(view, classes, power, net) {
        let Some(s) = series_ohms(classes, values, series) else {
            continue;
        };
        let behind = direct(view, classes, values, power, far);
        let holds = |p: &Pull| {
            values
                .get(p.part)
                .value
                .is_some_and(|v| s <= SERIES_FRACTION_MAX * v)
        };
        let through = |p: &Pull| Pull {
            via: Some(series),
            ..*p
        };
        out.up
            .extend(behind.up.iter().filter(|p| holds(p)).map(through));
        out.down
            .extend(behind.down.iter().filter(|p| holds(p)).map(through));
    }
    out.up.sort();
    out.up.dedup();
    out.down.sort();
    out.down.dedup();
    out
}

/// The resistance of a series part: a resistor's value, 0 Ω for a ferrite, net tie or jumper
fn series_ohms(classes: &PartClasses, values: &Values, part: PartId) -> Option<f64> {
    if classes.get(part).is_dc_tie() {
        Some(0.0)
    } else {
        values.get(part).value
    }
}

/// The pulls on `net` itself
fn direct(view: View, classes: &PartClasses, values: &Values, power: &Power, net: NetId) -> Pulls {
    let b = view.board;
    let mut out = Pulls::default();
    for pin in net_pins(b, net) {
        let r = b.pin(pin).part;
        if !view.fitted(r)
            || !classes.get(r).is_resistor()
            || b.part(r).pins.len() != 2
            || values.get(r).value == Some(0.0)
        {
            continue;
        }
        let far = b
            .part(r)
            .pins
            .iter()
            .filter(|p| **p != pin)
            .find_map(|p| b.pin(*p).net);
        let pull = |to| Pull {
            part: r,
            to,
            via: None,
        };
        match far {
            Some(to) if to != net && power.is_rail(to) => out.up.push(pull(to)),
            Some(to) if to != net && power.is_ground(to) => out.down.push(pull(to)),
            _ => {}
        }
    }
    out
}
