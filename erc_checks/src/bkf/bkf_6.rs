//! `BKF-6` Backfeed through a structure inside an IC

use super::bkf_1::OFF_CURRENT_MAX;
use super::bkf_4_reverse::{Backfed, backfed, finding};
use super::circuit_paths::{InnerWay, Judge, Passing, held_up, judge, passing};
use crate::meta::*;
use crate::short::short_9::forward_biased;
use crate::text::designators;
use crate::{Confidence, Ctx, Finding};
use erc_analysis::conduction::Edge;
use erc_analysis::conduction::inner::{InnerEdge, Kind};
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf6;

static META: CheckMeta = CheckMeta {
    id: "BKF-6",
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
    params: &[OFF_CURRENT_MAX],
};

const FIX: &str = "both supplies of the part switched together, the one that feeds the other never on alone, or a switch that blocks both ways in the supply that is fed";

impl Check for Bkf6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts whose circuit joins two of their supplies by a diode, a switch or a resistor, with the one supply on
    /// while the other is off and something else on the latter, or by a switch that stays closed and holds the one up
    /// from the other: one finding for each pair of rails. The switches of `BKF-4` and the regulators of `BKF-5` are
    /// left out, and so are a diode that conducts with both supplies on, which is `SHORT-9`'s, and the clamp diode of a
    /// signal pin on a rail, which is `BKF-7`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let found = joined(cx).into_iter().filter_map(|((on, off), ways)| {
            through(cx, (on, off), &ways.parts).or_else(|| {
                let (fed, held) = held_up(cx, &ways.switches, (on, off))?;
                report(cx, fed, &held)
            })
        });
        let mut found: Vec<Finding> = found.collect();
        // What passes both ways is one cause, whichever rail is off
        found.sort_by_key(|f| f.confidence == Confidence::Estimate);
        let mut seen = BTreeSet::new();
        found.retain(|f| seen.insert(f.fingerprint_names().to_owned()));
        found
    }
}

/// What joins two rails
#[derive(Default)]
struct Ways {
    parts: BTreeSet<PartId>,
    /// The switches among them, as indices into the edges of the conduction graph
    switches: BTreeSet<usize>,
}

/// Whether a way goes from supply to supply, and not from a signal pin that is tied to a rail. A pin of no known use may
/// be a supply. A switch may also be that of two signal terminals with a rail on each, which no other check judges.
fn is_of_supplies(cx: &Ctx, edge: &Edge, inner: &InnerEdge) -> bool {
    let mut pins = [edge.pins.0, edge.pins.1].into_iter();
    pins.all(|pin| match cx.pins().what(pin) {
        // A translator has a side at its reference
        None
        | Some(
            PinUse::Supply | PinUse::PowerOutput | PinUse::InternalSupply | PinUse::Reference,
        ) => true,
        Some(PinUse::Channel) => inner.kind == Kind::Contact,
        Some(_) => false,
    })
}

/// The ways between two rails, by the net that a current comes from and the one it goes to
fn joined(cx: &Ctx) -> BTreeMap<(NetId, NetId), Ways> {
    let mut out: BTreeMap<(NetId, NetId), Ways> = BTreeMap::new();
    let conduction = cx.conduction();
    for (i, inner) in &conduction.inner.edges {
        let edge = &conduction.edges[*i];
        let is_judged = edge.a != edge.b
            && cx.power().is_rail(edge.a)
            && cx.power().is_rail(edge.b)
            && matches!(inner.kind, Kind::Contact | Kind::Resistor | Kind::Diode)
            && is_of_supplies(cx, edge, inner)
            && judge(cx, edge) == Judge::Structure
            && forward_biased(cx, edge).is_none();
        if !is_judged {
            continue;
        }
        let mut nets = vec![(edge.a, edge.b)];
        if inner.kind != Kind::Diode {
            nets.push((edge.b, edge.a));
        }
        for nets in nets {
            let ways = out.entry(nets).or_default();
            ways.parts.insert(edge.part);
            if inner.kind == Kind::Contact {
                ways.switches.insert(*i);
            }
        }
    }
    out
}

fn through(cx: &Ctx, (on, off): (NetId, NetId), parts: &BTreeSet<PartId>) -> Option<Finding> {
    let fed = backfed(cx, *parts.first()?, off, on)?;
    let is_own = |w: &InnerWay| parts.contains(&w.part) && feeds(cx, on, w.inner);
    let inner = passing(cx, (on, off), &fed.why.value, &is_own)?;
    report(cx, fed, &inner)
}

