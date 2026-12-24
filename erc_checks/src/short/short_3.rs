//! `SHORT-3` Mounted part shorts out another mounted part

use super::{described, is_link};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::feed::{LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::part_nets;
use erc_model::class::SwitchKind;
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Short3;

static META: CheckMeta = CheckMeta {
    id: "SHORT-3",
    category: "SHORT",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Variant],
    overlaps: &[],
    params: &[],
};

impl Check for Short3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// In the variant checked: a fitted 0 Ω, jumper, net tie or switch in parallel with another fitted part (the
    /// option collapses), and two fitted links from one net to two supplies (both selector options fitted). A push
    /// button shorts what it sits across only while it is pressed, and links that branch one supply out into
    /// several nets select nothing: see [`two_supplies`].
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        let values = cx.values();
        let link = |p: PartId| is_link(classes.get(p), values.get(p).value);
        let mut by_pair: BTreeMap<(NetId, NetId), Vec<PartId>> = BTreeMap::new();
        let mut links_on: BTreeMap<NetId, Vec<(PartId, NetId)>> = BTreeMap::new();
        for p in cx.view().fitted_components() {
            let nets: Vec<NetId> = part_nets(b, p).into_iter().collect();
            let [a, c] = nets[..] else { continue };
            by_pair.entry((a, c)).or_default().push(p);
            if link(p) {
                links_on.entry(a).or_default().push((p, c));
                links_on.entry(c).or_default().push((p, a));
            }
        }
        let mut out = Vec::new();
        for ((a, c), parts) in &by_pair {
            if parts.len() < 2 {
                continue;
            }
            let Some(l) = parts
                .iter()
                .copied()
                .find(|p| link(*p) && !momentary(cx, *p))
            else {
                continue;
            };
            let others: Vec<&str> = parts
                .iter()
                .filter(|p| **p != l)
                .map(|p| b.part(*p).designator.as_str())
                .collect();
            out.push(
                cx.finding(&META)
                    .parts(parts.iter().copied())
                    .nets([*a, *c])
                    .message(format!(
                        "{} ({}) is fitted across {}, which it shorts out ({} to {})",
                        b.part(l).designator,
                        link_name(cx, l),
                        others.join(", "),
                        b.net(*a).name,
                        b.net(*c).name
                    ))
                    .fix("mark the option DNP in every variant that does not use it, and make BOMs from the variants")
                    .build(),
            );
        }
        let power = cx.power();
        let mut seen = BTreeSet::new();
        for (common, links) in &links_on {
            let to_rails: Vec<&(PartId, NetId)> =
                links.iter().filter(|(_, n)| power.is_rail(*n)).collect();
            for (i, (p, r)) in to_rails.iter().enumerate() {
                for (q, s) in &to_rails[i + 1..] {
                    if r == s || !two_supplies(cx, *common, *r, *s) || !seen.insert((*p, *q)) {
                        continue;
                    }
                    out.push(
                        cx.finding(&META)
                            .parts([*p, *q])
                            .nets([*common, *r, *s])
                            .message(format!(
                                "{} and {} are both fitted and join {} and {} through {}",
                                b.part(*p).designator,
                                b.part(*q).designator,
                                b.net(*r).name,
                                b.net(*s).name,
                                b.net(*common).name
                            ))
                            .fix("fit one of the two selector options per variant, mark the other DNP")
                            .build(),
                    );
                }
            }
        }
        out
    }
}

/// What a push button that conducts at rest is called, as whole words: normally closed, or one that stays pressed
const CLOSED_AT_REST: &[&str] = &[
    "push to open",
    "push open",
    "push to break",
    "normally closed",
    "nc",
    "latch",
    "latching",
    "lock",
    "locking",
    "maintained",
    "push push",
];

/// A push button that is open unless a person presses it (see [`CLOSED_AT_REST`])
fn momentary(cx: &Ctx, part: PartId) -> bool {
    cx.classes().get(part)
        == PartClass::Switch {
            kind: Some(SwitchKind::Momentary),
        }
        && !closed_at_rest(&described(cx, part))
}

/// `text` holds one field per `;`: words of two fields make no phrase (`SW_Push`, `Push button`)
fn closed_at_rest(text: &str) -> bool {
    text.split(';').any(|field| {
        let words: Vec<&str> = field
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let field = format!(" {} ", words.join(" "))
            .replace(" non latching ", " ")
            .replace(" non locking ", " ");
        CLOSED_AT_REST
            .iter()
            .any(|phrase| field.contains(&format!(" {phrase} ")))
    })
}

