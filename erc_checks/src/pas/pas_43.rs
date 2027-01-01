//! `PAS-43` Resistor, capacitor or inductor that no maker offers

use super::pas_43_highest::{
    CAPACITOR_DOC, Ceramic, INDUCTOR_DOC, RESISTOR_DOC, capacitor, inductor, resistor,
};
use crate::component::SAME_REL;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::package::{CaseSize, Package};
use erc_analysis::passive_tech::{Passive, PassiveKind, Stated};
use erc_analysis::value::format_si;
use erc_model::passive::{DielectricClass, PassiveParam, Technology};
use erc_model::{PartId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Pas43;

static META: CheckMeta = CheckMeta {
    id: "PAS-43",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    // What a capacitor is made of is optional: resistors and inductors are judged without it
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &["BOM-2", "BOM-12"],
    params: &[Param {
        name: "far",
        default: 10.0,
        unit: "",
        doc: "how many times the most that the catalogues have in a case is beyond doubt: below it a part is a candidate",
        choices: &[],
    }],
};

/// How many times the largest capacitance or inductance of the catalogues a part may have: another maker may be a step
/// or two ahead of them. The resistor table holds the high-power series, which nobody is far ahead of.
const AHEAD: f64 = 3.0;

/// What a part asks of its case, and what there is
struct Excess {
    /// What it asks for (`100 µF at 50 V, X7R`)
    asked: String,
    /// The most there is (`470 nF`)
    most: String,
    /// How many times the most it asks for
    times: f64,
    /// The quantity the case limits
    what: &'static str,
    doc: &'static str,
    /// The statements it rests on, each with its name
    facts: Vec<(&'static str, String, Provenance)>,
    /// Whether a guess decides what the part is made of
    guessed: bool,
}

/// A statement about a passive as a fact: its name, its text and where it is from
fn fact(
    name: &'static str,
    stated: Option<&Stated>,
    text: String,
) -> Option<(&'static str, String, Provenance)> {
    Some((name, text, stated?.fact.source.clone()))
}

/// The table for a dielectric code
fn ceramic(code: Option<&str>) -> Ceramic {
    let Some(code) = code else {
        return Ceramic::Any;
    };
    match DielectricClass::of(code) {
        Some(DielectricClass::Class1) => Ceramic::Class1,
        Some(DielectricClass::Class2)
            if matches!(
                code.trim().to_ascii_uppercase().as_bytes(),
                [b'X', b'7'..=b'9', ..]
            ) =>
        {
            Ceramic::To125C
        }
        _ => Ceramic::Any,
    }
}

/// A capacitor that asks for more than its case holds. Only a ceramic one: the tables have no other.
fn too_much_capacitance(passive: &Passive, case: CaseSize, farads: f64) -> Option<Excess> {
    let technology = passive.best(PassiveParam::Technology);
    if !matches!(
        technology.and_then(Stated::technology),
        None | Some(Technology::Mlcc)
    ) {
        return None;
    }
    let dielectric = passive.best(PassiveParam::Dielectric);
    let code = dielectric.and_then(|s| s.value().word());
    let rating = passive.best(PassiveParam::RatedVoltage);
    let volts = rating.and_then(|s| s.value().number()).filter(|v| *v > 0.0);
    let limit = capacitor(case, ceramic(code), volts)?;
    let times = farads / limit;
    if times <= AHEAD * (1.0 + SAME_REL) {
        return None;
    }
    let mut asked = format_si(farads, Unit::Farad);
    if let Some(volts) = volts {
        asked += &format!(" at {}", format_si(volts, Unit::Volt));
    }
    if let Some(code) = code {
        asked += &format!(", {code}");
    }
    let facts = [
        volts.and_then(|v| fact("rated voltage", rating, format_si(v, Unit::Volt))),
        code.and_then(|c| fact("dielectric", dielectric, c.to_owned())),
        technology.and_then(|t| fact("technology", technology, t.value().word()?.to_owned())),
    ];
    Some(Excess {
        asked,
        most: format_si(limit, Unit::Farad),
        times,
        what: "capacitance",
        doc: CAPACITOR_DOC,
        facts: facts.into_iter().flatten().collect(),
        // A dielectric code is a ceramic's
        guessed: code.and_then(DielectricClass::of).is_none()
            && technology.is_none_or(|t| t.fact.source.is_estimate()),
    })
}

/// An inductor that asks for more than its case holds
fn too_much_inductance(case: CaseSize, henries: f64) -> Option<Excess> {
    let limit = inductor(case)?;
    (henries > limit * AHEAD * (1.0 + SAME_REL)).then(|| Excess {
        asked: format_si(henries, Unit::Henry),
        most: format_si(limit, Unit::Henry),
        times: henries / limit,
        what: "inductance",
        doc: INDUCTOR_DOC,
        facts: Vec::new(),
        guessed: false,
    })
}

/// A resistor whose stated power rating no part of its case has
fn too_much_power(passive: &Passive, case: CaseSize, ohms: Option<f64>) -> Option<Excess> {
    let rating = passive.best(PassiveParam::Power)?;
    let watts = rating.value().number()?;
    let limit = resistor(case, ohms)?;
    (watts > limit * (1.0 + SAME_REL)).then(|| Excess {
        asked: format_si(watts, Unit::Watt),
        most: format_si(limit, Unit::Watt),
        times: watts / limit,
        what: "power rating",
        doc: RESISTOR_DOC,
        facts: fact("rated power", Some(rating), format_si(watts, Unit::Watt))
            .into_iter()
            .collect(),
        guessed: false,
    })
}

/// What a fitted part without an order code asks for that its chip case does not hold
fn excess(cx: &Ctx, part: PartId) -> Option<(CaseSize, Excess)> {
    let passive = cx.passive_tech().get(part)?;
    // An order code names a part that exists; `BOM-12` compares it with the value
    if !passive.mpns.is_empty() {
        return None;
    }
    let case = CaseSize::parse(Package::of(cx.board(), part)?.size?)?;
    let value = cx.values().get(part);
    let own = |unit| value.value.filter(|v| *v > 0.0 && value.unit == Some(unit));
    let found = match passive.kind {
        PassiveKind::Capacitor if !is_polarized(cx, part) => {
            too_much_capacitance(passive, case, own(Unit::Farad)?)
        }
        PassiveKind::Inductor => too_much_inductance(case, own(Unit::Henry)?),
        PassiveKind::Resistor => too_much_power(passive, case, own(Unit::Ohm)),
        _ => None,
    };
    Some((case, found?))
}

/// Whether a capacitor is drawn with a positive terminal: no ceramic one
fn is_polarized(cx: &Ctx, part: PartId) -> bool {
    matches!(
        cx.classes().get(part),
        erc_model::PartClass::Capacitor { polarized: true }
    )
}

fn finding(cx: &Ctx, case: CaseSize, excess: &Excess, parts: &[PartId]) -> Finding {
    let far = cx.param(&META, "far");
    let code = case.code();
    let one = parts.len() == 1;
    let mut f = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .message(format!(
            "{} ({}) {} in case size {code}: the catalogues read for this check end at a {} of {} there, and this is {:.1} times as much",
            designators(cx, parts.iter().copied()),
            excess.asked,
            if one { "is" } else { "are" },
            excess.what,
            excess.most,
            excess.times,
        ))
        .fact(
            format!("highest {} in {code}", excess.what),
            &excess.most,
            Provenance::Datasheet {
                doc: excess.doc.to_owned(),
            },
        )
        .input("case", code)
        .input("asked", &excess.asked)
        .input("most", &excess.most);
    for (name, text, source) in &excess.facts {
        f = f.fact(*name, text, source.clone());
    }
    if excess.guessed || excess.times <= far {
        f = f.candidate();
    }
    f.fix("a larger case, a part with lower ratings, or several parts in parallel; or the order code of the part, if there is one")
        .build()
}

impl Check for Pas43 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted chip passive without an order code whose value and ratings are above what the catalogues have in its
    /// case: a warning where it is `far` above, else a candidate. Parts that ask for the same against the same limit
    /// with the same certainty are one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        // The case, what is asked for, the most there is, and whether the rating is guessed
        type Same = (CaseSize, String, String, bool);
        let mut groups: BTreeMap<Same, (Excess, Vec<PartId>)> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            if let Some((case, excess)) = excess(cx, part) {
                let (asked, most) = (excess.asked.clone(), excess.most.clone());
                groups
                    .entry((case, asked, most, excess.guessed))
                    .or_insert_with(|| (excess, Vec::new()))
                    .1
                    .push(part);
            }
        }
        groups
            .iter()
            .map(|((case, ..), (excess, parts))| finding(cx, *case, excess, parts))
            .collect()
    }
}

