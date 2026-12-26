//! `BKF-4` Backfeed through the MOSFETs of a DC-DC converter

use super::bkf_4_power_path::{Reversed, reversed};
use super::bkf_4_reverse::{backfed, finding, stated};
use super::circuit_paths::{InnerWay, Judge, held_up, judge, passing};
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

    /// Four kinds of path from a rail that is on into one that is off, with something on the latter: the inductor and
    /// high-side switch of a buck converter, a load switch that passes current back by its part data or its circuit, the
    /// body diode of a MOSFET between two rails, and a load switch that stays closed. Then the power-path MOSFETs with
    /// source and drain swapped, which the third kind leaves out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let converters = cx.power_tree().converters.iter();
        let mut out: Vec<Finding> = converters.filter_map(|c| through(cx, c)).collect();
        let swapped = reversed(cx, &META);
        let mut reported = BTreeSet::new();
        for ((on, off), parts) in switches(cx, &swapped) {
            for (parts, finding) in through_switch(cx, off, on, &parts) {
                reported.extend(parts.into_iter().map(|part| (on, off, part)));
                out.push(finding);
            }
        }
        out.extend(closed(cx, &reported));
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
    let is_blocked = data.is_some_and(|blocked| blocked.is);
    let way = match c.kind {
        ConverterKind::Buck => format!("the inductor and the high-side switch of {name}"),
        ConverterKind::LoadSwitch if data.is_some() && !is_blocked => name.clone(),
        _ => return None,
    };
    let fed = backfed(cx, c.part, input, output)?;
    // A statement that it blocks goes before what is not sure of the circuit, and not before a diode in it
    let diode = || high_side(cx, c, (input, output), &fed.why.value);
    let source = if is_blocked {
        diode().filter(InnerWay::is_sure)?.source(cx)
    } else {
        data.map(stated)
            .or_else(|| Some(diode()?.source(cx)))
            .unwrap_or_else(|| Provenance::Assumed {
                rule: "the high-side switch of a buck converter has a body diode".to_owned(),
            })
    };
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

/// The diode that the circuit of a converter has to its input, from its switching node or, where the inductor is inside,
/// from its output
fn high_side<'c>(
    cx: &'c Ctx,
    c: &Converter,
    (input, output): (NetId, NetId),
    why: &OffWhile,
) -> Option<InnerWay<'c>> {
    let own = |w: &InnerWay| w.part == c.part && w.inner.kind == Kind::Diode;
    let from = c.switch_node.into_iter().chain([output]);
    let mut found = from.filter_map(|from| passing(cx, (from, input), why, &own));
    found.next()?.ways.into_iter().next()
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

/// Whether a part has a converter of this kind from `input` to `output`
fn converts(cx: &Ctx, part: PartId, kind: ConverterKind, (input, output): (NetId, NetId)) -> bool {
    let ends = (Some(input), Some(output));
    let mut own = cx.power_tree().of_part(part);
    own.any(|c| c.kind == kind && (c.power_input, c.output) == ends)
}

/// Whether a diode of a circuit is that of a switch between two supplies, and the part data does not already say what
/// it does
fn is_load_switch(cx: &Ctx, edge: &Edge, inner: &InnerEdge) -> bool {
    let is_backwards = converts(cx, edge.part, ConverterKind::LoadSwitch, (edge.b, edge.a));
    let is_forwards = converts(cx, edge.part, ConverterKind::LoadSwitch, (edge.a, edge.b));
    // Where nobody says what is left while the switch is off, a diode towards the output is nothing to report: the
    // output gets its power that way
    if is_forwards && inner.when.not_known().is_some() {
        return false;
    }
    let data = cx.part_data().get(edge.part);
    let stated = data.and_then(|entry| entry.data.reverse_blocked.as_ref());
    // A statement goes before a block diagram and before what the circuit leaves open; one that current passes back is a
    // finding of the converter
    let is_open = || inner.is_from_figure() || inner.when.not_known().is_some();
    if is_backwards && stated.is_some_and(|s| !s.is || is_open()) {
        return false;
    }
    // The diode of a buck converter is that of its high-side switch, which `through` reports
    joins_supplies(cx, edge) && !converts(cx, edge.part, ConverterKind::Buck, (edge.b, edge.a))
}

