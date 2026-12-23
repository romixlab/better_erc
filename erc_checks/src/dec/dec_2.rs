//! `DEC-2` Less capacitance on a rail than the datasheets of its parts ask for

use crate::component::SAME_REL;
use crate::meta::*;
use crate::required::{Case, Found, Owner, across_text, cases, find, joined, least};
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Dec2;

static META: CheckMeta = CheckMeta {
    id: "DEC-2",
    category: "DEC",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "value_share_min",
        default: 0.5,
        unit: "",
        doc: "the share of a typical value that is enough; a minimum of a datasheet holds as it is",
        choices: &[],
    }],
};

/// The supply inputs on one rail whose datasheets ask for capacitors
struct Rail<'c> {
    cases: Vec<Case<'c>>,
    /// The least capacitance that suits them all together, farads
    least: f64,
    capacitors: BTreeSet<PartId>,
    /// What the rail has, farads
    farads: f64,
    /// The capacitors to the ground of the other isolated side, which do not count, each with that ground
    across: Vec<(PartId, NetId)>,
}

impl Check for Dec2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each rail whose capacitors to ground, taken together, are less than what the datasheets of the parts it feeds
    /// ask for at their supply inputs, taken together. A rail without any capacitor is `DEC-1`'s, and one with a
    /// capacitor whose value does not read is not judged. A capacitor to the ground of the other isolated side does
    /// not count; a rail that has no other is `GND-5`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        rails(cx)
            .values()
            .filter(|rail| rail.farads < rail.least * (1.0 - SAME_REL))
            .map(|rail| finding(cx, rail))
            .collect()
    }
}

/// The rails by the nets joined without resistance
fn rails<'c>(cx: &'c Ctx<'_>) -> BTreeMap<BTreeSet<NetId>, Rail<'c>> {
    let share = cx.param(&META, "value_share_min");
    let mut out: BTreeMap<BTreeSet<NetId>, Rail> = BTreeMap::new();
    for case in cases(cx, Owner::Supply) {
        let figure = case.required.value.as_ref();
        let Some(needed) = figure.and_then(|f| least(f, share, false)) else {
            continue;
        };
        let Found::Fitted(fitted) = find(cx, &case) else {
            continue;
        };
        let Some(farads) = fitted.value else {
            continue;
        };
        let nets = joined(cx, case.nets.iter().copied(), false);
        let rail = out.entry(nets).or_insert_with(|| Rail {
            cases: Vec::new(),
            least: 0.0,
            capacitors: fitted.parts.iter().copied().collect(),
            farads,
            across: fitted.across,
        });
        rail.least += needed;
        rail.cases.push(case);
    }
    out
}

fn finding(cx: &Ctx, rail: &Rail) -> Finding {
    let b = cx.board();
    let nets: BTreeSet<NetId> = rail.cases.iter().flat_map(|c| c.nets.clone()).collect();
    let names: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
    let asked: Vec<String> = rail
        .cases
        .iter()
        .map(|case| {
            let value = case.value_text().unwrap_or_default();
            format!("{value} at {}", case.pin_text(cx))
        })
        .collect();
    let has = format_si(rail.farads, Unit::Farad);
    let capacitors = rail.capacitors.iter().copied();
    let (datasheets, ask) = if asked.len() == 1 {
        ("the datasheet", "asks")
    } else {
        ("the datasheets", "ask")
    };
    let mut f = cx
        .finding(&META)
        .nets(nets.iter().copied())
        .related_parts(rail.capacitors.iter().copied())
        .related_parts(rail.across.iter().map(|(part, _)| *part))
        .related_nets(rail.across.iter().map(|(_, net)| *net))
        .message(format!(
            "{} has {has} to ground ({}): {datasheets} {ask} for {}{}",
            and_list(&names),
            designators(cx, capacitors),
            and_list(&asked),
            across_text(cx, &rail.across),
        ))
        .fact(
            "capacitance",
            &has,
            Provenance::Derived {
                rule: "the capacitors from the rail to ground taken together".into(),
            },
        )
        .input("capacitance", &has);
    for case in &rail.cases {
        f = f
            .related_parts([case.part])
            .related_pins(case.pins.iter().copied());
        let (Some(figure), Some(entry)) = (&case.required.value, cx.part_data().get(case.part))
        else {
            continue;
        };
        let value = case.value_text().unwrap_or_default();
        let pins = case.pin_text(cx);
        f = f.input(format!("required at {pins}"), &value).fact(
            format!("required at {pins}"),
            format!("{value} ({})", figure.doc),
            Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        );
    }
    f.fix("the capacitors the datasheet draws at its supply pins, the large one on the rail and 100 nF at each pin")
        .build()
}

inventory::submit!(Registered(&Dec2));

#[cfg(test)]
mod tests {
    #[test]
    fn rails_with_too_little() {
        // +3V3 has 400 nF for the 4.7 µF of the microcontroller U1; +5V_B has 1 µF for two regulators that ask for
        // 1 µF each; +3V3_ISO has its 4.7 µF C14 on GND, the other side of the isolator U11 from its microcontroller
        // U9. Right: +3V3_ISO2 (the same with C17 on GND_ISO), +3V3_A (4.7 µF for U2), +5V_A (1 µF for U3), +3V3_B
        // (no capacitor: DEC-1), +3V3_C (a capacitor without a value), +3V3_D (a part without data)
        let found = crate::testing::fingerprints(&super::Dec2, "dec-2_too_little_on_a_rail");
        assert_eq!(
            found,
            ["DEC-2:net +3V3", "DEC-2:net +3V3_ISO", "DEC-2:net +5V_B"],
            "{found:?}"
        );
    }
}