fn report(cx: &Ctx, mut fed: Backfed, inner: &Passing) -> Option<Finding> {
    // What is sure is not mixed with what is not: one finding has one certainty
    let is_sure = inner.ways.first()?.is_sure();
    let ways: Vec<&InnerWay> = inner
        .ways
        .iter()
        .filter(|w| w.is_sure() == is_sure)
        .collect();
    let first = ways.first()?;
    let parts: BTreeSet<PartId> = ways.iter().map(|w| w.part).collect();
    let what = match first.inner.kind {
        Kind::Diode => "the diode",
        Kind::Resistor => "the resistor",
        _ => "the switch",
    };
    let way = format!(
        "{what} between two supplies inside {}{}",
        designators(cx, parts.iter().copied()),
        inner.in_state(&fed.why.value),
    );
    inner.narrow(&mut fed.why.value);
    Some(finding(
        cx,
        &META,
        &parts,
        &fed,
        (way.as_str(), first.source(cx)),
        FIX,
    ))
}

/// Whether a way may let more through from `on` into a rail at 0 V than counts as no backfeed. Only a known resistance
/// and voltage say that it does not.
fn feeds(cx: &Ctx, on: NetId, inner: &InnerEdge) -> bool {
    if inner.kind == Kind::Diode {
        return true;
    }
    let ohms = inner.ohms.as_ref().and_then(|o| o.min.or(o.typ));
    let (Some(ohms), Some(volts)) = (ohms, cx.power_tree().volts(on)) else {
        return true;
    };
    volts > ohms * cx.param(&META, OFF_CURRENT_MAX.name)
}

inventory::submit!(Registered(&Bkf6));

#[cfg(test)]
mod tests {
    use crate::Finding;
    use crate::bkf::circuit_paths::bench::*;
    use crate::testing::Row;

    /// A chip with this circuit on the ports J1 (VCCA) and J2 (VCCB), a load on each, while a port is absent
    fn two_supplies(circuit: &str, absent: u8) -> Vec<Finding> {
        between("+5V_A", "+5V_B", circuit, absent)
    }

    fn between(a: &str, b: &str, circuit: &str, absent: u8) -> Vec<Finding> {
        with_enable("GND", (a, b), circuit, &without(absent))
    }

    /// The same with `OE` on the net `enable`: U2 drives `/A`
    fn with_enable(
        enable: &str,
        (a, b): (&str, &str),
        circuit: &str,
        project: &str,
    ) -> Vec<Finding> {
        let rows: [Row; 5] = [
            port!("J1", a),
            port!("J2", b),
            (
                "U1",
                "Interface:OWN1",
                "OWN1",
                &[
                    ("VCCA", "power_in", a),
                    ("VCCB", "power_in", b),
                    ("OE", "input", enable),
                    ("GND", "power_in", "GND"),
                ],
            ),
            mcu!("U2", a, "/A"),
            mcu!("U3", b, "/B"),
        ];
        let file = own(&["VCCA", "VCCB", "OE", "GND"], "", circuit);
        found(&super::Bkf6, &rows, project, &file)
    }

    const DIODE: &str =
        "[[part.circuit.diode]]\nfrom = \"VCCA\"\nto = \"VCCB\"\ndoc = \"D p. 2\"\n";
    const FED: &str = "BKF-6:net +5V_A|net +5V_B|part U1";

    #[test]
    fn the_references_of_a_translator_join_its_two_rails() {
        // U1 has VREF_B and EN straight on +3V3. Right: U2, with 200 kΩ in front of them.
        let found = crate::testing::fingerprints(&super::Bkf6, "bkf-6_translator_references");
        assert_eq!(found, ["BKF-6:net +1V8|net +3V3|part U1"], "{found:?}");
    }

    #[test]
    fn a_diode_between_two_supplies_feeds_one_way() {
        let found = one(two_supplies(DIODE, 2));
        assert_eq!(found.fingerprint_names(), FED);
        assert!(
            found
                .message
                .contains("+5V_A feeds +5V_B through the diode between two supplies inside U1"),
            "{}",
            found.message
        );
        assert!(
            format!("{:?}", found.facts).contains("D p. 2"),
            "{found:#?}"
        );
        assert!(!is_estimate(&found), "{found:#?}");
        // Against the diode nothing goes
        assert_eq!(two_supplies(DIODE, 1), []);
    }

    #[test]
    fn a_diode_from_a_block_diagram_is_an_estimate() {
        let circuit = format!("{DIODE}from_figure = true\n");
        assert!(is_estimate(&one(two_supplies(&circuit, 2))));
    }

    #[test]
    fn several_ways_between_two_rails_are_one_finding() {
        let circuit = format!(
            "{DIODE}[[part.circuit.resistor]]\nbetween = [\"VCCA\", \"VCCB\"]\nohms = {{ typ = 1000.0 }}\n\
             doc = \"D p. 3\"\n"
        );
        assert_eq!(one(two_supplies(&circuit, 2)).fingerprint_names(), FED);
        // Back only through the resistor: 5 V over 1 kΩ
        let back = one(two_supplies(&circuit, 1));
        assert!(back.message.contains("the resistor between"), "{back:#?}");
    }