/// Whether an element of a circuit is that of a switch between two supplies. The ends of a load switch count whatever
/// their nets are called.
fn joins_supplies(cx: &Ctx, edge: &Edge) -> bool {
    let is_own = |ends| converts(cx, edge.part, ConverterKind::LoadSwitch, ends);
    let are_rails = || cx.power().is_rail(edge.a) && cx.power().is_rail(edge.b);
    (is_own((edge.a, edge.b)) || is_own((edge.b, edge.a)) || are_rails())
        && judge(cx, edge) == Judge::Switch
}

/// The findings about the diodes of `parts` with the parts of each: one for those that surely conduct, and one for those
/// that nobody knows of, so that each finding has one certainty
fn through_switch(
    cx: &Ctx,
    off: NetId,
    on: NetId,
    parts: &BTreeSet<PartId>,
) -> Vec<(BTreeSet<PartId>, Finding)> {
    let fed = parts.first().and_then(|first| backfed(cx, *first, off, on));
    let Some(fed) = fed else {
        return Vec::new();
    };
    let is_own = |w: &InnerWay| w.inner.kind == Kind::Diode && parts.contains(&w.part);
    let inner = passing(cx, (on, off), &fed.why.value, &is_own);
    let ways = inner.as_ref().map_or(&[][..], |p| p.ways.as_slice());
    // A transistor has its body diode in every state, a chip what its circuit says
    let is_plain = |part: &PartId| !cx.conduction().inner.parts.contains(part);
    let passes = |part: &PartId| is_plain(part) || ways.iter().any(|w| w.part == *part);
    let is_sure =
        |part: &PartId| is_plain(part) || ways.iter().any(|w| w.part == *part && w.is_sure());
    let (sure, open): (BTreeSet<PartId>, BTreeSet<PartId>) =
        parts.iter().copied().filter(passes).partition(is_sure);
    let report = |parts: BTreeSet<PartId>| {
        let mut fed = fed.clone();
        let diode = if parts.len() == 1 {
            "the body diode"
        } else {
            "the body diodes"
        };
        let mut way = format!("{diode} of {}", designators(cx, parts.iter().copied()));
        if let Some(inner) = inner.as_ref().filter(|_| !parts.iter().any(is_plain)) {
            way += &inner.in_state(&fed.why.value);
            inner.narrow(&mut fed.why.value);
        }
        // The surest are first
        let first = ways.iter().find(|w| parts.contains(&w.part));
        let source = first.map_or_else(
            || Provenance::Derived {
                rule: "the direction of the MOSFET".to_owned(),
            },
            |way| way.source(cx),
        );
        let path = (way.as_str(), source);
        let finding = finding(cx, &META, &parts, &fed, path, FIX);
        (parts, finding)
    };
    let groups = [sure, open].into_iter().filter(|parts| !parts.is_empty());
    groups.map(report).collect()
}

