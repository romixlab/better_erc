//! `PAS-1` Passive does not meet the datasheet's selection for its pin

use crate::meta::*;
use crate::required::{Case, selections};
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::calc::leakage::worst;
use erc_analysis::passive_tech::Stated;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::part_data::Selection;
use erc_model::passive::{ParamKind, PassiveParam, PassiveValue};
use erc_model::{PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Pas1;

static META: CheckMeta = CheckMeta {
    id: "PAS-1",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        // Not PassiveTech: a stated voltage alone settles a selection on it. A note names the parts with
        // too little known.
        Need::PartDb,
    ],
    overlaps: &["DEC-5", "RAIL-8"],
    params: &[],
};

/// A passive that does not meet a selection
struct Miss<'c> {
    part: PartId,
    selection: &'c Selection,
    /// What it is instead (`Y5V`, `0.5 Ω`)
    has: String,
    /// The field of the order code, where the part has several
    mpn: Option<String>,
    source: Provenance,
}

impl Check for Pas1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins whose datasheet says what kind of part they take: a finding where every part fitted there is known to
    /// be of another kind. One of the right kind beside others is enough. A note names the parts at whose pins too
    /// little is known to tell.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let selections = selections(cx);
        note_undecided(cx, &selections);
        selections
            .iter()
            .filter_map(|(case, parts)| {
                let misses = misses(cx, case, parts);
                (!misses.is_empty()).then(|| finding(cx, case, &misses))
            })
            .collect()
    }
}

/// Notes the parts with a selection that no passive at the pin is known to meet and that one with too little known
/// may meet
fn note_undecided(cx: &Ctx, selections: &[(Case, Vec<PartId>)]) {
    let mut at: BTreeSet<PartId> = BTreeSet::new();
    let mut params: BTreeSet<&str> = BTreeSet::new();
    for (case, parts) in selections {
        for selection in &case.required.select {
            let met: Vec<Option<bool>> = parts.iter().map(|p| meets(cx, *p, selection)).collect();
            if met.contains(&None)
                && !met.contains(&Some(true))
                && !judged_elsewhere(cx, case, selection, parts)
            {
                at.insert(case.part);
                params.insert(selection.param.name());
            }
        }
    }
    if at.is_empty() {
        return;
    }
    let params: Vec<String> = params.iter().map(|p| p.replace('_', " ")).collect();
    cx.note(format!(
        "PAS-1: too little is known of the passives at {} to compare them with the datasheet ({}): add their MPN fields, or state it on the parts",
        designators(cx, at),
        and_list(&params)
    ));
}

/// Whether a part meets the selection with each of its order codes; `None` when nothing tells
fn meets(cx: &Ctx, part: PartId, selection: &Selection) -> Option<bool> {
    let passive = cx.passive_tech().get(part)?;
    let nominal = passive.number(passive.kind.main_value());
    let met: Vec<Option<bool>> = passive
        .each(selection.param)
        .into_iter()
        .map(|stated| selection.met_by(stated?.value(), nominal))
        .collect();
    if met.contains(&Some(false)) {
        Some(false)
    } else {
        (!met.contains(&None)).then_some(true)
    }
}

/// The capacitors whose dielectric this check reports, which `PAS-11` leaves to it
pub(super) fn wrong_dielectrics(cx: &Ctx) -> BTreeSet<PartId> {
    selections(cx)
        .iter()
        .flat_map(|(case, parts)| misses(cx, case, parts))
        .filter(|miss| miss.selection.param == PassiveParam::Dielectric)
        .map(|miss| miss.part)
        .collect()
}

/// How the parts at a pin fail its selections, for each selection that none of them meets. On a rail with capacitors
/// of other parts, only those that serve the part of the case are named, where the roles tell.
fn misses<'c>(cx: &Ctx, case: &Case<'c>, parts: &[PartId]) -> Vec<Miss<'c>> {
    let serving: BTreeSet<PartId> = parts
        .iter()
        .copied()
        .filter(|part| serves(cx, *part, case))
        .collect();
    case.required
        .select
        .iter()
        .filter(|s| !judged_elsewhere(cx, case, s, parts))
        .filter_map(|s| {
            parts
                .iter()
                .map(|part| miss(cx, *part, s))
                .collect::<Option<Vec<Miss>>>()
        })
        .flatten()
        .filter(|miss| serving.is_empty() || serving.contains(&miss.part))
        .collect()
}

