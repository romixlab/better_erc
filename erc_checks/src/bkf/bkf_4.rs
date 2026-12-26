//! `BKF-4` Backfeed through the MOSFETs of a DC-DC converter

use super::bkf_4_power_path::{Reversed, reversed};
use super::bkf_4_reverse::{backfed, finding, stated};
use super::circuit_paths::{InnerWay, Judge, judge, passing};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::inner::{InnerEdge, Kind};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::power_states::OffWhile;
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
    /// high-side switch of a buck converter, a load switch that passes current back by its part data or its circuit, and
    /// the body diode of a MOSFET between two rails. Then the power-path MOSFETs with source and drain swapped, which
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
    let way = match (c.kind, data) {
        (_, Some(blocked)) if blocked.is => return None,
        (ConverterKind::Buck, _) => format!("the inductor and the high-side switch of {name}"),
        (ConverterKind::LoadSwitch, Some(_)) => name.clone(),
        _ => return None,
    };
    let fed = backfed(cx, c.part, input, output)?;
    let source = data
        .map(stated)
        .or_else(|| high_side(cx, c, input, &fed.why.value))
        .unwrap_or_else(|| Provenance::Assumed {
            rule: "the high-side switch of a buck converter has a body diode".to_owned(),
        });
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

/// Where the circuit of a converter shows the diode from its switching node to its input
fn high_side(cx: &Ctx, c: &Converter, input: NetId, why: &OffWhile) -> Option<Provenance> {
    let own = |w: &InnerWay| w.part == c.part && w.inner.kind == Kind::Diode;
    let passing = passing(cx, (c.switch_node?, input), why, &own)?;
    Some(passing.ways.first()?.source(cx))
}

/// The MOSFETs between two rails and the load switches whose circuit is known, by the anode and the cathode net of their
/// diodes, without the `swapped` ones
fn switches(cx: &Ctx, swapped: &[Reversed]) -> BTreeMap<(NetId, NetId), BTreeSet<PartId>> {
    let mut out: BTreeMap<(NetId, NetId), BTreeSet<PartId>> = BTreeMap::new();
    let conduction = cx.conduction();
    let is_supply = |net: NetId| cx.power().is_rail(net);
    for (i, edge) in conduction.edges.iter().enumerate() {
        let is_switch = match conduction.inner.edges.get(&i) {
            None => edge.element == Element::BodyDiode && is_supply(edge.a) && is_supply(edge.b),
            Some(inner) => inner.kind == Kind::Diode && is_load_switch(cx, edge, inner),
        };
        let is_swapped = || {
            let mut swapped = swapped.iter();
            swapped.any(|r| r.part == edge.part && r.nets == (edge.a, edge.b))
        };
        if is_switch && !is_swapped() {
            out.entry((edge.a, edge.b)).or_default().insert(edge.part);
        }
    }
    out
}

/// Whether a diode of a circuit is that of a switch between two supplies, and the part data does not already say what
/// it does. The ends of a load switch count whatever their nets are called.
fn is_load_switch(cx: &Ctx, edge: &Edge, inner: &InnerEdge) -> bool {
    let own = || {
        let all = cx.power_tree().of_part(edge.part);
        all.filter(|c| c.kind == ConverterKind::LoadSwitch)
    };
    let ends = (Some(edge.a), Some(edge.b));
    let is_backwards = own().any(|c| (c.output, c.power_input) == ends);
    let is_forwards = own().any(|c| (c.power_input, c.output) == ends);
    // Where nobody says what is left while the switch is off, a diode towards the output is nothing to report: the
    // output gets its power that way
    if is_forwards && inner.when.not_known().is_some() {
        return false;
    }
    let data = cx.part_data().get(edge.part);
    let stated = data.and_then(|entry| entry.data.reverse_blocked.as_ref());
    // A statement goes before a block diagram; one that current passes back is a finding of the converter
    if is_backwards && stated.is_some_and(|s| !s.is || inner.is_from_figure()) {
        return false;
    }
    let is_supply =
        is_backwards || is_forwards || (cx.power().is_rail(edge.a) && cx.power().is_rail(edge.b));
    is_supply && judge(cx, edge) == Judge::Switch
}

