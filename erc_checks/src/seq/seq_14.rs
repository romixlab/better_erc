//! `SEQ-14` Supply ramp outside what the part allows

use super::seq_7::{Supply, describe, joined, supplies};
use crate::component::SAME_REL;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_analysis::power_states::Control;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::supply::caps_to_ground;
use erc_model::part_data::{Figure, PartData, PinData};
use erc_model::{NetId, PartId, Provenance};
use std::collections::BTreeSet;

pub struct Seq14;

static META: CheckMeta = CheckMeta {
    id: "SEQ-14",
    category: "SEQ",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The part of its output voltage that a switch passes in the rise time its datasheet gives, from 10 % to 90 %
const MEASURED_SHARE: f64 = 0.8;

impl Check for Seq14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each supply of a part that the part data gives a slowest or fastest rise for, on a rail whose converter or load
    /// switch raises it faster or slower; one finding per part and rail
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let Some(entry) = cx.part_data().get(part) else {
                continue;
            };
            let mut seen: BTreeSet<NetId> = BTreeSet::new();
            for limit in &entry.data.supply_ramp {
                for supply in supplies(cx, part, &limit.pins) {
                    if let Some(f) = judge(cx, part, &limit.rate, &supply)
                        && seen.insert(supply.net)
                    {
                        out.push(f);
                    }
                }
            }
        }
        out
    }
}

/// How fast a rail rises
struct Rise {
    /// The part that raises it
    maker: PartId,
    /// The capacitors that set the time
    capacitors: Vec<PartId>,
    /// Volts per second, the slowest and the fastest
    slow: f64,
    fast: f64,
    /// What the datasheet says of it
    text: String,
    source: Provenance,
}

fn judge(cx: &Ctx, part: PartId, limit: &Figure, supply: &Supply) -> Option<Finding> {
    let rise = rise(cx, supply)?;
    let over = limit.max.filter(|max| rise.slow > max * (1.0 + SAME_REL));
    let under = limit.min.filter(|min| rise.fast < min * (1.0 - SAME_REL));
    let (is_fast, bound, found) = match (over, under) {
        (Some(max), _) => (true, max, rise.slow),
        (None, Some(min)) => (false, min, rise.fast),
        (None, None) => return None,
    };
    let b = cx.board();
    let (how, most, fix) = if is_fast {
        (
            "rises at",
            "at most",
            "a longer soft start, a capacitor that slows the load switch, or a switch with a slower edge",
        )
    } else {
        (
            "rises at only",
            "at least",
            "a shorter soft start: a smaller capacitor at the soft-start pin",
        )
    };
    let who = &b.part(part).designator;
    let maker = &b.part(rise.maker).designator;
    let mut by = maker.clone();
    if !rise.capacitors.is_empty() {
        let caps = designators(cx, rise.capacitors.iter().copied());
        by = format!("{maker} with {caps}");
    }
    Some(
        cx.finding(&META)
            .part(part)
            .net(supply.net)
            .related_pins(supply.pins.iter().copied())
            .related_parts([rise.maker])
            .related_parts(rise.capacitors.iter().copied())
            .message(format!(
                "{} {how} {} behind {by}, and {who} allows {most} {}",
                describe(cx, supply),
                slope(found),
                slope(bound)
            ))
            .fact(
                format!("{who} supply ramp"),
                format!("{most} {}", slope(bound)),
                Provenance::Datasheet {
                    doc: limit.doc.clone(),
                },
            )
            .fact(format!("{maker} output ramp"), rise.text, rise.source)
            .input("rise", slope(found))
            .input("limit", slope(bound))
            .fix(fix)
            .build(),
    )
}

/// The rise of a rail by what the part data says of its converter or load switch. `None` when that says nothing, when
/// other parts act on the soft-start pin, or when the rail rises with the supply in front.
fn rise(cx: &Ctx, supply: &Supply) -> Option<Rise> {
    let nets = joined(cx, supply.net);
    let tree = cx.power_tree();
    let mut makers = nets.iter().filter_map(|net| tree.made_by(*net));
    let (maker, None) = (makers.next()?, makers.next()) else {
        return None;
    };
    let entry = cx.part_data().get(maker.part)?;
    let volts = nets.iter().find_map(|net| tree.volts(*net))?;
    let rise = if maker.kind == ConverterKind::LoadSwitch {
        switched(cx, maker, &entry.data)?
    } else {
        started(cx, maker.part, &entry.data, volts)?
    };
    (rise.slow.is_finite() && rise.fast.is_finite() && rise.slow > 0.0).then_some(rise)
}