/// Whether a role of a passive is one at the part of the case
fn serves(cx: &Ctx, passive: PartId, case: &Case) -> bool {
    cx.passive_roles().get(passive).iter().any(|role| {
        role.value.part == Some(case.part)
            || role.value.serves.iter().any(|p| case.pins.contains(p))
    })
}

/// Whether another check judges this parameter: leakage (`PAS-2`, `PAS-3`), a temperature coefficient (`PAS-22`), the
/// series resistance at a regulator's output (`RAIL-8`), what only a vibrating or audible board asks for (`PAS-8`)
fn judged_elsewhere(cx: &Ctx, case: &Case, selection: &Selection, parts: &[PartId]) -> bool {
    match selection.param {
        _ if selection.intent.is_some() => true,
        PassiveParam::Leakage | PassiveParam::Tcr => true,
        PassiveParam::Esr => {
            cx.classes().get(case.part).is_regulator()
                && case
                    .pins
                    .iter()
                    .any(|p| cx.pins().what(*p) == Some(PinUse::PowerOutput))
        }
        // The technology at a pin with a small current is asked for because of the leakage
        PassiveParam::Technology => {
            let small_current = super::pas_leak::nodes(cx)
                .iter()
                .any(|node| case.pins.iter().any(|p| node.pins.contains(p)));
            let leakage_known = |part: &PartId| {
                cx.passive_tech()
                    .get(*part)
                    .is_some_and(|passive| worst(passive, None, 1.0, 25.0).is_some())
            };
            small_current && parts.iter().any(leakage_known)
        }
        _ => false,
    }
}

/// How a part fails the selection, with the first of its order codes that does; `None` when all meet it or nothing
/// tells
fn miss<'c>(cx: &Ctx, part: PartId, selection: &'c Selection) -> Option<Miss<'c>> {
    let passive = cx.passive_tech().get(part)?;
    let nominal = passive.number(passive.kind.main_value());
    let stated = passive
        .each(selection.param)
        .into_iter()
        .flatten()
        .find(|s| selection.met_by(s.value(), nominal) == Some(false))?;
    Some(Miss {
        part,
        selection,
        has: shown(stated),
        mpn: stated.mpn.clone().filter(|_| passive.mpns.len() > 1),
        source: stated.fact.source.clone(),
    })
}

/// `Y5V`, `wet aluminium electrolytic`, `120 mΩ`
fn shown(stated: &Stated) -> String {
    if let Some(technology) = stated.technology() {
        return technology.describe().to_owned();
    }
    match (stated.param.kind(), stated.value()) {
        (ParamKind::Number(unit), PassiveValue::Number(n)) => quantity(*n, unit),
        (_, value) => value.to_string(),
    }
}

/// `70 mΩ`, `6.3 V`, `25 ppm/K`: a number without the noise of its arithmetic
fn quantity(n: f64, unit: &str) -> String {
    let si = match unit {
        "Ω" => Unit::Ohm,
        "F" => Unit::Farad,
        "H" => Unit::Henry,
        "V" => Unit::Volt,
        "A" => Unit::Ampere,
        "Hz" => Unit::Hertz,
        "W" => Unit::Watt,
        _ => {
            let n = (n * 1e6).round() / 1e6;
            return format!("{n} {unit}").trim_end().to_owned();
        }
    };
    format_si(n, si)
}

/// A parameter as a reader calls it, with its article
fn param_words(param: PassiveParam) -> String {
    match param {
        PassiveParam::Dcr => "a DC resistance".to_owned(),
        PassiveParam::Esr => "a series resistance (ESR)".to_owned(),
        PassiveParam::Tcr => "a temperature coefficient".to_owned(),
        PassiveParam::Isat => "a saturation current".to_owned(),
        _ => {
            let name = param.name().replace('_', " ");
            let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!("{article} {name}")
        }
    }
}

/// `a DC resistance of at most 70 mΩ`, `a dielectric that is not class 3`: what a selection asks for
fn asked(selection: &Selection) -> String {
    let what = param_words(selection.param);
    let unit = match selection.param.kind() {
        ParamKind::Number(unit) => unit,
        ParamKind::Band if selection.param == PassiveParam::Tolerance => "%",
        ParamKind::Band => "ppm/K",
        _ => "",
    };
    let q = |n: f64| quantity(n, unit);
    match (selection.min, selection.max) {
        (Some(min), Some(max)) => format!("{what} of {} to {}", q(min), q(max)),
        (Some(min), None) => format!("{what} of at least {}", q(min)),
        (None, Some(max)) => format!("{what} of at most {}", q(max)),
        (None, None) => format!("{what} that is {}", selection.wanted()),
    }
}

