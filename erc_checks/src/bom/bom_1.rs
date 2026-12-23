//! `BOM-1` Resistors (or capacitors) with values a step apart that could be one value

use crate::component::{case_code, default_var, stated, written};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::package::Package;
use erc_analysis::value::format_si;
use erc_model::{ESeries, PartClass, PartId, Unit, natural_cmp};
use std::collections::BTreeMap;

pub struct Bom1;

static META: CheckMeta = CheckMeta {
    id: "BOM-1",
    category: "BOM",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &[],
    params: &[],
};

/// What one part must be to stand in for another besides its value: polarized or not, and the case size (or
/// footprint), the ratings and the dielectric its fields state, each `None` when nothing states it. Values are
/// compared only between parts of one kind.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Kind {
    /// An electrolytic, tantalum, polymer or hybrid capacitor, which no ceramic one replaces
    polarized: bool,
    case: Option<String>,
    power: Option<String>,
    voltage: Option<String>,
    tolerance: Option<String>,
    dielectric: Option<String>,
}

impl Kind {
    /// The `Package` field (or the board's `DEFAULT_R_PACKAGE`), else the footprint's case size or name; the
    /// `Power` and `Voltage` fields (or the board defaults), else the ratings the value states; the `Tolerance`
    /// field, else the value's; a capacitor's `Dielectric` field (or the board default), else the value's
    fn of(cx: &Ctx, p: PartId) -> Kind {
        let reference = cx.board().part(p).designator.as_str();
        let pv = cx.values().get(p);
        let field = |name: &str| stated(cx, p, name, default_var(reference, name));
        let rating = |name: &str, unit: Unit| {
            field(name)
                .and_then(|s| written(&s.text, unit).map(|w| w.value))
                .or_else(|| pv.ratings.iter().find(|q| q.unit == unit).map(|q| q.value))
                .map(|v| format!("{v:.4e}"))
        };
        let tolerance = field("Tolerance")
            .and_then(|s| {
                s.text
                    .trim()
                    .trim_start_matches('±')
                    .trim_end_matches('%')
                    .trim()
                    .parse::<f64>()
                    .ok()
            })
            .or(pv.tolerance)
            .map(|t| format!("{t:.4e}"));
        Kind {
            polarized: matches!(
                cx.classes().get(p),
                PartClass::Capacitor { polarized: true }
            ),
            case: field("Package")
                .map(|s| case_code(&s.text))
                .or_else(|| Package::of(cx.board(), p).map(|k| k.short().to_owned())),
            power: rating("Power", Unit::Watt),
            voltage: rating("Voltage", Unit::Volt),
            tolerance,
            dielectric: field("Dielectric")
                .map(|s| s.text.to_uppercase())
                .or_else(|| pv.dielectric.clone()),
        }
    }
}

/// One value of a class on the board, with its parts
struct Used {
    value: f64,
    series: ESeries,
    parts: Vec<PartId>,
}

impl Check for Bom1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The distinct values of the fitted resistors and of the fitted capacitors of one [`Kind`] (polarized or not,
    /// case size and ratings); two values one step apart in the smallest series that has both (33 Ω and 39 Ω in E12,
    /// 4.7 kΩ and 5.1 kΩ in E24, 1 µF and 2.2 µF in E3) are a finding, with the parts of both. Parts of another kind
    /// could not share one part, so they are never paired.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        let values = cx.values();
        let mut by_class: BTreeMap<(&str, Unit, Kind), BTreeMap<String, Used>> = BTreeMap::new();
        for p in cx.view().fitted_components() {
            let class = classes.get(p);
            if !(class.is_resistor() || class.is_capacitor()) {
                continue;
            }
            let v = values.get(p);
            let (Some(q), Some(series)) = (v.quantity(), v.series) else {
                continue;
            };
            by_class
                .entry((class.name(), q.unit, Kind::of(cx, p)))
                .or_default()
                .entry(format!("{:.6e}", q.value))
                .or_insert_with(|| Used {
                    value: q.value,
                    series,
                    parts: Vec::new(),
                })
                .parts
                .push(p);
        }
        let mut out = Vec::new();
        for ((class, unit, kind), used) in by_class {
            let case = kind.case.map(|c| format!(" in {c}")).unwrap_or_default();
            let mut used: Vec<Used> = used.into_values().collect();
            used.sort_by(|a, c| a.value.total_cmp(&c.value));
            for (i, a) in used.iter().enumerate() {
                for c in &used[i + 1..] {
                    let series = a.series.max(c.series);
                    if series.steps(a.value, c.value) != Some(1) {
                        continue;
                    }
                    let list = |u: &Used| {
                        let mut names: Vec<&str> = u
                            .parts
                            .iter()
                            .map(|p| b.part(*p).designator.as_str())
                            .collect();
                        names.sort_by(|x, y| natural_cmp(x, y));
                        format!("{} ({})", format_si(u.value, unit), names.join(", "))
                    };
                    out.push(
                        cx.finding(&META)
                            .parts(a.parts.iter().chain(&c.parts).copied())
                            .message(format!(
                                "{class}s {} and {}{case} are one {} step apart: could they be one value?",
                                list(a),
                                list(c),
                                series.name()
                            ))
                            .fix("pick one value where the circuit allows (pull-ups, LED resistors, series terminations, bulk decoupling); leave dividers and filters alone")
                            .build(),
                    );
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Bom1));

#[cfg(test)]
mod tests {
    #[test]
    fn values_one_step_apart() {
        // R1 33R, R2 39R (E12), R3 4k7, R4 5k1 (E24), R5 10k, R6 15k is DNP; C1 1u, C2 2u2 (E3), C3 100n
        assert_eq!(
            crate::testing::fingerprints(&super::Bom1, "bom-1_values_a_step_apart"),
            [
                "BOM-1:part C1|part C2",
                "BOM-1:part R1|part R2",
                "BOM-1:part R3|part R4"
            ]
        );
    }

    #[test]
    fn only_parts_of_one_kind() {
        // R1 1k 0402 63mW, R2 1k2 0805 500mW: other case. R3 2k2 and R4 2k7, both 0402: other power. R5 10k with a
        // Package field and R6 12k by footprint, both 0402 63mW: paired. R7 33R 1 %, R8 39R 5 %: other tolerance.
        // C1 1u 6.3V, C2 2u2 25V: other voltage. C3 2u2 6.3V is polarized, C1 is not.
        assert_eq!(
            crate::testing::fingerprints(&super::Bom1, "bom-1_different_parts"),
            ["BOM-1:part R1|part R3", "BOM-1:part R5|part R6"]
        );
    }
}