/// The edge of a load switch that something turns on while its input is up
fn switched(cx: &Ctx, switch: &Converter, data: &PartData) -> Option<Rise> {
    let ramp = data.output_ramp.as_ref()?;
    let feeds = &cx.power_states().feeds;
    let mut own = feeds.iter().filter(|f| f.part == switch.part).peekable();
    own.peek()?;
    if !own.all(|f| matches!(f.control.value, Control::Driven { .. })) {
        return None;
    }
    let capacitors = at_pin(cx, switch.part, &ramp.pin)?;
    let farads = farads(cx, &capacitors)?;
    let rate = MEASURED_SHARE / (ramp.open + ramp.per_farad * farads);
    Some(Rise {
        maker: switch.part,
        capacitors,
        slow: rate,
        fast: rate,
        text: format!("{}, typical", slope(rate)),
        source: Provenance::Datasheet {
            doc: ramp.doc.clone(),
        },
    })
}

/// The soft start of a converter: the time its datasheet gives, or the one its capacitor sets
fn started(cx: &Ctx, part: PartId, data: &PartData, volts: f64) -> Option<Rise> {
    if let Some(time) = data.figures.get("soft_start_time") {
        let long = time.max.or(time.typ)?;
        let short = time.min.or(time.typ)?;
        return Some(Rise {
            maker: part,
            capacitors: Vec::new(),
            slow: volts / long,
            fast: volts / short,
            text: millis(short, long),
            source: Provenance::Datasheet {
                doc: time.doc.clone(),
            },
        });
    }
    data.pins
        .iter()
        .find_map(|pin| charged(cx, part, pin, volts))
}

/// The time in which a soft-start pin charges its capacitor to the voltage that ends the ramp
fn charged(cx: &Ctx, part: PartId, pin: &PinData, volts: f64) -> Option<Rise> {
    let end = pin.ramp_end?;
    let current = pin.source_current.as_ref()?;
    let weak = current.min.or(current.typ)?;
    let strong = current.max.or(current.typ)?;
    let capacitors = at_pin(cx, part, pin.names.first()?)?;
    let farads = farads(cx, &capacitors).filter(|farads| *farads > 0.0)?;
    let (long, short) = (farads * end / weak, farads * end / strong);
    Some(Rise {
        maker: part,
        capacitors,
        slow: volts / long,
        fast: volts / short,
        text: millis(short, long),
        source: Provenance::Datasheet {
            doc: current.doc.clone(),
        },
    })
}

/// The capacitors to ground on a pin, none when it is open. `None` when anything else is on it, or the symbol has not
/// exactly one such pin.
fn at_pin(cx: &Ctx, part: PartId, name: &str) -> Option<Vec<PartId>> {
    let b = cx.board();
    let [pin] = named_pins(cx.view(), part, &[name.to_owned()])[..] else {
        return None;
    };
    let Some(net) = b.pin(pin).net else {
        return Some(Vec::new());
    };
    let capacitors = caps_to_ground(cx.view(), cx.classes(), cx.power(), net);
    let only = net_pins(b, net).map(|p| b.pin(p).part).all(|other| {
        other == part || !cx.fitted(other) || capacitors.contains(&other)
    });
    only.then_some(capacitors)
}

/// The sum of capacitors in parallel; `None` when a value does not read
fn farads(cx: &Ctx, capacitors: &[PartId]) -> Option<f64> {
    capacitors
        .iter()
        .map(|part| cx.values().get(*part).value)
        .sum()
}

/// `27.6 V/ms`
fn slope(volts_per_second: f64) -> String {
    let per_milli = volts_per_second / 1e3;
    let digits = if per_milli >= 10.0 { 1 } else { 3 };
    format!("{per_milli:.digits$} V/ms")
}

/// `in 3.20 ms to 4.10 ms`
fn millis(short: f64, long: f64) -> String {
    if short < long {
        format!("in {:.2} ms to {:.2} ms", short * 1e3, long * 1e3)
    } else {
        format!("in {:.2} ms", long * 1e3)
    }
}

inventory::submit!(Registered(&Seq14));

#[cfg(test)]
mod tests {
    use super::{millis, slope};

    #[test]
    fn ramps_outside_the_limits() {
        // U2 switches the rail of U1 with nothing at its CT pin; the soft start of U5 takes 5 ms with 10 nF, too slow
        // for U6. Right: U4 behind a switch with 1 nF at CT, U8 whose converter has 1 nF, U10 behind a switch that is
        // always on
        let found = crate::testing::fingerprints(&super::Seq14, "seq-14_supply_ramps");
        assert_eq!(
            found,
            [
                "SEQ-14:net +1V8_A|part U1",
                "SEQ-14:net +3V3_C|part U6",
            ],
            "{found:?}"
        );
    }

    /// Only a load switch is judged by the power states; the soft start of a converter needs none
    #[test]
    fn runs_without_a_source_of_power() {
        assert!(!super::META.needs.contains(&crate::meta::Need::PowerStates));
    }

    #[test]
    fn texts_of_ramps() {
        assert_eq!(slope(27_586.0), "27.6 V/ms");
        assert_eq!(slope(660.0), "0.660 V/ms");
        assert_eq!(millis(0.0046, 0.0054), "in 4.60 ms to 5.40 ms");
        assert_eq!(millis(0.001, 0.001), "in 1.00 ms");
    }
}
