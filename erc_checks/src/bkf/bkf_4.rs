//! `BKF-4` Backfeed through the MOSFETs of a DC-DC converter

use super::bkf_4_power_path::{Reversed, reversed};
use super::bkf_4_reverse::{backfed, finding, stated};
use super::circuit_paths::inner_ways;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::conduction::inner::Kind;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::{NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf4;

static META: CheckMeta = CheckMeta {
    id: "BKF-4",
    category: "BKF",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

const FIX: &str = "an ideal diode or a Schottky diode in series with the output, a switch of two MOSFETs back to back, or a part that blocks reverse current";

impl Check for Bkf4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Three kinds of path from a rail that is on into one that is off, with something on the latter: the inductor and
    /// high-side switch of a buck converter, a load switch that passes current back by its part data, and the body
    /// diode of a MOSFET between two rails. Then the power-path MOSFETs with source and drain swapped, which
    /// the third kind leaves out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let converters = cx.power_tree().converters.iter();
        let mut out: Vec<Finding> = converters.filter_map(|c| through(cx, c)).collect();
        let swapped = reversed(cx, &META);
        out.extend(
            switches(cx, &swapped)
                .iter()
                .filter_map(|((on, off), parts)| through_switch(cx, *off, *on, parts)),
        );
        out.extend(swapped.into_iter().map(|r| r.finding));
        out
    }
}

fn through(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let (input, output) = (c.power_input?, c.output?);
    let name = &cx.board().part(c.part).designator;
    let data = cx
        .part_data()
        .get(c.part)
        .and_then(|entry| entry.data.reverse_blocked.as_ref());
    let (way, source) = match (c.kind, data) {
        (_, Some(blocked)) if blocked.is => return None,
        (ConverterKind::Buck, data) => (
            format!("the inductor and the high-side switch of {name}"),
            data.map_or_else(
                || Provenance::Assumed {
                    rule: "the high-side switch of a buck converter has a body diode".to_owned(),
                },
                stated,
            ),
        ),
        (ConverterKind::LoadSwitch, Some(passes)) => (name.clone(), stated(passes)),
        _ => return None,
    };
    let fed = backfed(cx, c.part, input, output)?;
    let parts = BTreeSet::from([c.part]);
    Some(finding(
        cx,
        &META,
        &parts,
        &fed,
        (way.as_str(), source),
        FIX,
    ))
}

/// The MOSFETs between two rails, also those in a chip whose circuit is known, by the anode and the cathode net of
/// their body diodes, without the `swapped` ones
fn switches(cx: &Ctx, swapped: &[Reversed]) -> BTreeMap<(NetId, NetId), BTreeSet<PartId>> {
    let mut out: BTreeMap<(NetId, NetId), BTreeSet<PartId>> = BTreeMap::new();
    for edge in &cx.conduction().edges {
        if edge.element == Element::BodyDiode
            && cx.power().is_rail(edge.a)
            && cx.power().is_rail(edge.b)
            && !swapped
                .iter()
                .any(|r| r.part == edge.part && r.nets == (edge.a, edge.b))
        {
            out.entry((edge.a, edge.b)).or_default().insert(edge.part);
        }
    }
    out
}

fn through_switch(cx: &Ctx, off: NetId, on: NetId, parts: &BTreeSet<PartId>) -> Option<Finding> {
    let fed = backfed(cx, *parts.first()?, off, on)?;
    let diode = if parts.len() == 1 {
        "the body diode"
    } else {
        "the body diodes"
    };
    let way = format!("{diode} of {}", designators(cx, parts.iter().copied()));
    // By the circuit of a chip, where one of the parts has it
    let inner = cx.power_states().off().and_then(|state| {
        let ways = inner_ways(cx, (on, off), state).into_iter();
        let mut own = ways.filter(|w| w.inner.kind == Kind::Diode && parts.contains(&w.part));
        own.next()
    });
    let source = inner.map_or_else(
        || Provenance::Derived {
            rule: "the direction of the MOSFET".to_owned(),
        },
        |way| way.inner.source(),
    );
    Some(finding(cx, &META, parts, &fed, (way.as_str(), source), FIX))
}

inventory::submit!(Registered(&Bkf4));

