//! `BKF-5` Backfeed through an LDO

use super::bkf_4_reverse::{backfed, finding, stated};
use super::circuit_paths::{InnerWay, is_known_blocked, passing};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::inner::Kind;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::Provenance;
use std::collections::BTreeSet;

pub struct Bkf5;

static META: CheckMeta = CheckMeta {
    id: "BKF-5",
    category: "BKF",
    severity: Severity::Warning,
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

const FIX: &str = "an LDO that blocks reverse current, a Schottky diode in series with its output, or a switch that takes the other source off together with the input";

/// What holds for a regulator that nothing is known of
const ASSUMED: &str = "the pass transistor of an LDO has a body diode";

impl Check for Bkf5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The linear regulators whose input is off in a power state that has their output on, with something else on the
    /// input rail. One that blocks reverse current by its part data or its circuit is left out; one that neither says
    /// anything of is taken to have a body diode, and the finding is an estimate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Linear)
            .filter_map(|c| through(cx, c))
            .collect()
    }
}

fn through(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let (input, output) = (c.power_input?, c.output?);
    let data = cx
        .part_data()
        .get(c.part)
        .and_then(|entry| entry.data.reverse_blocked.as_ref());
    let is_blocked = data.is_some_and(|blocked| blocked.is);
    if is_blocked && !cx.conduction().inner.parts.contains(&c.part) {
        return None;
    }
    let mut fed = backfed(cx, c.part, input, output)?;
    let mut way = format!(
        "the pass transistor of {}",
        cx.board().part(c.part).designator
    );
    // A statement that it blocks goes before what is not sure of the circuit, and not before a diode in it
    let is_own = |w: &InnerWay| {
        w.part == c.part
            && matches!(w.inner.kind, Kind::Diode | Kind::Contact)
            && (!is_blocked || w.is_sure())
    };
    let inner = passing(cx, (output, input), &fed.why.value, &is_own);
    let first = inner.as_ref().and_then(|p| Some((p, p.ways.first()?)));
    let source = match (first, data) {
        (Some((inner, first)), _) => {
            way += &inner.in_state(&fed.why.value);
            inner.narrow(&mut fed.why.value);
            first.source(cx)
        }
        (None, Some(blocked)) if blocked.is => return None,
        (None, Some(passes)) => stated(passes),
        (None, None) if is_known_blocked(cx, c.part, (output, input)) => return None,
        (None, None) => Provenance::Assumed {
            rule: ASSUMED.to_owned(),
        },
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

inventory::submit!(Registered(&Bkf5));

#[cfg(test)]
mod tests {
    use crate::bkf::circuit_paths::bench::*;
    use crate::testing::Row;
    use crate::{Check, Finding};

    /// A regulator with this circuit from +5V_A to +3V3_A, which D1 holds up from the port J2 while J1 is absent
    fn live_output(check: &'static dyn Check, circuit: &str) -> Vec<Finding> {
        enabled_by("+5V_A", check, circuit)
    }

    /// The same with `EN` on the net `enable`: U2 drives `/EN`
    fn enabled_by(enable: &str, check: &'static dyn Check, circuit: &str) -> Vec<Finding> {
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
                "Regulator_Linear:OWN1",
                "OWN1",
                &[
                    ("IN", "power_in", "+5V_A"),
                    ("GND", "power_in", "GND"),
                    ("EN", "input", enable),
                    ("OUT", "power_out", "+3V3_A"),
                ],
            ),
            mcu!("U2", "+3V3_A", "/EN"),
        ];
        let file = own(&["IN", "GND", "EN", "OUT"], "", circuit);
        found(check, &rows, &without(1), &file)
    }

    const DIODE: &str = "[[part.circuit.diode]]\nfrom = \"OUT\"\nto = \"IN\"\ndoc = \"D p. 2\"\n";

    #[test]
    fn the_diode_of_the_circuit_is_the_source() {
        let found = one(live_output(&super::Bkf5, DIODE));
        assert_eq!(
            found.fingerprint_names(),
            "BKF-5:net +3V3_A|net +5V_A|part U1"
        );
        let facts = format!("{:?}", found.facts);
        assert!(facts.contains("D p. 2"), "{facts}");
        assert!(!facts.contains(super::ASSUMED), "{facts}");
        // One cause, one finding
        assert_eq!(live_output(&crate::bkf::bkf_4::Bkf4, DIODE), []);
        assert_eq!(live_output(&crate::bkf::bkf_6::Bkf6, DIODE), []);
    }

    #[test]
    fn a_switch_that_blocks_ends_the_way_back() {
        let circuit = "[[part.circuit.switch]]\nbetween = [\"IN\", \"OUT\"]\non = { high = [\"EN\"] }\n\
                       off = \"blocks\"\ndoc = \"D p. 2\"\n";
        assert_eq!(live_output(&super::Bkf5, circuit), []);
        // A diode beside it does not block, whatever the enable is tied to: the input, the output, a pin
        let both = format!("{circuit}{DIODE}");
        for enable in ["+5V_A", "+3V3_A", "/EN"] {
            let found = one(enabled_by(enable, &super::Bkf5, &both));
            let facts = format!("{:?}", found.facts);
            assert!(facts.contains("D p. 2"), "{enable}: {found:#?}");
            assert!(!is_estimate(&found), "{enable}: {found:#?}");
        }
    }

    #[test]
    fn the_diode_of_a_tlv702_is_one_finding() {
        // SLVSAG6D section 7.3.1 p. 11: the body diode from OUT to IN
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
                "Regulator_Linear:TLV70233_SOT23-5",
                "TLV70233DBVR",
                &[
                    ("IN", "power_in", "+5V_A"),
                    ("GND", "power_in", "GND"),
                    ("EN", "input", "+5V_A"),
                    ("NC", "no_connect", "NC"),
                    ("OUT", "power_out", "+3V3_A"),
                ],
            ),
            mcu!("U2", "+3V3_A", "/A"),
        ];
        let by = |check: &'static dyn Check| found(check, &rows, &without(1), "");
        let ldo = one(by(&super::Bkf5));
        assert_eq!(
            ldo.fingerprint_names(),
            "BKF-5:net +3V3_A|net +5V_A|part U1"
        );
        assert!(format!("{:?}", ldo.facts).contains("p. 11"), "{ldo:#?}");
        assert_eq!(by(&crate::bkf::bkf_4::Bkf4), []);
        assert_eq!(by(&crate::bkf::bkf_6::Bkf6), []);
    }

    #[test]
    fn a_circuit_that_says_nothing_of_the_way_back_is_no_proof() {
        let discharge = "[[part.circuit.resistor]]\nbetween = [\"OUT\", \"GND\"]\nohms = { typ = 120.0 }\n\
                         on = { low = [\"EN\"] }\ndoc = \"D p. 2\"\n";
        let found = one(live_output(&super::Bkf5, discharge));
        let facts = format!("{:?}", found.facts);
        assert!(
            is_estimate(&found) && facts.contains(super::ASSUMED),
            "{facts}"
        );
    }

    #[test]
    fn regulators_with_a_live_output() {
        // D1 and D2 hold the outputs of U1 (its data says that it passes current back) and U2 (no data) up while the
        // connector at their input is absent. Right: U3 (no other source), U4 (nothing but U4 behind the diode at its
        // input), U5 (a diode at its output)
        let found = crate::testing::fingerprints(&super::Bkf5, "bkf-5_ldo_live_output");
        assert_eq!(
            found,
            [
                "BKF-5:net +3V3_A|net +5V_A|part U1",
                "BKF-5:net +3V3_B|net +5V_B|part U2",
            ],
            "{found:?}"
        );
    }
}
