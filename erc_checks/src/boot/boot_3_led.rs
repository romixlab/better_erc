//! The voltage of a boot pin with an LED on it while no firmware runs, for `BOOT-3`

use super::boot_pins::{Level, Tie};
use crate::Ctx;
use crate::drv::drv_18::led_colour;
use crate::drv::drv_gate::volts;
use erc_analysis::conduction::{Edge, Element};
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::BTreeSet;

/// Most parts in the chain from the pin through the LED to a rail or ground
const PARTS_MAX: usize = 4;

/// The setting of `BOOT-3` for an LED whose colour is all that is known of it
const FORWARD: &str = "led_forward";

/// A boot pin whose level an LED shifts
pub(super) struct Lit {
    pub led: PartId,
    pub resistors: Vec<PartId>,
    /// The rail or ground at the other end
    pub to: NetId,
    /// What the pin stands at, volts
    pub volts: f64,
    /// The pin's supply, volts
    pub supply: f64,
    pub forward: f64,
    pub forward_source: Provenance,
}

/// A chain from a boot pin through one LED
struct Chain {
    led: Edge,
    resistors: Vec<PartId>,
    ohms: f64,
    to: NetId,
}

/// The voltage of `pin` with an LED that conducts from a rail into it (`high`), or from it to ground, against the
/// resistors to the other side and the pull inside the part. `None` without such an LED, and where a voltage or a value
/// is not known. At the current of a pull an LED drops less than in use, so the true voltage is even further from the
/// pin's right level. `param` gives a setting of the check with its source.
pub(super) fn lit(
    cx: &Ctx,
    pin: PinId,
    held: &Level,
    high: bool,
    param: impl Fn(&str) -> (f64, Provenance),
) -> Option<Lit> {
    let chain = chain(cx, pin, high)?;
    let model = cx.pins().get(pin)?;
    let supply = volts(cx, model.supply.as_ref()?.value)?.nominal;
    let (against, wrong_side, inside) = if high {
        (&held.down, &held.up, PullSide::Down)
    } else {
        (&held.up, &held.down, PullSide::Up)
    };
    if !wrong_side.is_empty() || shares_a_part(against, &chain) {
        return None;
    }
    let mut siemens: f64 = 0.0;
    for tie in against {
        let ohms = tie.ohms.filter(|ohms| *ohms > 0.0)?;
        siemens += 1.0 / ohms;
    }
    if let Some(pull) = model.pull.as_ref().filter(|pull| pull.value.side == inside) {
        let ohms = pull.value.ohms.as_ref()?;
        siemens += 1.0 / ohms.min.or(ohms.typ).or(ohms.max)?;
    }
    if siemens <= 0.0 {
        return None;
    }
    let (forward, forward_source) = forward(cx, &chain.led, param)?;
    let from = if high {
        volts(cx, chain.to)?.nominal
    } else {
        supply
    };
    let left = from - forward;
    if left <= 0.0 {
        return None;
    }
    // The pull and the LED's resistor divide what the LED leaves
    let pull = 1.0 / siemens;
    let volts = if high {
        left * pull / (pull + chain.ohms)
    } else {
        forward + left * chain.ohms / (pull + chain.ohms)
    };
    Some(Lit {
        led: chain.led.part,
        resistors: chain.resistors,
        to: chain.to,
        volts,
        supply,
        forward,
        forward_source,
    })
}

/// Whether a resistor to the other side is part of the chain, so that the two do not simply divide
fn shares_a_part(ties: &[Tie], chain: &Chain) -> bool {
    ties.iter()
        .flat_map(|tie| &tie.parts)
        .any(|part| chain.resistors.contains(part))
}

/// The only chain of resistors and one LED from the pin to a rail (`high`) or to ground; `None` for several
fn chain(cx: &Ctx, pin: PinId, high: bool) -> Option<Chain> {
    let mut found = Vec::new();
    let start = Path {
        at: cx.board().pin(pin).net?,
        led: None,
        resistors: Vec::new(),
        ohms: 0.0,
        seen: BTreeSet::new(),
    };
    follow(cx, start, high, &mut found);
    let chain = found.pop()?;
    found.is_empty().then_some(chain)
}

/// A way from the pin, as far as it was followed
#[derive(Clone)]
struct Path {
    at: NetId,
    led: Option<Edge>,
    resistors: Vec<PartId>,
    ohms: f64,
    seen: BTreeSet<NetId>,
}

fn follow(cx: &Ctx, mut path: Path, high: bool, found: &mut Vec<Chain>) {
    let power = cx.power();
    if power.is_power_net(path.at) {
        let wanted = if high {
            power.is_rail(path.at)
        } else {
            power.is_ground(path.at)
        };
        if let Some(led) = path.led.filter(|_| wanted) {
            found.push(Chain {
                led,
                resistors: path.resistors,
                ohms: path.ohms,
                to: path.at,
            });
        }
        return;
    }
    let parts = path.resistors.len() + usize::from(path.led.is_some());
    if !path.seen.insert(path.at) || parts >= PARTS_MAX {
        return;
    }
    for edge in cx.conduction().edges_at(path.at) {
        let mut next = path.clone();
        next.at = edge.far(path.at);
        match edge.element {
            Element::Resistor(Some(ohms)) => {
                next.resistors.push(edge.part);
                next.ohms += ohms;
            }
            // Current flows from the edge's `a` to its `b`: into the pin from a rail, out of it to ground
            Element::Diode
                if path.led.is_none()
                    && cx.classes().get(edge.part).is_led()
                    && path.at == if high { edge.b } else { edge.a } =>
            {
                next.led = Some(*edge);
            }
            _ => continue,
        }
        follow(cx, next, high, found);
    }
}

/// The LED's forward voltage by its part data, else the setting for the colours whose voltage is low and well known
fn forward(
    cx: &Ctx,
    led: &Edge,
    param: impl Fn(&str) -> (f64, Provenance),
) -> Option<(f64, Provenance)> {
    if let Some(entry) = cx.part_data().get(led.part)
        && let Some(figure) = entry.data.figures.get("forward_voltage")
        && let Some(volts) = figure.typ.or(figure.max)
    {
        let source = Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        };
        return Some((volts, source));
    }
    let (colour, group) = led_colour(cx, led)?;
    if group != "red_forward" {
        return None;
    }
    let (volts, source) = param(FORWARD);
    let source = match source {
        Provenance::Derived { .. } => Provenance::Assumed {
            rule: format!("forward voltage by colour ({colour}), BOOT-3 default"),
        },
        stated => stated,
    };
    Some((volts, source))
}