fn through_switch(cx: &Ctx, off: NetId, on: NetId, parts: &BTreeSet<PartId>) -> Option<Finding> {
    let mut fed = backfed(cx, *parts.first()?, off, on)?;
    let is_own = |w: &InnerWay| w.inner.kind == Kind::Diode && parts.contains(&w.part);
    let inner = passing(cx, (on, off), &fed.why.value, &is_own);
    let ways = inner.as_ref().map_or(&[][..], |p| p.ways.as_slice());
    // A transistor has its body diode in every state, a chip what its circuit says
    let is_plain = |part: &PartId| !cx.conduction().inner.parts.contains(part);
    let passes = |part: &PartId| is_plain(part) || ways.iter().any(|w| w.part == *part);
    let parts: BTreeSet<PartId> = parts.iter().copied().filter(passes).collect();
    let has_plain = parts.iter().any(is_plain);
    let diode = match parts.len() {
        0 => return None,
        1 => "the body diode",
        _ => "the body diodes",
    };
    let mut way = format!("{diode} of {}", designators(cx, parts.iter().copied()));
    if let Some(inner) = inner.as_ref().filter(|_| !has_plain) {
        way += &inner.in_state(&fed.why.value);
        inner.narrow(&mut fed.why.value);
    }
    let first = ways.first().filter(|w| w.is_sure() || !has_plain);
    let source = first.map_or_else(
        || Provenance::Derived {
            rule: "the direction of the MOSFET".to_owned(),
        },
        |way| way.source(cx),
    );
    Some(finding(
        cx,
        &META,
        &parts,
        &fed,
        (way.as_str(), source),
        FIX,
    ))
}

inventory::submit!(Registered(&Bkf4));

#[cfg(test)]
mod tests {
    use crate::Finding;
    use crate::bkf::circuit_paths::bench::*;
    use crate::testing::Row;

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

    /// A load switch between the inputs +5V_A and +5V_B with a load on +5V_A, while +5V_A is off
    fn through_a_load_switch(lib_id: &str, value: &str, own: &str) -> Vec<Finding> {
        let rows: [Row; 4] = [
            port!("J1", "+5V_A"),
            port!("J2", "+5V_B"),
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
            mcu!("U2", "+5V_A", "/EN"),
        ];
        found(&super::Bkf4, &rows, &without(1), own)
    }

    /// The same with an own switch and `off` as the line of what is left while it is off
    fn through_own(off: &str) -> Vec<Finding> {
        let circuit = format!(
            "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"VINT\", \"VBUS\"]\non = {{ high = [\"EN\"] }}\n\
             {off}\ndoc = \"D p. 2\"\n"
        );
        let pins = ["VINT", "VBUS", "EN", "GND"];
        let file = own(&pins, "class = \"load switch\"", &circuit);
        through_a_load_switch("Power:OWN1", "OWN1", &file)
    }

    const FED: &str = "BKF-4:net +5V_A|net +5V_B|part U1";

    #[test]
    fn a_load_switch_passes_back_only_through_the_diode_of_its_circuit() {
        // Two transistors back to back: nothing passes while EN is low
        let blocks = through_a_load_switch("Power:AOZ1375DI", "AOZ1375DI", "");
        assert_eq!(blocks, []);
        let passes = one(through_own("off = { diode_from = \"VBUS\" }"));
        assert_eq!(passes.fingerprint_names(), FED);
        let page = |f: &Finding| format!("{:?}", f.facts);
        assert!(page(&passes).contains("D p. 2"), "{passes:#?}");
        assert!(!is_estimate(&passes), "{passes:#?}");
        // The diode from VINT lets nothing back into it
        assert_eq!(through_own("off = { diode_from = \"VINT\" }"), []);
    }

    #[test]
    fn a_load_switch_that_nobody_knows_the_rest_of_is_an_estimate() {
        // The circuit does not say what is left while it is off
        let found = one(through_own(""));
        assert_eq!(found.fingerprint_names(), FED);
        assert!(is_estimate(&found), "{found:#?}");
        let facts = format!("{:?}", found.facts);
        assert!(
            facts.contains("what the switch S does while it is off"),
            "{facts}"
        );
    }
}