/// The load switches that stay closed while the rail in front of them loses its source and so hold it up, but for the
/// `reported` ones: the net that is on, the one that is off and the part
fn closed(cx: &Ctx, reported: &BTreeSet<(NetId, NetId, PartId)>) -> Vec<Finding> {
    let conduction = cx.conduction();
    let mut switches: BTreeMap<(NetId, NetId), BTreeSet<usize>> = BTreeMap::new();
    for (i, inner) in &conduction.inner.edges {
        let edge = &conduction.edges[*i];
        if inner.kind != Kind::Contact || edge.a == edge.b || !joins_supplies(cx, edge) {
            continue;
        }
        for (on, off) in [(edge.a, edge.b), (edge.b, edge.a)] {
            // From its input to its output a load switch is there to pass power
            if !converts(cx, edge.part, ConverterKind::LoadSwitch, (on, off))
                && !reported.contains(&(on, off, edge.part))
            {
                switches.entry((on, off)).or_default().insert(*i);
            }
        }
    }
    let found = switches.into_iter().filter_map(|(nets, switches)| {
        let (fed, passing) = held_up(cx, &switches, nets)?;
        let first = passing.ways.first()?;
        let parts: BTreeSet<PartId> = passing.ways.iter().map(|w| w.part).collect();
        let what = if parts.len() == 1 {
            "the closed switch"
        } else {
            "the closed switches"
        };
        let way = format!(
            "{what} of {}{}",
            designators(cx, parts.iter().copied()),
            passing.in_state(&fed.why.value)
        );
        // Some chips open their switch at a reverse voltage or current, which no key of a circuit says
        let source = if first.is_sure() {
            Provenance::Assumed {
                rule: format!(
                    "the switch stays closed with its output above its input, of which the circuit says nothing ({})",
                    first.docs()
                ),
            }
        } else {
            first.source(cx)
        };
        let path = (way.as_str(), source);
        Some(finding(cx, &META, &parts, &fed, path, FIX))
    });
    found.collect()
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

    /// A load switch between the inputs +5V_A and +5V_B with a load on +5V_A, while +5V_A is off. U2 drives its enable.
    fn through_a_load_switch(lib_id: &str, value: &str, own: &str) -> Vec<Finding> {
        enabled_by("/EN", lib_id, value, own)
    }

    /// The same with `EN` on the net `enable`
    fn enabled_by(enable: &str, lib_id: &str, value: &str, own: &str) -> Vec<Finding> {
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
                    ("EN", "input", enable),
                    ("GND", "power_in", "GND"),
                ],
            ),
            mcu!("U2", "+5V_A", "/EN"),
        ];
        found(&super::Bkf4, &rows, &without(1), own)
    }

    /// The same with an own switch and `off` as the line of what is left while it is off
    fn through_own(off: &str) -> Vec<Finding> {
        through_enabled("/EN", "{ high = [\"EN\"] }", off)
    }

    /// The same with `EN` on the net `enable` and the condition `on` of the switch
    fn through_enabled(enable: &str, on: &str, off: &str) -> Vec<Finding> {
        let circuit = format!(
            "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"VINT\", \"VBUS\"]\non = {on}\n\
             {off}\ndoc = \"D p. 2\"\n"
        );
        let pins = ["VINT", "VBUS", "EN", "GND"];
        let file = own(&pins, "class = \"load switch\"", &circuit);
        enabled_by(enable, "Power:OWN1", "OWN1", &file)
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

    const ON: &str = "{ high = [\"EN\"], powered = [\"VINT\"] }";

    #[test]
    fn a_diode_passes_back_whatever_the_enable_is_tied_to() {
        // The enable at the input, at the output, and driven
        for enable in ["+5V_A", "+5V_B", "/EN"] {
            let found = one(through_enabled(
                enable,
                "{ high = [\"EN\"] }",
                "off = { diode_from = \"VBUS\" }",
            ));
            assert_eq!(found.fingerprint_names(), FED, "{enable}");
            assert!(found.message.contains("the body diode of U1"), "{enable}");
            assert!(!is_estimate(&found), "{enable}: {found:#?}");
        }
    }

    #[test]
    fn a_closed_switch_holds_up_the_input_that_lost_its_source() {
        // It blocks while it is off, but nothing turns it off: its enable follows the input that it holds up
        for enable in ["+5V_A", "+5V_B"] {
            let found = one(through_enabled(enable, ON, "off = \"blocks\""));
            assert_eq!(found.fingerprint_names(), FED, "{enable}");
            assert!(
                found
                    .message
                    .contains("+5V_B feeds +5V_A through the closed switch of U1"),
                "{}",
                found.message
            );
            // Whether the chip opens it at a reverse voltage is not in the circuit
            assert!(is_estimate(&found), "{enable}: {found:#?}");
        }
        // An enable at ground keeps it open
        assert_eq!(through_enabled("GND", ON, "off = \"blocks\""), []);
        // A pin can open it: closed is what the design wants
        assert_eq!(through_enabled("/EN", ON, "off = \"blocks\""), []);
    }

    #[test]
    fn a_closed_switch_with_a_diode_is_one_finding() {
        let ground = "{ low = [\"EN\"], powered = [\"VINT\"] }";
        let both = one(through_enabled(
            "GND",
            ground,
            "off = { diode_from = \"VBUS\" }",
        ));
        assert!(both.message.contains("the body diode of U1"), "{both:#?}");
        // The diode of the other direction does not end the way through the closed switch
        let closed = one(through_enabled(
            "GND",
            ground,
            "off = { diode_from = \"VINT\" }",
        ));
        assert!(
            closed.message.contains("the closed switch of U1"),
            "{closed:#?}"
        );
    }

    /// A buck converter with the inductor inside from +5V_A to +3V3_A, which D1 holds up while J1 is absent
    fn module(keys: &str, circuit: &str) -> Vec<Finding> {
        let rows: [Row; 5] = [
            port!("J1", "+5V_A"),
            port!("J2", "+5V_B"),
            (
                "D1",
                "Device:D_Schottky",
                "SS34",
                &[("K", P, "+3V3_A"), ("A", P, "+5V_B")],
            ),
            (
                "U1",
                "Regulator_Switching:OWN1",
                "OWN1",
                &[
                    ("VIN", "power_in", "+5V_A"),
                    ("GND", "power_in", "GND"),
                    ("VOUT", "power_out", "+3V3_A"),
                ],
            ),
            mcu!("U2", "+3V3_A", "/A"),
        ];
        let file = own(&["VIN", "GND", "VOUT"], keys, circuit);
        found(&super::Bkf4, &rows, &without(1), &file)
    }

    const BUCK: &str = "class = \"buck regulator\"";

    #[test]
    fn the_diode_of_a_buck_converter_is_one_finding_with_its_page() {
        let diode = "[[part.circuit.diode]]\nfrom = \"VOUT\"\nto = \"VIN\"\ndoc = \"D p. 2\"\n";
        let found = one(module(BUCK, diode));
        assert_eq!(
            found.fingerprint_names(),
            "BKF-4:net +3V3_A|net +5V_A|part U1"
        );
        assert!(
            format!("{:?}", found.facts).contains("D p. 2"),
            "{found:#?}"
        );
        assert!(!is_estimate(&found), "{found:#?}");
    }

    #[test]
    fn a_statement_that_a_buck_converter_blocks_ends_only_what_is_not_sure() {
        let keys = format!("{BUCK}\nreverse_blocked = {{ is = true, doc = \"D p. 4\" }}");
        let diode = "[[part.circuit.diode]]\nfrom = \"VOUT\"\nto = \"VIN\"\ndoc = \"D p. 2\"\n";
        let figure = format!("{diode}from_figure = true\n");
        assert_eq!(module(&keys, &figure), []);
        one(module(&keys, diode));
        // Without the statement the block diagram is all there is
        assert!(is_estimate(&one(module(BUCK, &figure))));
    }

    #[test]
    fn a_sure_diode_is_not_mixed_with_one_that_nobody_knows_of() {
        // Q1 and U1 side by side: the MOSFET has its body diode, and the circuit of U1 does not say what is left
        let circuit = "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"VINT\", \"VBUS\"]\n\
                       on = { high = [\"EN\"] }\ndoc = \"D p. 2\"\n";
        let pins = ["VINT", "VBUS", "EN", "GND"];
        let rows: [Row; 5] = [
            port!("J1", "+5V_A"),
            port!("J2", "+5V_B"),
            (
                "U1",
                "Power:OWN1",
                "OWN1",
                &[
                    ("VINT", P, "+5V_A"),
                    ("VBUS", P, "+5V_B"),
                    ("EN", "input", "/EN"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            (
                "Q1",
                "Device:Q_PMOS_GSD",
                "Q_PMOS_GSD",
                &[("G", "input", "/EN"), ("S", P, "+5V_A"), ("D", P, "+5V_B")],
            ),
            mcu!("U2", "+5V_A", "/EN"),
        ];
        let file = own(&pins, "class = \"load switch\"", circuit);
        let found = found(&super::Bkf4, &rows, &without(1), &file);
        let mut seen: Vec<(&str, bool)> = found
            .iter()
            .map(|f| (f.fingerprint_names(), is_estimate(f)))
            .collect();
        seen.sort_unstable();
        assert_eq!(
            seen,
            [("BKF-4:net +5V_A|net +5V_B|part Q1", false), (FED, true)]
        );
    }
}