    #[test]
    fn a_resistor_that_passes_next_to_nothing_is_left_out() {
        // 5 V over 1 MΩ are 5 µA, and logic with Ioff may leak 100 µA
        let resistor = |ohms: &str| {
            format!(
                "[[part.circuit.resistor]]\nbetween = [\"VCCA\", \"VCCB\"]\n{ohms}\ndoc = \"D p. 3\"\n"
            )
        };
        assert_eq!(two_supplies(&resistor("ohms = { typ = 1e6 }"), 2), []);
        // Without a figure nobody knows that it is small
        one(two_supplies(&resistor(""), 2));
    }

    #[test]
    fn a_switch_counts_only_while_it_may_be_closed() {
        let switch = |rest: &str| {
            format!(
                "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"VCCA\", \"VCCB\"]\n{rest}\ndoc = \"D p. 2\"\n"
            )
        };
        // OE is tied to ground
        let blocks = switch("on = { high = [\"OE\"] }\noff = \"blocks\"");
        assert_eq!(two_supplies(&blocks, 2), []);
        // The circuit does not say what is left while it is open
        let open = one(two_supplies(&switch("on = { high = [\"OE\"] }"), 2));
        assert!(is_estimate(&open), "{open:#?}");
    }

    #[test]
    fn a_diode_that_conducts_with_both_supplies_on_is_another_checks() {
        // 5 V on the anode and 3.3 V on the cathode: SHORT-9
        assert_eq!(between("+5V_A", "+3V3_B", DIODE, 2), []);
    }

    /// A switch between the supplies that is on with OE low
    const CLOSED: &str = "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"VCCA\", \"VCCB\"]\n\
                          on = { low = [\"OE\"] }\noff = \"blocks\"\ndoc = \"D p. 2\"\n";

    #[test]
    fn a_switch_that_stays_closed_joins_two_sources() {
        // OE is tied to ground, so both rails count as on while one of the ports is there
        for absent in [1, 2] {
            let found = one(two_supplies(CLOSED, absent));
            assert_eq!(found.fingerprint_names(), FED);
            assert!(
                found
                    .message
                    .contains("the switch between two supplies inside U1"),
                "{}",
                found.message
            );
            assert!(!is_estimate(&found), "{found:#?}");
        }
        // It passes both ways: with a state for each port it is still one cause
        let both = format!("{}{}", without(1), without(2));
        one(with_enable("GND", ("+5V_A", "+5V_B"), CLOSED, &both));
    }

    #[test]
    fn a_pass_gate_does_not_hold_up_the_rail_of_its_own_gate() {
        // OE and the gate are at VCCA: only VCCB can be held up
        let gate = "[[part.circuit.switch]]\nname = \"S\"\nbetween = [\"VCCA\", \"VCCB\"]\n\
                    on = { high = [\"OE\"] }\noff = \"blocks\"\npasses_up_to = \"OE\"\ndoc = \"D p. 2\"\n";
        let nets = ("+5V_A", "+5V_B");
        assert_eq!(with_enable("+5V_A", nets, gate, &without(1)), []);
        let found = one(with_enable("+5V_A", nets, gate, &without(2)));
        assert_eq!(found.fingerprint_names(), FED);
    }

    #[test]
    fn a_switch_that_a_pin_can_open_is_meant_that_way() {
        let driven = with_enable("/A", ("+5V_A", "+5V_B"), CLOSED, &without(2));
        assert_eq!(driven, []);
    }

    #[test]
    fn a_switch_to_a_rail_without_a_source_of_its_own_is_its_supply() {
        let rows: [Row; 4] = [
            port!("J1", "+5V_A"),
            (
                "U1",
                "Interface:OWN1",
                "OWN1",
                &[
                    ("VCCA", "power_in", "+5V_A"),
                    ("VCCB", "power_in", "+5V_B"),
                    ("OE", "input", "GND"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            mcu!("U2", "+5V_A", "/A"),
            mcu!("U3", "+5V_B", "/B"),
        ];
        let file = own(&["VCCA", "VCCB", "OE", "GND"], "", CLOSED);
        assert_eq!(found(&super::Bkf6, &rows, &without(1), &file), []);
    }

    #[test]
    fn the_clamp_diode_of_a_strapped_pin_is_another_checks() {
        // OE is tied to +5V_A, and its diode to VCCB is BKF-7's
        let clamp = "[[part.circuit.diode]]\nfrom = \"OE\"\nto = \"VCCB\"\ndoc = \"D p. 2\"\n";
        let nets = ("+5V_A", "+5V_B");
        assert_eq!(with_enable("+5V_A", nets, clamp, &without(2)), []);
        // A resistor from it is no way between two supplies either
        let pull = "[[part.circuit.resistor]]\nbetween = [\"OE\", \"VCCB\"]\nohms = { typ = 1000.0 }\n\
                    doc = \"D p. 3\"\n";
        assert_eq!(with_enable("+5V_A", nets, pull, &without(2)), []);
    }
}