#[cfg(test)]
mod tests {
    #[test]
    fn converters_and_switches_with_a_live_output() {
        // D1 holds the output of the buck U1 up while J1 is absent, D4 the output of the MOSFET Q1 while J3 is. Right:
        // U2 (only its own input behind the diode D2), U3 (a load switch that blocks reverse current).
        let found = crate::testing::fingerprints(&super::Bkf4, "bkf-4_live_output");
        assert_eq!(
            found,
            [
                "BKF-4:net +12V|net +5V|part U1",
                "BKF-4:net +3V3_IN|net +3V3_SW|part Q1",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn swapped_mosfets_are_reported_once() {
        // The jack J1 drives current into the jack J2 through the body diode of Q1, and into the cell BT1 through that
        // of Q2. J2 may be absent while J1 holds +VSYS_B up: a live output as well, but the fix is to swap source and
        // drain. Right: Q3, with its drain on BT2
        let found = crate::testing::fingerprints(&super::Bkf4, "bkf-4_swapped_input");
        assert_eq!(
            found,
            [
                "BKF-4:net +VBAT_P|net +VSYS_P|part Q2",
                "BKF-4:net +VIN_B|net +VSYS_B|part Q1",
            ],
            "{found:?}"
        );
        let report = crate::testing::report_with(
            &super::Bkf4,
            "bkf-4_swapped_input",
            &crate::RunOptions::default(),
        );
        let messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        assert!(
            messages
                .iter()
                .all(|m| m.contains("source and drain are swapped")),
            "{messages:?}"
        );
    }

    /// A load switch between the inputs +5V_A and +5V_B with a load on +5V_A; the messages with their sources
    fn through_a_load_switch(lib_id: &str, value: &str, own: &[(&str, &str)]) -> Vec<String> {
        const P: &str = "passive";
        let jack = |net| [("VBUS", P, net), ("GND", P, "GND")];
        let (a, b) = (jack("+5V_A"), jack("+5V_B"));
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector:USB_C_Receptacle_PowerOnly_6P",
                "USB_C_Receptacle",
                &a,
            ),
            (
                "J2",
                "Connector:USB_C_Receptacle_PowerOnly_6P",
                "USB_C_Receptacle",
                &b,
            ),
            (
                "U1",
                lib_id,
                value,
                &[
                    ("VINT", P, "+5V_A"),
                    ("VBUS", P, "+5V_B"),
                    ("EN", "input", "/EN"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            (
                "U2",
                "MCU:MCU",
                "STM32G0B1",
                &[
                    ("VDD", "power_in", "+5V_A"),
                    ("VSS", "power_in", "GND"),
                    ("PA0", "bidirectional", "/EN"),
                ],
            ),
        ]);
        let states = "[states.without_j1]\nabsent = [\"J1\"]\n";
        let project = crate::project_file::ProjectFile::parse("t.berc.toml", states).unwrap();
        let mut opts = crate::RunOptions::default();
        opts.config.overlay(&project.config);
        let own = own
            .iter()
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
        opts.config.part_files = own.collect();
        let report = crate::run_with(&[&super::Bkf4], &design, &opts).unwrap();
        let found = report.findings.iter().chain(&report.candidates);
        found
            .map(|f| format!("{} {f:?}", f.fingerprint_names()))
            .collect()
    }

    #[test]
    fn a_load_switch_passes_back_only_through_the_diode_of_its_circuit() {
        // Two transistors back to back: nothing passes while EN is low
        let found = through_a_load_switch("Power:AOZ1375DI", "AOZ1375DI", &[]);
        assert_eq!(found, Vec::<String>::new());
        let file = r#"
[docs]
D = "Test part, Rev. A"
[[part]]
name = "OWN1"
match = ["OWN1*"]
class = "load switch"
[[part.pin]]
names = ["VINT", "VBUS", "EN", "GND"]
doc = "D p. 1"
[part.circuit]
[[part.circuit.switch]]
between = ["VINT", "VBUS"]
on = { high = ["EN"] }
off = { diode_from = "VBUS" }
doc = "D p. 2"
"#;
        let found = through_a_load_switch("Power:OWN1", "OWN1", &[("own.toml", file)]);
        let [found] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert!(
            found.starts_with("BKF-4:net +5V_A|net +5V_B|part U1"),
            "{found}"
        );
        assert!(found.contains("D p. 2"), "the page of the circuit: {found}");
    }
}
