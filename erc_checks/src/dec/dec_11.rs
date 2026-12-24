//! `DEC-11` Parallel ceramic capacitors a decade apart

use super::{caps, designators};
use crate::meta::*;
use crate::rail::fed_from_outside;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Unit};

pub struct Dec11;

static META: CheckMeta = CheckMeta {
    id: "DEC-11",
    category: "DEC",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Values,
        Need::PinRoles,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_ratio",
        default: 10.0,
        unit: "",
        doc: "neighbouring capacitor values on a rail this many times apart or more are a gap",
        choices: &[],
    }],
};

impl Check for Dec11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per rail, the values of the fitted ceramic (non-polarized) capacitors to ground sorted; each gap of
    /// `max_ratio` or more between two neighbouring values. The rails with a gap between the same two values are one
    /// finding: one habit of the design. The net of a supply a chip makes itself, with no other source on it, is
    /// left out: the chip's datasheet states the capacitors.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ratio = cx.param(&META, "max_ratio");
        let mut gaps: Vec<Gap> = Vec::new();
        for net in cx.power().rails.keys() {
            if made_inside(cx, *net) {
                continue;
            }
            for pair in values_on(cx, *net).windows(2) {
                let [(lo, small), (hi, large)] = pair else {
                    continue;
                };
                if hi / lo < ratio {
                    continue;
                }
                let at = Rail {
                    net: *net,
                    small: small.clone(),
                    large: large.clone(),
                };
                match gaps
                    .iter_mut()
                    .find(|g| same_value(g.lo, *lo) && same_value(g.hi, *hi))
                {
                    Some(gap) => gap.rails.push(at),
                    None => gaps.push(Gap {
                        lo: *lo,
                        hi: *hi,
                        rails: vec![at],
                    }),
                }
            }
        }
        gaps.iter().map(|gap| finding(cx, gap, ratio)).collect()
    }
}

/// Two neighbouring capacitor values too far apart, with the rails that have them
struct Gap {
    lo: f64,
    hi: f64,
    rails: Vec<Rail>,
}

/// A rail and its capacitors of the two values
struct Rail {
    net: NetId,
    small: Vec<PartId>,
    large: Vec<PartId>,
}

fn same_value(a: f64, b: f64) -> bool {
    ((a - b) / b).abs() < 1e-9
}

/// Whether a fitted chip alone makes the supply on a net (`VCAP`, `VDDCR`)
fn made_inside(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net)
        .any(|p| cx.fitted(b.pin(p).part) && cx.pins().what(p) == Some(PinUse::InternalSupply))
        && !fed_from_outside(cx, net)
}

/// The values of the fitted ceramic capacitors from a net to ground, ascending, each with its capacitors
fn values_on(cx: &Ctx, net: NetId) -> Vec<(f64, Vec<PartId>)> {
    let mut values: Vec<(f64, Vec<PartId>)> = Vec::new();
    for c in caps(cx, net) {
        if cx.classes().get(c) != (PartClass::Capacitor { polarized: false }) {
            continue;
        }
        let Some(v) = cx.values().get(c).value.filter(|v| *v > 0.0) else {
            continue;
        };
        match values.iter_mut().find(|(x, _)| same_value(*x, v)) {
            Some((_, parts)) => parts.push(c),
            None => values.push((v, vec![c])),
        }
    }
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    values
}

fn finding(cx: &Ctx, gap: &Gap, ratio: f64) -> Finding {
    let b = cx.board();
    let (lo, hi) = (
        format_si(gap.lo, Unit::Farad),
        format_si(gap.hi, Unit::Farad),
    );
    let times = gap.hi / gap.lo;
    let message = match &gap.rails[..] {
        [r] => format!(
            "{}: {lo} ({}) next to {hi} ({}), {times:.0}× apart with no value in between: an anti-resonance peak",
            b.net(r.net).name,
            designators(cx, r.small.clone()),
            designators(cx, r.large.clone()),
        ),
        rails => {
            let names: Vec<&str> = rails.iter().map(|r| b.net(r.net).name.as_str()).collect();
            format!(
                "{} rails have {lo} next to {hi}, {times:.0}× apart with no value in between: an anti-resonance peak on {}",
                rails.len(),
                names.join(", "),
            )
        }
    };
    cx.finding(&META)
        .nets(gap.rails.iter().map(|r| r.net))
        .parts(
            gap.rails
                .iter()
                .flat_map(|r| r.small.iter().chain(&r.large).copied()),
        )
        .message(message)
        .fact("max_ratio", ratio, cx.param_source(&META, "max_ratio"))
        .fix("several of one value, or a graded set (10 µF, 2.2 µF, 470 nF, 100 nF); for fast rails a PDN target and a simulation")
        .build()
}

inventory::submit!(Registered(&Dec11));

#[cfg(test)]
mod tests {
    #[test]
    fn decade_gaps() {
        let found = crate::testing::fingerprints(&super::Dec11, "dec-11_decade_apart");
        assert_eq!(
            found,
            [
                "DEC-11:net +1V2_CORE|part C1|part C2",
                "DEC-11:net +1V2_CORE|part C2|part C3"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn internal_supply_fed_from_outside() {
        // The +5V rail also feeds the VCC pin of U2 and is judged; the VCC that U3 makes itself is not
        let found = crate::testing::fingerprints(&super::Dec11, "dec-11_external_vcc");
        assert_eq!(found, ["DEC-11:net +5V|part C1|part C2"], "{found:?}");
    }

    #[test]
    fn one_habit_on_several_rails() {
        // Two rails with 10 nF next to 10 µF are one finding; the core supply U3 makes itself is quiet
        let found = crate::testing::fingerprints(&super::Dec11, "dec-11_one_habit");
        assert_eq!(
            found,
            [
                "DEC-11:net +1V0|net +1V2|part C1|part C2|part C3|part C4",
                "DEC-11:net +1V8|part C7|part C8",
            ],
            "{found:?}"
        );
    }
}