fn finding(cx: &Ctx, case: &Case, misses: &[Miss]) -> Finding {
    let b = cx.board();
    let pin = case.pin_text(cx);
    let mut f = case.finding(cx, &META);
    // Each sentence of the datasheet once, with all that it asks for
    let mut said: Vec<(String, Vec<String>)> = Vec::new();
    for miss in misses {
        let who = &b.part(miss.part).designator;
        let code = miss
            .mpn
            .as_ref()
            .map_or_else(String::new, |mpn| format!(" ({mpn})"));
        let param = miss.selection.param.name().replace('_', " ");
        f = f
            .part(miss.part)
            .fact(
                format!("{who} {param}{code}"),
                &miss.has,
                miss.source.clone(),
            )
            .input(format!("{who}.{param}"), &miss.has);
        let asked = asked(miss.selection);
        let quote = format!("\"{}\" ({})", miss.selection.says, miss.selection.doc);
        match said.iter_mut().find(|(q, _)| *q == quote) {
            Some((_, wants)) if wants.contains(&asked) => {}
            Some((_, wants)) => wants.push(asked),
            None => said.push((quote, vec![asked])),
        }
    }
    let said: Vec<String> = said
        .iter()
        .map(|(quote, wants)| format!("{}; the datasheet says {quote}", wants.join(" and ")))
        .collect();
    let first = &misses[0];
    let have: Vec<&str> = {
        let mut have: Vec<&str> = misses.iter().map(|m| m.has.as_str()).collect();
        have.dedup();
        have
    };
    let f = f.message(format!(
        "{} at {pin}: {}, where the pin takes {}",
        designators(cx, misses.iter().map(|m| m.part)),
        have.join(", "),
        said.join("; "),
    ));
    let only_recommended = misses.iter().all(|m| m.selection.prefer);
    let f = if only_recommended {
        f.severity(Severity::Suggestion)
    } else {
        f
    };
    f.fix(format!(
        "a part with {}, or a waiver that says why the datasheet's condition does not hold here",
        asked(first.selection)
    ))
    .build()
}

inventory::submit!(Registered(&Pas1));

#[cfg(test)]
mod tests {
    use crate::Severity;
    use crate::testing::{Row, netlist, report_with, with_lock};

