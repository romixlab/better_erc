//! `ANA-24` Weakest link wastes a precise part of its chain

use super::ana_grades::{
    Added, Graded, Grades, is_precise, quantity_name, share_text, with_figures,
};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::class_figures::Quantity;
use erc_model::PartId;
use std::collections::{BTreeMap, BTreeSet};

pub struct Ana24;

static META: CheckMeta = CheckMeta {
    id: "ANA-24",
    category: "ANA",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    // The pin data of microcontrollers and the figures of resistors are used where they are known: a chain with
    // neither, before a converter of its own, is read all the same
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &["PAS-40", "BOM-19"],
    params: &[
        Param {
            name: "dominance",
            default: 3.0,
            unit: "",
            doc: "how many times what the precision part adds a weaker stage adds",
            choices: &[],
        },
        Param {
            name: "temperature_swing",
            default: 30.0,
            unit: "K",
            doc: "how far the board goes from 25 °C when the project states no ambient temperatures",
            choices: &[],
        },
    ],
};

/// A stage that adds more than a precision part of its chain, on one quantity
struct Weak {
    stage: PartId,
    quantity: Quantity,
    converter: PartId,
    adds: Added,
    precise_adds: Added,
}

impl Check for Ana24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each part marked as a precision grade against the ICs before the converter in its chains. A precision part is
    /// wasted on a quantity when every chain that it serves has a stage that adds `dominance` times as much, more
    /// than the converter itself and more than the converter resolves. One finding for the stages that waste it, with
    /// all the precision parts that they waste.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let grades = Grades::of(cx, &META, "temperature_swing");
        let mut by_stage: BTreeMap<BTreeSet<PartId>, Vec<(PartId, Weak)>> = BTreeMap::new();
        for part in grades.precise(cx) {
            let Some(uses) = grades.all_uses(cx, part) else {
                continue;
            };
            for quantity in Quantity::ALL {
                let weak: Option<Vec<Weak>> = uses
                    .iter()
                    .map(|g| weakest(cx, g, part, quantity))
                    .collect();
                let weak = weak.unwrap_or_default();
                let stages: BTreeSet<PartId> = weak.iter().map(|w| w.stage).collect();
                // The chain where it shows most speaks for the others
                let worst = weak
                    .into_iter()
                    .max_by(|a, b| a.adds.share.total_cmp(&b.adds.share));
                if let Some(worst) = worst {
                    by_stage.entry(stages).or_default().push((part, worst));
                }
            }
        }
        by_stage
            .iter()
            .map(|(stages, wasted)| finding(cx, &grades, stages, wasted))
            .collect()
    }
}

/// The stage of a chain that adds the most to a quantity, when that wastes `precise`
fn weakest(cx: &Ctx, graded: &Graded, precise: PartId, quantity: Quantity) -> Option<Weak> {
    let precise_adds = graded.at_most(precise, quantity)?;
    let converter = graded.at_most(graded.converter, quantity)?.share;
    let floor = converter
        .max(graded.resolved(quantity)?)
        .max(precise_adds.share * cx.param(&META, "dominance"));
    graded
        .stages(quantity)
        .into_iter()
        .filter(|stage| *stage != precise && !is_precise(cx, *stage))
        // Before an unknown gain the precision part adds more than its figures say, unless the stage is there too
        .filter(|stage| {
            !graded.behind_unknown_gain(precise) || graded.behind_unknown_gain(*stage)
        })
        .filter_map(|stage| Some((stage, graded.at_least(stage, quantity)?)))
        .max_by(|a, b| a.1.share.total_cmp(&b.1.share))
        .filter(|(_, adds)| adds.share > floor)
        .map(|(stage, adds)| Weak {
            stage,
            quantity,
            converter: graded.converter,
            adds,
            precise_adds,
        })
}

