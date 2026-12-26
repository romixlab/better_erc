//! `BOM-10` Value that does not parse or is not a standard one

use super::order_codes;
use super::written_value::{is_expression, is_name, is_not_fitted};
use crate::meta::*;
use crate::placeholder::placeholder;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::PartClass;
use erc_analysis::value::format_si;
use erc_model::{ESeries, PartId, Unit, ValueWarning};
use std::collections::BTreeMap;

pub struct Bom10;

static META: CheckMeta = CheckMeta {
    id: "BOM-10",
    category: "BOM",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &[],
    params: &[
        Param {
            name: "max_shunt",
            default: 1.0,
            unit: "ohm",
            doc: "a resistor below this value is a current shunt, sold in round values (5 mΩ) too: it is held to no E-series",
            choices: &[],
        },
        Param {
            name: "min_high_ohm",
            default: 50e6,
            unit: "ohm",
            doc: "a resistor from this value on is a high-ohm part, sold in round values (250 MΩ, 5 GΩ) too: one digit, or 2.5, before the zeros is right",
            choices: &[],
        },
    ],
};

/// Whether a value is 1 to 9 or 2.5 times a power of ten: the values that high-ohm resistors are sold in beside those
/// of the E-series (`50M`, `250M`, `5G`)
fn is_round(value: f64) -> bool {
    let text = format!("{value:.6e}");
    let mantissa = text.split('e').next().unwrap_or_default();
    let digits = mantissa.trim_end_matches('0').trim_end_matches('.');
    digits.len() == 1 || digits == "2.5"
}

/// What is odd about a value's notation
fn describe(w: &ValueWarning, class: &str) -> String {
    match w {
        ValueWarning::Trailing(t) => format!("text after the value (`{t}`)"),
        ValueWarning::UnitMismatch { written, .. } => {
            format!("written in {} on a {class}", written.name())
        }
        ValueWarning::DecimalComma => "a decimal comma".into(),
        ValueWarning::Spacing => "more than one space before the multiplier".into(),
        ValueWarning::LowercaseR => "a small `r` for ohms".into(),
        ValueWarning::RedundantR => "`R` after a multiplier".into(),
        ValueWarning::SeparateUnit => "the unit apart from its value".into(),
    }
}

/// `a resistance` for a resistor
fn quantity_name(unit: Unit) -> &'static str {
    match unit {
        Unit::Ohm => "a resistance",
        Unit::Farad => "a capacitance",
        Unit::Henry => "an inductance",
        Unit::Volt => "a voltage",
        Unit::Ampere => "a current",
        Unit::Hertz => "a frequency",
        Unit::Watt => "a power",
    }
}

/// What is wrong with a value
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Odd {
    /// Its text or the number it reads as
    Written(String),
    /// Nothing: a KiCad expression, whose value is not known here
    Expression,
}

impl Bom10 {
    /// What is odd about a part's value. An empty value is `BOM-9`'s, a placeholder `BOM-5`'s, `DNP` `DRAW-23`'s. A
    /// value that is the part's order code, or a name for a value that its order codes give, is right as it is.
    fn odd(cx: &Ctx, part: PartId) -> Option<Odd> {
        let v = cx.values().get(part);
        let unit = v.expected?;
        let text = v.text.trim();
        if text.is_empty() || placeholder(text) || is_not_fitted(text) {
            return None;
        }
        let class = cx.classes().get(part);
        let Some(value) = v.value else {
            if is_expression(text) {
                return Some(Odd::Expression);
            }
            let codes = order_codes(cx.view(), part);
            let by_code = codes.iter().any(|mpn| text.eq_ignore_ascii_case(mpn))
                || (is_name(text) && !codes.is_empty());
            return (!by_code)
                .then(|| Odd::Written(format!("does not read as {}", quantity_name(unit))));
        };
        let mut odd: Vec<String> = v
            .warnings
            .iter()
            .map(|w| describe(w, class.name()))
            .collect();
        let shunt = class.is_resistor() && value < cx.param(&META, "max_shunt");
        let high_ohm =
            class.is_resistor() && value >= cx.param(&META, "min_high_ohm") && is_round(value);
        if v.series_applies() && v.series.is_none() && !shunt && !high_ohm {
            let nearest: Vec<String> = [ESeries::E24, ESeries::E96]
                .into_iter()
                .filter_map(|s| {
                    Some(format!(
                        "{} {}",
                        s.name(),
                        format_si(s.nearest(value)?, unit)
                    ))
                })
                .collect();
            odd.push(format!(
                "{} is in no E-series (nearest {})",
                format_si(value, unit),
                nearest.join(", ")
            ));
        }
        (!odd.is_empty()).then(|| Odd::Written(odd.join("; ")))
    }
}