inventory::submit!(Registered(&Pas43));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints, fingerprints_of, report_with};

    const SCH: &str = "pas-43_parts_that_cannot_exist";
    const SHEET: &str =
        include_str!("../../../test_schematics/sources/pas-43_parts_that_cannot_exist.kicad_sch");

    #[test]
    fn parts_no_catalogue_has() {
        // C1 and C2: 100 µF 50 V X7R in 0402. C3: 10 µF C0G in 0603. L1: 1 mH in 0402. R1: 5 W in 0402. R2: 0.5 W in
        // 0402. C4: 4.7 µF 50 V X7R in 0603. Right: C5 to C8, R3, R4, L2, L3; C9 and R5 have an order code, C10 is
        // drawn polarized, C11 has no chip case, C12 is not fitted
        let found = fingerprints(&Pas43, SCH);
        assert_eq!(
            found,
            [
                "PAS-43:part C1|part C2",
                "PAS-43:part C3",
                "PAS-43:part C4",
                "PAS-43:part L1",
                "PAS-43:part R1",
                "PAS-43:part R2",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn near_the_limit_is_a_candidate() {
        let report = report_with(&Pas43, SCH, &Default::default());
        for f in report.findings.iter().chain(&report.candidates) {
            let near = f.fingerprint.ends_with("C4") || f.fingerprint.ends_with("R2");
            assert_eq!(
                f.confidence == crate::Confidence::Candidate,
                near,
                "{}",
                f.message
            );
        }
    }

    #[test]
    fn a_shunt_has_a_limit_of_its_own() {
        // R1 (10 Ω) and R2 (10 mΩ) get 12 W in 2512, where a shunt may have 10 W and another resistor 3 W
        let mut sheet = SHEET.to_owned();
        for (from, to) in [
            (
                "\"Power\" \"5W\" (at 220 45 0)",
                "\"Power\" \"12W\" (at 220 45 0)",
            ),
            (
                "\"Power\" \"0.5W\" (at 250 45 0)",
                "\"Power\" \"12W\" (at 250 45 0)",
            ),
            ("\"Value\" \"100R\"", "\"Value\" \"10mR\""),
            (
                "R_0402_1005Metric\" (at 220 45 0)",
                "R_2512_6332Metric\" (at 220 45 0)",
            ),
            (
                "R_0402_1005Metric\" (at 250 45 0)",
                "R_2512_6332Metric\" (at 250 45 0)",
            ),
        ] {
            assert!(sheet.contains(from), "{from}");
            sheet = sheet.replace(from, to);
        }
        let found = fingerprints_of(&Pas43, &sheet);
        let resistors: Vec<&String> = found.iter().filter(|f| f.contains("part R")).collect();
        assert_eq!(resistors, ["PAS-43:part R1", "PAS-43:part R2"], "{found:?}");
    }

    #[test]
    fn an_inductor_needs_no_technology() {
        // Nothing but the inductors is left, and nothing says what they are made of
        const SYMBOL: &str = "\n\t(symbol (lib_id ";
        let (head, symbols) = SHEET.split_once(SYMBOL).unwrap();
        let mut sheet = vec![head];
        sheet.extend(
            symbols
                .split(SYMBOL)
                .filter(|s| !s.contains("\"Reference\" \"C") && !s.contains("\"Reference\" \"R")),
        );
        assert_eq!(
            fingerprints_of(&Pas43, &sheet.join(SYMBOL)),
            ["PAS-43:part L1"]
        );
    }

    #[test]
    fn the_table_of_a_dielectric() {
        assert_eq!(ceramic(Some("C0G")), Ceramic::Class1);
        assert_eq!(ceramic(Some("X7R")), Ceramic::To125C);
        assert_eq!(ceramic(Some("X5R")), Ceramic::Any);
        assert_eq!(ceramic(Some("Y5V")), Ceramic::Any);
        assert_eq!(ceramic(None), Ceramic::Any);
    }
}