/// Whether the rails `r` and `s`, each one link away from `common`, are two supplies: their stated voltages differ,
/// or each has a source of its own. Else at most one of the three nets is fed, and the links are its branches.
fn two_supplies(cx: &Ctx, common: NetId, r: NetId, s: NetId) -> bool {
    let power = cx.power();
    if power.is_ground(common) {
        return true;
    }
    if let (Some(r_volts), Some(s_volts)) = (power.volts(r), power.volts(s))
        && (r_volts - s_volts).abs() > 0.01
    {
        return true;
    }
    // A connector on a branch of a supply made on the board hands that supply out
    let made_here = sources(cx, common, &[r, s])
        .iter()
        .any(|kind| *kind != SourceKind::Connector);
    [r, s].into_iter().all(|rail| {
        sources(cx, rail, &[common])
            .iter()
            .any(|kind| !(made_here && *kind == SourceKind::Connector))
    })
}

/// What feeds `net` over ferrites, inductors, fuses, diodes, jumpers, small resistors and discrete transistors (a
/// supply behind a MOSFET switch), without passing `barred`
fn sources(cx: &Ctx, net: NetId, barred: &[NetId]) -> BTreeSet<SourceKind> {
    let feeds = cx.feeds();
    feeds
        .region([net], &|link| {
            !barred.contains(&link.a)
                && !barred.contains(&link.b)
                && match link.kind {
                    LinkKind::Resistor => link.ohms.is_some_and(|ohms| ohms <= MAX_FEED_OHMS),
                    _ => true,
                }
        })
        .into_keys()
        .flat_map(|n| feeds.sources_on(n))
        .map(|source| source.kind)
        .collect()
}

fn link_name(cx: &Ctx, p: PartId) -> String {
    let c = cx.classes().get(p);
    if c.is_resistor() {
        "0 Ω".into()
    } else {
        c.name().into()
    }
}

inventory::submit!(Registered(&Short3));

#[cfg(test)]
mod tests {
    #[test]
    fn parallel_options() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short3, "short-3_fitted_options"),
            [
                "SHORT-3:net +3V3|net +5V|net /SEL|part R5|part R6",
                "SHORT-3:net /FILT_IN|net /FILT_OUT|part R1|part R2",
            ]
        );
    }

    #[test]
    fn supply_behind_a_discrete_switch() {
        // R1 and R2 join +5V_A, behind Q1, and +5V_B from U1
        assert_eq!(
            crate::testing::fingerprints(&super::Short3, "short-3_switched_supply"),
            ["SHORT-3:net +5V_A|net +5V_B|net /VLOAD|part R1|part R2"]
        );
    }

    #[test]
    fn buttons_closed_at_rest() {
        // SW1 is normally closed and SW2 latches. Right: SW3 closes only while pressed
        assert_eq!(
            crate::testing::fingerprints(&super::Short3, "short-3_closed_buttons"),
            [
                "SHORT-3:net /BOOT|net GND|part C2|part SW2",
                "SHORT-3:net /NRST|net GND|part C1|part SW1",
            ]
        );
        for text in [
            "non-latching button",
            "sw_push ; push button, normally-open",
        ] {
            assert!(!super::closed_at_rest(text), "{text}");
        }
        for text in ["sw_push_open", "sw_push_lock", "push button (nc)"] {
            assert!(super::closed_at_rest(text), "{text}");
        }
    }

    #[test]
    fn a_design_without_rails() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short3, "short-3_no_rails"),
            ["SHORT-3:net /FILT_IN|net /FILT_OUT|part R1|part R2"]
        );
    }

    #[test]
    fn branches_and_buttons() {
        // R1 and R2 join the outputs of two regulators of one voltage, JP1 shorts the button SW2. Right: R3 and R4
        // branch the regulated +3V3 out to VDDA and to VBAT with its header pin, SW1 sits across C1
        assert_eq!(
            crate::testing::fingerprints(&super::Short3, "short-3_branches"),
            [
                "SHORT-3:net /BOOT|net GND|part JP1|part SW2",
                "SHORT-3:net /VCORE_SEL|net /VOUT_A|net /VOUT_B|part R1|part R2",
            ]
        );
    }
}
