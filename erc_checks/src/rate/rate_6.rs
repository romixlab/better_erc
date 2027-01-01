//! `RATE-6` Regulator current above its rating

use super::rate_6_load::Load;
use super::rate_11_supply::part_number;
use crate::component::SAME_REL;
use crate::losses::datasheet;
use crate::meta::*;
use crate::pas::paspower_circuit::switches;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Rate6;

static META: CheckMeta = CheckMeta {
    id: "RATE-6",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::PinRoles, Need::PartDb],
    overlaps: &[],
    params: &[],
};

impl Check for Rate6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each linear or switching regulator with a rated output current in the part data: the current the project states
    /// for its output rail, else the sum of what the part data say its loads take, against that rating
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Linear || switches(c))
            .filter_map(|c| overloaded(cx, c))
            .collect()
    }
}

fn overloaded(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let output = c.output?;
    let figure = cx.part_data().get(c.part)?.data.figures.get("iout_max")?;
    let rated = figure.max?;
    let load = Load::of(cx, c.part, output)?;
    let (amperes, feeds) = (load.amperes(), load.describe(cx));
    if amperes <= rated * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let limit = format_si(rated, Unit::Ampere);
    let finding = cx
        .finding(&META)
        .part(c.part)
        .net(output)
        .message(format!(
            "{who} ({}) is rated for {limit} at its output {} and feeds {feeds}: beyond its rating it limits the current and the rail sags",
            part_number(cx, c.part),
            b.net(output).name,
        ))
        .fact(
            format!("{who} rated output current"),
            &limit,
            datasheet(figure),
        )
        .input("iout_max", rated);
    let fix = if switches(c) {
        "a converter with a higher rated current, or the loads split over two rails"
    } else {
        "a regulator with a higher rated current, a switching regulator, or the loads split over two rails"
    };
    Some(load.state(cx, finding).fix(fix).build())
}

inventory::submit!(Registered(&Rate6));

#[cfg(test)]
mod tests {
    use super::Rate6;

    #[test]
    fn regulators_above_their_rating() {
        // U1 a 300 mA part at 450 mA; U3 a 600 mA part whose load behind a bead takes 800 mA. Right or not judged: U2
        // (300 mA at its rating), U4 (no stated current), U5 (no part data)
        let found = crate::testing::fingerprints(&Rate6, "rate-6_regulator_current");
        assert_eq!(
            found,
            ["RATE-6:net +3V3_A|part U1", "RATE-6:net +3V3_C|part U3"],
            "{found:?}"
        );
    }

    #[test]
    fn loads_from_the_part_data() {
        // Each hub takes 145 mA. U1 (300 mA) feeds three of them; U3 (600 mA) three and U4, whose rail has a stated
        // 250 mA. Right: U2 (300 mA) with two, U5 (300 mA) with three on a rail with a stated 200 mA, and U4
        let found = crate::testing::fingerprints(&Rate6, "rate-6_summed_loads");
        assert_eq!(
            found,
            ["RATE-6:net +3V3_A|part U1", "RATE-6:net +3V3_C|part U3"],
            "{found:?}"
        );
    }

    #[test]
    fn switching_converters() {
        // U1, a 1 A converter, feeds three hubs and U2 (300 mA), whose rail has a stated 700 mA: 1.14 A. U2 is above its
        // rating too. U3 (300 mA) feeds the converter U4, which takes 364 mA for a stated 1 A at 1.2 V, and U6 a
        // converter of 1 A with a stated 1.5 A. Right: U4, and U5 (300 mA), whose converter U7 takes 182 mA for 500 mA
        let found = crate::testing::fingerprints(&Rate6, "rate-6_switching_converters");
        assert_eq!(
            found,
            [
                "RATE-6:net +1V8_A|part U2",
                "RATE-6:net +3V3_A|part U1",
                "RATE-6:net +3V3_B|part U3",
                "RATE-6:net +3V3_D|part U6",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_stated_current_behind_another_regulator() {
        // U1 (300 mA) feeds U2 alone, whose supply current is not in the part data: the stated 450 mA of +1V8 counts
        let ldo = "Regulator_Linear:LDO_Test";
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector_Generic:Conn_01x02",
                "Conn_01x02",
                &[("1", "passive", "+5V"), ("2", "passive", "GND")],
            ),
            (
                "U1",
                ldo,
                "TLV70233DBVR",
                &[
                    ("VIN", "power_in", "+5V"),
                    ("GND", "power_in", "GND"),
                    ("VOUT", "power_out", "+3V3"),
                ],
            ),
            (
                "U2",
                ldo,
                "AP2112K-1.8TRG1",
                &[
                    ("VIN", "power_in", "+3V3"),
                    ("GND", "power_in", "GND"),
                    ("VOUT", "power_out", "+1V8"),
                ],
            ),
            (
                "U3",
                "Test:Load",
                "LOAD",
                &[("VDD", "power_in", "+1V8"), ("GND", "power_in", "GND")],
            ),
        ]);
        let text = "[nets.\"+1V8\"]\ncurrent = \"450 mA\"\n";
        let file = crate::project_file::ProjectFile::parse("t.berc.toml", text).unwrap();
        let opts = crate::RunOptions {
            config: file.config,
            ..crate::RunOptions::default()
        };
        let report = crate::run_with(&[&Rate6], &design, &opts).unwrap();
        let [found] = &report.findings[..] else {
            panic!("one finding: {:?}", report.findings);
        };
        assert_eq!(found.fingerprint_names(), "RATE-6:net +3V3|part U1");
        assert!(
            found
                .message
                .contains("feeds the 450 mA of +1V8 behind U2: beyond"),
            "{}",
            found.message
        );
    }
}
