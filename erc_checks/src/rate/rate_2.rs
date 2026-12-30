//! `RATE-2` Resistor power above its rating

use super::{Stress, field_stress, judge_minimum, judge_rating};
use crate::component;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::PartClass;
use erc_analysis::value::format_si;
use erc_model::{PartId, Provenance, Unit};

pub struct Rate2;

static META: CheckMeta = CheckMeta {
    id: "RATE-2",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::PartsLock],
    overlaps: &[],
    params: &[],
};

/// How to fix a miss
const FIX: &str =
    "a larger package, a higher value where the function allows, or resistors sharing the power";

impl Check for Rate2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MPN of a fitted resistor whose dissipation is known (its `Pworking` field, else V²/R from its
    /// working voltage and value): rated power at least `derating.resistor_p` times the dissipation; a `Preq_min`
    /// field states the rating needed in its place
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for p in component::fitted_sorted(cx) {
            if cx.classes().get(p) != PartClass::Resistor {
                continue;
            }
            let stress = stress(cx, p);
            if let Some(f) = judge_minimum(
                cx,
                &META,
                p,
                "Preq_min",
                Unit::Watt,
                "power",
                stress.as_ref(),
                FIX,
            ) {
                out.extend(f);
                continue;
            }
            let Some(s) = stress else {
                continue;
            };
            out.extend(judge_rating(
                cx,
                &META,
                p,
                &s,
                "power",
                |_| Ok("resistor_p"),
                FIX,
            ));
        }
        out
    }
}

/// What the resistor dissipates: its `Pworking` field, else V²/R
fn stress(cx: &Ctx, p: PartId) -> Option<Stress> {
    field_stress(cx, p, "Pworking", Unit::Watt, "dissipated").or_else(|| from_voltage(cx, p))
}

/// Whether a resistor dissipates more than the parts snapshot rates one of its MPNs for: this check reports it then
pub(crate) fn is_overloaded(cx: &Ctx, p: PartId) -> bool {
    let rated = |watts: f64| {
        component::candidates(cx, p)
            .iter()
            .filter_map(|c| c.number("power"))
            .any(|rated| rated < watts)
    };
    stress(cx, p).is_some_and(|s| rated(s.value))
}

/// V²/R: the working voltage across the resistor and its value
fn from_voltage(cx: &Ctx, p: PartId) -> Option<Stress> {
    let w = component::working_voltage(cx, p)?;
    let pv = cx.values().get(p);
    let r = pv
        .value
        .filter(|r| *r > 0.0 && pv.unit == Some(Unit::Ohm))?;
    let reference = &cx.board().part(p).designator;
    let mut inputs = w.inputs;
    inputs.push((format!("{reference}.{}", pv.label()), r.to_string()));
    Some(Stress {
        value: w.volts * w.volts / r,
        unit: Unit::Watt,
        what: "dissipated",
        how: format!(
            "{}² / {} across {}",
            format_si(w.volts, Unit::Volt),
            format_si(r, Unit::Ohm),
            w.how
        ),
        source: if w.source.is_estimate() {
            w.source
        } else {
            Provenance::Derived {
                rule: "V²/R from the working voltage and the value".to_owned(),
            }
        },
        inputs,
        nets: w.nets,
    })
}

inventory::submit!(Registered(&Rate2));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_lock, with_project};

    #[test]
    fn shunts_and_filters_between_supplies() {
        // R4 from +5V to GND, R5 and R6 between two supplies are loads. Right: the 10 mΩ shunts R1 (both nets 5..28 V)
        // and R3, and R2, 33 Ω to the filtered net of the same supply
        let opts = crate::RunOptions {
            parts: with_lock("rate-2_supply_shunts").parts,
            ..with_project("rate-2_supply_shunts")
        };
        let found = fingerprints_with(&super::Rate2, "rate-2_supply_shunts", &opts);
        assert_eq!(
            found,
            [
                "RATE-2:item R4 Mpn1|part R4",
                "RATE-2:item R5 Mpn1|part R5",
                "RATE-2:item R6 Mpn1|part R6"
            ],
            "{found:?}"
        );
        // R2 has a rating of 25 V, less than 1.25 times the 23 V between the far ends of the two ranges
        let found = fingerprints_with(&crate::rate::rate_9::Rate9, "rate-2_supply_shunts", &opts);
        assert!(found.is_empty(), "{found:?}");
    }
}