fn finding(
    cx: &Ctx,
    grades: &Grades,
    stages: &BTreeSet<PartId>,
    wasted: &[(PartId, Weak)],
) -> Finding {
    let name = |part: PartId| cx.board().part(part).designator.clone();
    let precise: BTreeSet<PartId> = wasted.iter().map(|(part, _)| *part).collect();
    let converters: BTreeSet<PartId> = wasted.iter().map(|(_, w)| w.converter).collect();
    let figures: Vec<String> = Quantity::ALL
        .into_iter()
        .filter_map(|quantity| {
            // Against the precision part that shows the difference least
            let (part, weak) = wasted
                .iter()
                .filter(|(_, w)| w.quantity == quantity)
                .max_by(|a, b| a.1.precise_adds.share.total_cmp(&b.1.precise_adds.share))?;
            Some(format!(
                "{} {} from {} against {} from {}",
                quantity_name(quantity),
                share_text(weak.adds.share),
                name(weak.stage),
                share_text(weak.precise_adds.share),
                name(*part)
            ))
        })
        .collect();
    let plural = precise.len() > 1;
    let mut f = cx
        .finding(&META)
        .parts(stages.iter().copied())
        .related_parts(precise.iter().copied())
        .related_parts(converters.iter().copied())
        .message(format!(
            "{} {} the precision of {} in the readings of {}: {} of full scale",
            designators(cx, stages.iter().copied()),
            if stages.len() > 1 { "waste" } else { "wastes" },
            designators(cx, precise.iter().copied()),
            designators(cx, converters.iter().copied()),
            and_list(&figures)
        ));
    for (_, weak) in wasted {
        f = with_figures(cx, f, &weak.adds.used);
        f = with_figures(cx, f, &weak.precise_adds.used);
    }
    if wasted.iter().any(|(_, w)| w.quantity == Quantity::Drift) {
        f = f
            .fact(
                "farthest from 25 °C",
                format!("{} K", grades.kelvin),
                grades.kelvin_source.clone(),
            )
            .input("kelvin", grades.kelvin);
    }
    // A fixed error goes with a calibration, a drift and a noise do not
    if wasted.iter().all(|(_, w)| w.quantity == Quantity::Error) {
        f = f.severity(Severity::Suggestion);
    }
    f.fact(
        "dominance",
        cx.param(&META, "dominance"),
        cx.param_source(&META, "dominance"),
    )
    .input("dominance", cx.param(&META, "dominance"))
    .fix(format!(
        "a part of a better grade for {}, or a general grade for {} where {} precision is not needed",
        designators(cx, stages.iter().copied()),
        designators(cx, precise.iter().copied()),
        if plural { "their" } else { "its" }
    ))
    .build()
}

inventory::submit!(Registered(&Ana24));

#[cfg(test)]
mod tests {
    use crate::Severity;
    use crate::testing::Row;

    const P: &str = "passive";

