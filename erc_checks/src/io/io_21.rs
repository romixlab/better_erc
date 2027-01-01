//! `IO-21` Four-pin push button wired across its joined legs

use super::switches;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::class::SwitchKind;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Io21;

static META: CheckMeta = CheckMeta {
    id: "IO-21",
    category: "IO",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

/// Pairs of legs that are on one side of a square button, whether its maker counts the legs in rows or around it
const SIDES: [[&str; 2]; 2] = [["1", "2"], ["3", "4"]];

/// What a symbol says of a switch whose legs of one side are not one contact: two poles, or a lamp on two legs
const OTHER_LEGS: [&str; 5] = ["dpst", "dpdt", "double pole", "illuminated", "with led"];

/// Whether the description or keywords of the symbol, or the part's own, name one of `words` (lower case)
fn says(cx: &Ctx, part: PartId, words: &[&str]) -> bool {
    let b = cx.board();
    let placed = b.part(part);
    let mut text = placed.field("Description").unwrap_or_default().to_owned();
    if let Some(symbol) = placed.symbol.map(|s| &b.symbols[s.index()]) {
        text = format!("{text}\n{}\n{}", symbol.description, symbol.keywords);
    }
    let text = text.to_lowercase();
    words.iter().any(|word| text.contains(word))
}

/// The legs of a switch with a net, by number
fn legs(cx: &Ctx, switch: PartId) -> BTreeMap<String, (PinId, NetId)> {
    let b = cx.board();
    b.part(switch)
        .pins
        .iter()
        .filter_map(|id| {
            let pin = b.pin(*id);
            let net = pin
                .net
                .filter(|n| !pin.no_connect && b.net(*n).kind != NetKind::Unconnected)?;
            Some((pin.number.clone(), (*id, net)))
        })
        .collect()
}

/// The contacts of a switch that the part data or the symbol joins. The part data counts only for a symbol with all
/// four legs: a symbol of two pins belongs to a footprint that numbers its pads in its own way.
fn contacts(cx: &Ctx, switch: PartId) -> Option<(Vec<Vec<String>>, Provenance)> {
    let b = cx.board();
    let numbers: BTreeSet<&str> = b
        .part(switch)
        .pins
        .iter()
        .map(|pin| b.pin(*pin).number.as_str())
        .collect();
    let joined = cx
        .part_data()
        .get(switch)
        .and_then(|entry| entry.data.joined_pads.as_ref())
        .filter(|joined| {
            let mut pads = joined.groups.iter().flatten();
            pads.all(|pad| numbers.contains(pad.as_str()))
        });
    if let Some(joined) = joined {
        let source = Provenance::Datasheet {
            doc: joined.doc.clone(),
        };
        return Some((joined.groups.clone(), source));
    }
    let ties = &b.part(switch).ties;
    (!ties.is_empty()).then(|| {
        let source = Provenance::Derived {
            rule: "the pins that the symbol joins".into(),
        };
        (ties.clone(), source)
    })
}

impl Check for Io21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The fitted switches with two nets on legs of one contact. Where neither part data nor symbol says which legs are
    /// joined, a button with four legs that uses two of one side is a candidate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        switches(cx)
            .into_iter()
            .filter_map(|switch| {
                let legs = legs(cx, switch);
                match contacts(cx, switch) {
                    Some((groups, source)) => closed(cx, switch, &legs, &groups, source),
                    None => one_side(cx, switch, &legs),
                }
            })
            .collect()
    }
}

/// The finding on a switch whose contact joins two nets for good
fn closed(
    cx: &Ctx,
    switch: PartId,
    legs: &BTreeMap<String, (PinId, NetId)>,
    groups: &[Vec<String>],
    source: Provenance,
) -> Option<Finding> {
    let b = cx.board();
    let (group, nets) = groups.iter().find_map(|group| {
        let nets: BTreeSet<NetId> = group
            .iter()
            .filter_map(|pad| legs.get(pad))
            .map(|(_, net)| *net)
            .collect();
        (nets.len() > 1).then_some((group, nets))
    })?;
    let names: Vec<&str> = nets.iter().map(|n| b.net(*n).name.as_str()).collect();
    Some(
        cx.finding(&META)
            .part(switch)
            .nets(nets.iter().copied())
            .message(format!(
                "pins {} of {} are one contact inside the switch: {} are joined whether it is pressed or not",
                and_list(group),
                b.part(switch).designator,
                and_list(&names),
            ))
            .fact(
                format!("{} joined pins", b.part(switch).designator),
                and_list(group),
                source,
            )
            .fix("one net on both pins of a contact, and the other net on the other contact")
            .build(),
    )
}

/// The candidate for a button with four legs that uses two of one side
fn one_side(cx: &Ctx, switch: PartId, legs: &BTreeMap<String, (PinId, NetId)>) -> Option<Finding> {
    let b = cx.board();
    let part = b.part(switch);
    let momentary = PartClass::Switch {
        kind: Some(SwitchKind::Momentary),
    };
    let mut numbers: Vec<&str> = part
        .pins
        .iter()
        .map(|pin| b.pin(*pin).number.as_str())
        .collect();
    numbers.sort_unstable();
    if cx.classes().get(switch) != momentary || numbers != ["1", "2", "3", "4"] {
        return None;
    }
    let used: Vec<&str> = legs.keys().map(String::as_str).collect();
    let nets: BTreeSet<NetId> = legs.values().map(|(_, net)| *net).collect();
    let on_one_side = SIDES.iter().any(|side| used == side);
    if nets.len() != 2 || !on_one_side || says(cx, switch, &OTHER_LEGS) {
        return None;
    }
    Some(
        cx.finding(&META)
            .part(switch)
            .related_nets(nets)
            .message(format!(
                "{} uses pins {} of its four: on many square buttons the legs of one side are one contact, and the button would always be closed",
                part.designator,
                and_list(&used),
            ))
            .fix("check the circuit in the datasheet of the button, or use two legs on a diagonal, which are never joined")
            .severity(Severity::Suggestion)
            .candidate()
            .build(),
    )
}

inventory::submit!(Registered(&Io21));

#[cfg(test)]
mod tests {
    #[test]
    fn joined_legs() {
        // By part data: SW1 (PTS815) has BTN1 and ground on legs 1 and 2, SW2 uses 1 and 3. By no data: SW3 uses legs 1
        // and 2 (a candidate), SW4 legs 1 and 4, SW5 all four in pairs, and SW6 is drawn with two pins
        let opts = crate::testing::with_project("io-21_button_legs");
        let report = crate::testing::report_with(&super::Io21, "io-21_button_legs", &opts);
        let names = |found: &[crate::Finding]| -> Vec<String> {
            found
                .iter()
                .map(|f| f.fingerprint_names().to_owned())
                .collect()
        };
        assert_eq!(
            names(&report.findings),
            ["IO-21:net /BTN1|net GND|part SW1"]
        );
        assert_eq!(names(&report.candidates), ["IO-21:part SW3"]);
    }
}