impl Check for Bom10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Resistors, capacitors and inductors: a value that does not read in the class's unit, odd notation, or a
    /// value in no E-series (E3..E192), which a shunt may have, and a high-ohm resistor when it is round. One finding
    /// per value text of a class
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let classes = cx.classes();
        let mut found: BTreeMap<(&str, &str, Odd), Vec<PartId>> = BTreeMap::new();
        for p in cx.components() {
            let class = classes.get(p);
            if !(class.is_resistor() || class.is_capacitor() || class == PartClass::Inductor) {
                continue;
            }
            if let Some(odd) = Self::odd(cx, p) {
                found
                    .entry((class.name(), cx.values().get(p).text.trim(), odd))
                    .or_default()
                    .push(p);
            }
        }
        let mut out = Vec::new();
        for ((_, text, odd), parts) in found {
            let refs = designators(cx, parts.iter().copied());
            let mut f = cx.finding(&META).parts(parts.iter().copied());
            f = match odd {
                Odd::Written(odd) => f.message(format!("{refs}: `{text}` {odd}")).fix(
                    "one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from",
                ),
                Odd::Expression => f
                    .severity(Severity::Info)
                    .message(format!(
                        "{refs}: `{text}` is an expression that is not worked out here, so no check knows the value"
                    ))
                    .fix("nothing to fix on the sheet; write the value itself to have it checked"),
            };
            for p in parts {
                let class = classes.fact(p);
                let v = cx.values().get(p);
                f = f.fact("class", class.value.describe(), class.source.clone());
                if let Some(source) = &v.source {
                    f = f.fact(v.label(), &v.text, source.clone());
                }
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Bom10));

#[cfg(test)]
mod tests {
    #[test]
    fn notation_parse_errors_and_series() {
        // R4 `10x`, R5 `4.7  k`, R6 `4r7`, R7 `10kR`, R11 `5k` (no E-series), R13 `4k7 Ohm`, C2 `4.8n` (no
        // E-series), C3 `4,7u`, L2 `10x`; R1 `4k7`, R12 `4k99` (E96), C1 `100n 50V X7R`, L1 `10u` are fine, R2
        // empty, R3/R9/R10 placeholders, R8 `DNP`, R14 `5m` a shunt
        assert_eq!(
            crate::testing::fingerprints(&super::Bom10, "bom-10_values"),
            [
                "BOM-10:part C2",
                "BOM-10:part C3",
                "BOM-10:part L2",
                "BOM-10:part R11",
                "BOM-10:part R13",
                "BOM-10:part R4",
                "BOM-10:part R5",
                "BOM-10:part R6",
                "BOM-10:part R7"
            ]
        );
    }

    /// `5G`, `250M` and `50M` are values of high-ohm series. R4 `4G8` is no round value, R5 `5M` is an ordinary
    /// resistor
    #[test]
    fn high_ohm_resistors() {
        assert_eq!(
            crate::testing::fingerprints(&super::Bom10, "bom-10_high_ohm"),
            ["BOM-10:part R4", "BOM-10:part R5"]
        );
    }

    #[test]
    fn round_values() {
        for value in [50e6, 250e6, 0.3e9, 1e9, 5e9, 2.5e9] {
            assert!(super::is_round(value), "{value}");
        }
        for value in [4.8e9, 55e6, 5.05e9, 1.25e9] {
            assert!(!super::is_round(value), "{value}");
        }
    }

    /// The value of L1 is its order code, R1 has a name for two order codes: both fine. L2 names another part's
    /// order code, R2 has a name and nothing to buy. R3 and R4 are one finding. R5 and R6 have an expression.
    #[test]
    fn order_codes_names_and_expressions() {
        use crate::meta::Severity;
        assert_eq!(
            super::super::judged(&super::Bom10, "bom-10_order_codes"),
            [
                ("BOM-10:part L2".to_owned(), Severity::Warning),
                ("BOM-10:part R2".to_owned(), Severity::Warning),
                ("BOM-10:part R3|part R4".to_owned(), Severity::Warning),
                ("BOM-10:part R5|part R6".to_owned(), Severity::Info),
            ]
        );
    }
}