    #[test]
    fn kinds_the_datasheets_ask_for() {
        // U1's output has a Y5V capacitor alone, U4's bootstrap capacitor is Y5V, and the second order code of C7 at
        // U6 is Y5V. Right: X7R at U2, an X7R beside a Y5V one at U3, and U5's capacitor says nothing of its kind
        let found = crate::testing::fingerprints(&super::Pas1, "pas-1_datasheet_kind");
        assert_eq!(
            found,
            [
                "PAS-1:part C1|pin U1.1",
                "PAS-1:part C5|pin U4.1",
                "PAS-1:part C7|pin U6.1",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn capacitors_of_other_parts_on_the_rail() {
        // C1 is at the output of U1; C3 and C4 decouple other parts on the same rail and are left to PAS-11
        let found = crate::testing::fingerprints(&super::Pas1, "pas-11_class_3_capacitors");
        assert_eq!(found, ["PAS-1:part C1|pin U1.5"], "{found:?}");
    }

    /// The findings on a board of one chip with one capacitor: the fingerprint and the message
    fn one_capacitor(chip: Row, value: &str, nets: [&str; 2]) -> Vec<String> {
        let pins = nets.map(|net| ("~", "passive", net));
        let design = netlist(&[chip, ("C1", "Device:C", value, &pins)]);
        let opts = crate::RunOptions::default();
        let report = crate::run_with(&[&super::Pas1], &design, &opts).unwrap();
        let found = report.findings.iter();
        found
            .map(|f| format!("{}: {}", f.fingerprint_names(), f.message))
            .collect()
    }

    #[test]
    fn a_board_where_no_passive_has_a_role() {
        // Nothing tells the role of a capacitor at VBIAS, and the datasheet still asks for 35 V there
        let chip: Row = (
            "U1",
            "Interface_USB:TPD6S300A",
            "TPD6S300ARUKR",
            &[
                ("VPWR", "power_in", "+3V3"),
                ("GND", "power_in", "GND"),
                ("VBIAS", "passive", "/BIAS"),
            ],
        );
        let found = one_capacitor(chip, "100n 16V X7R", ["/BIAS", "GND"]);
        let [found] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert!(found.starts_with("PAS-1:part C1|pin U1.3: "), "{found}");
        let found = one_capacitor(chip, "100n 50V X7R", ["/BIAS", "GND"]);
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn a_rated_voltage_alone() {
        // Nothing says what the capacitor is made of. Its voltage settles the selection at VBIAS; without one a note
        // names U1
        let pins: &[(&str, &str, &str)] = &[
            ("VPWR", "power_in", "+3V3"),
            ("GND", "power_in", "GND"),
            ("VBIAS", "passive", "/BIAS"),
        ];
        let chip: Row = ("U1", "Interface_USB:TPD6S300A", "TPD6S300ARUKR", pins);
        let found = one_capacitor(chip, "100n 16V", ["/BIAS", "GND"]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("a rated voltage of at least 35 V"),
            "{found:?}"
        );
        let notes = |value| {
            let capacitor: Row = (
                "C1",
                "Device:C",
                value,
                &[("~", "passive", "/BIAS"), ("~", "passive", "GND")],
            );
            let design = netlist(&[chip, capacitor]);
            let opts = crate::RunOptions::default();
            let report = crate::run_with(&[&super::Pas1], &design, &opts).unwrap();
            assert!(report.findings.is_empty(), "{:?}", report.findings);
            let of_check = report.notes.iter().map(|n| n.message.clone());
            of_check
                .filter(|m| m.starts_with("PAS-1: "))
                .collect::<Vec<_>>()
        };
        let unknown = notes("100n");
        assert_eq!(unknown.len(), 1, "{unknown:?}");
        assert!(unknown[0].contains("at U1 "), "{unknown:?}");
        assert!(unknown[0].contains("rated voltage"), "{unknown:?}");
        assert!(
            !notes("100n 50V")
                .iter()
                .any(|n| n.contains("rated voltage"))
        );
    }

    #[test]
    fn a_sentence_of_the_datasheet_once() {
        // One sentence asks for a ceramic capacitor and for 16 V
        let chip: Row = (
            "U1",
            "Regulator_Switching:LM61460",
            "LM61460AASQRJRRQ1",
            &[
                ("VIN", "power_in", "+12V"),
                ("PGND", "power_in", "GND"),
                ("VCC", "power_out", "/VCC"),
                ("AGND", "power_in", "GND"),
            ],
        );
        let found = one_capacitor(chip, "1u 10V tantalum", ["/VCC", "GND"]);
        let [found] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert_eq!(found.matches("the datasheet says").count(), 1, "{found}");
        assert!(
            found.contains(" and a rated voltage of at least 16 V; "),
            "{found}"
        );
    }

    #[test]
    fn numbers_in_words() {
        assert_eq!(super::quantity(6.300000000000001, "V"), "6.3 V");
        assert_eq!(super::quantity(0.07, "Ω"), "70 mΩ");
        assert_eq!(super::quantity(25.0, "ppm/K"), "25 ppm/K");
        assert_eq!(super::quantity(2.0, ""), "2");
    }

    #[test]
    fn parts_around_converters() {
        // L1 has 120 mΩ where U1's datasheet recommends less than 70 mΩ, C34 at U3's VCC is rated for 10 V and C51 at
        // U5's VBIAS for 16 V. Right: L2 with 45 mΩ, C44 with 25 V, C61 with 50 V; nothing is known of L3 and L4
        let sch = "pas-1_converter_parts";
        let report = report_with(&super::Pas1, sch, &with_lock(sch));
        let mut found: Vec<(&str, Severity)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint_names(), f.severity))
            .collect();
        found.sort_by_key(|(name, _)| *name);
        let says = |text: &str| report.findings.iter().any(|f| f.message.contains(text));
        assert!(says("where the pin takes a DC resistance of at most 70 mΩ"));
        assert!(says("where the pin takes a rated voltage of at least 35 V"));
        assert_eq!(
            found,
            [
                ("PAS-1:part C34|pin U3.6", Severity::Warning),
                ("PAS-1:part C51|pin U5.3", Severity::Warning),
                ("PAS-1:part L1|pin U1.3", Severity::Suggestion),
            ],
            "{found:?}"
        );
    }
}