    /// What the check says of a reference U1 that the buffer U2 passes on to the converter U3 as `/BUF`
    fn buffered_reference(more: &[Row]) -> Vec<String> {
        let rows: [Row; 5] = [
            (
                "J1",
                "Connector_Generic:Conn_01x02",
                "Sensor",
                &[("Pin_1", P, "/IN"), ("Pin_2", P, "GND")],
            ),
            (
                "R1",
                "Device:R",
                "1k",
                &[("~", P, "/IN"), ("~", P, "/SIG")],
            ),
            (
                "U1",
                "Reference_Voltage:REF5025",
                "REF5025EID",
                &[
                    ("VIN", "power_in", "+5V"),
                    ("GND", "power_in", "GND"),
                    ("VOUT", "power_out", "/REF"),
                ],
            ),
            (
                "U2",
                "Amplifier_Operational:LMV321A",
                "LMV321A",
                &[
                    ("~", "output", "/BUF"),
                    ("V-", "power_in", "GND"),
                    ("+", "input", "/REF"),
                    ("-", "input", "/BUF"),
                    ("V+", "power_in", "+5V"),
                ],
            ),
            (
                "U3",
                "Analog_ADC:LMP90080",
                "LMP90080",
                &[
                    ("VA", "power_in", "+5V"),
                    ("VIN0", "input", "/SIG"),
                    ("VREFP1", "input", "/BUF"),
                    ("VREFN1", "input", "GND"),
                    ("GND", "power_in", "GND"),
                    ("VIO", "power_in", "+3V3"),
                ],
            ),
        ];
        let design = crate::testing::netlist(&[&rows[..], more].concat());
        let opts = crate::RunOptions::default();
        let report = crate::run_with(&[&super::Ana24], &design, &opts).unwrap();
        report.findings.into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn a_buffer_that_serves_another_circuit_too() {
        let found = buffered_reference(&[]);
        assert!(
            matches!(&found[..], [says] if says.starts_with("U2 ")),
            "{found:?}"
        );
        // The DAC U4 behind the buffer uses the reference as well, and nothing was read of its circuit
        let found = buffered_reference(&[(
            "U4",
            "Analog_DAC:EXDAC",
            "EXDAC",
            &[
                ("VDD", "power_in", "+5V"),
                ("VREF", "input", "/BUF"),
                ("GND", "power_in", "GND"),
            ],
        )]);
        assert!(found.is_empty(), "{found:?}");
    }

    /// Made-up parts: a precision op-amp, a reference that drifts, and a converter whose gain is set by its registers
    const PARTS: &str = r#"[docs]
TEST = "Made up for this test"

[[part]]
name = "EXOPA"
match = ["EXOPA"]

[part.figures]
offset_drift = { max = 50e-9, doc = "TEST p. 1" }

[part.precision]
doc = "TEST p. 1"

[[part]]
name = "EXREF"
match = ["EXREF"]

[part.figures]
reference_drift = { max = 20e-6, doc = "TEST p. 1" }
reference_voltage = { typ = 2.5, doc = "TEST p. 1" }

[[part]]
name = "EXADC"
match = ["EXADC"]

[part.figures]
adc_bits = { typ = 24.0, doc = "TEST p. 1" }
adc_gain_max = { max = 128.0, doc = "TEST p. 1" }
gain_drift = { max = 1e-7, doc = "TEST p. 1" }
offset_drift = { max = 10e-9, doc = "TEST p. 1" }
"#;

    /// What the check says of the precision op-amp U1 before the converter U3, which measures against U2
    fn before_a_converter(parts: &str) -> Vec<String> {
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector_Generic:Conn_01x02",
                "Sensor",
                &[("Pin_1", P, "/IN"), ("Pin_2", P, "GND")],
            ),
            (
                "U1",
                "Amplifier_Operational:EXOPA",
                "EXOPA",
                &[
                    ("~", "output", "/SIG"),
                    ("V-", "power_in", "GND"),
                    ("+", "input", "/IN"),
                    ("-", "input", "/SIG"),
                    ("V+", "power_in", "+5V"),
                ],
            ),
            (
                "U2",
                "Reference_Voltage:EXREF",
                "EXREF",
                &[
                    ("VIN", "power_in", "+5V"),
                    ("GND", "power_in", "GND"),
                    ("VOUT", "power_out", "/REF"),
                ],
            ),
            (
                "U3",
                "Analog_ADC:EXADC",
                "EXADC",
                &[
                    ("AVDD", "power_in", "+5V"),
                    ("AIN0", "input", "/SIG"),
                    ("REFP", "input", "/REF"),
                    ("GND", "power_in", "GND"),
                ],
            ),
        ]);
        let mut opts = crate::RunOptions::default();
        opts.config
            .part_files
            .insert("own.toml".to_owned(), parts.to_owned());
        let report = crate::run_with(&[&super::Ana24], &design, &opts).unwrap();
        report.findings.into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn a_gain_that_the_netlist_does_not_tell() {
        // At a gain of 128 the op-amp drifts by 2.6 ppm/K, not by 0.02 ppm/K, against the 20 ppm/K of the reference
        let found = before_a_converter(PARTS);
        assert!(found.is_empty(), "{found:?}");
        let fixed = PARTS.replace("adc_gain_max = { max = 128.0, doc = \"TEST p. 1\" }\n", "");
        let found = before_a_converter(&fixed);
        assert!(
            matches!(&found[..], [says] if says.starts_with("U2 ")),
            "{found:?}"
        );
    }

    #[test]
    fn a_weak_stage_beside_a_precision_reference() {
        // The buffer U2 has an error of 0.2 % against 0.025 % of the reference U1, and U6 drifts at a gain of 51 more
        // than U4. Right: U7 feeds the converter U10 directly too, and the thermistor TH1 moves with the reference
        // U11.
        let sheet = "ana-24_weakest_stage";
        let found = crate::testing::fingerprints(&super::Ana24, sheet);
        assert_eq!(found, ["ANA-24:part U2", "ANA-24:part U6"], "{found:?}");
        let report =
            crate::testing::report_with(&super::Ana24, sheet, &crate::RunOptions::default());
        // A calibration takes the error of U2 out, not the drift of U6
        for finding in &report.findings {
            let is_error_alone = finding.message.starts_with("U2 ");
            let wanted = if is_error_alone {
                Severity::Suggestion
            } else {
                Severity::Warning
            };
            assert_eq!(finding.severity, wanted, "{}", finding.message);
        }
    }
}
