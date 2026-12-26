//! `BOM-3` Mixed part sizes or mounting types on one board

use super::bom_14::never_bought;
use crate::board_facts::{Damage, Fact, FactRules, Follows};
use crate::meta::*;
use crate::project_file::stated_facts::Mounting;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::package::{Mount, Package};
use erc_model::class::ConnectorKind;
use erc_model::layout::Side;
use erc_model::{PartClass, PartId, natural_cmp};
use std::collections::BTreeMap;

pub struct Bom3;

static META: CheckMeta = CheckMeta {
    id: "BOM-3",
    category: "BOM",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Variant],
    overlaps: &[],
    params: &[Param {
        name: "minority",
        default: 0.2,
        unit: "ratio",
        doc: "a group of parts at most this share of its kind (mount type, case size, connector family, side) is a minority",
        choices: &[],
    }],
};

const FACTS: FactRules = FactRules {
    damage: Damage::Never("every part works mounted the way it is"),
    follows: &[
        Follows::toned_where(
            Fact::Study,
            "for a mix, not for a part mounted another way than `mounting` states",
            "a few boards are made, and soldered by hand",
        ),
        Follows::toned_where(
            Fact::Mounting,
            "for the mix of through-hole and surface mount parts; a part mounted another way than stated is a finding of its own that keeps the severity",
            "the way of mounting is decided",
        ),
    ],
};

/// The fitted parts somebody places, with their packages: no test points, net ties, bare pads or parts out of the BOM
fn placed(cx: &Ctx) -> Vec<(PartId, Package)> {
    cx.view()
        .fitted_components()
        .filter(|p| cx.view().in_bom(*p) && !never_bought(cx, *p))
        .filter_map(|p| Some((p, Package::of(cx.board(), p)?)))
        .collect()
}

/// The placed parts mounted another way than `intent.mounting` states; none when it is not set
pub(crate) fn mounted_otherwise(cx: &Ctx) -> Vec<PartId> {
    let Some(stated) = cx.config().intent.mounting else {
        return Vec::new();
    };
    let is_odd = |part: PartId, mount: Mount| match stated {
        Mounting::Smd => mount == Mount::Tht,
        Mounting::SmdThtConnectors => mount == Mount::Tht && !cx.classes().get(part).is_connector(),
        Mounting::Tht => mount == Mount::Smd,
    };
    let placed = placed(cx).into_iter();
    let odd = placed.filter(|(p, package)| package.mount.is_some_and(|m| is_odd(*p, m)));
    let mut odd: Vec<PartId> = odd.map(|(p, _)| p).collect();
    let name = |p: &PartId| &cx.board().part(*p).designator;
    odd.sort_by(|a, c| natural_cmp(name(a), name(c)));
    odd
}

/// The aspects that the same parts stand out in: the parts, the messages, the fixes and the aspects
type Merged<'f> = (Vec<PartId>, Vec<String>, Vec<&'f str>, Vec<Aspect>);

/// What a finding is about
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aspect {
    /// Parts mounted another way than the project states
    Stated,
    Mount,
    Other,
}

/// A connector whose family is a choice (headers, wire-to-board, terminal blocks), not set by its function (USB,
/// HDMI, RJ45, card sockets, coax)
fn chosen_family(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Connector {
            kind: None | Some(ConnectorKind::Header | ConnectorKind::TerminalBlock)
        }
    )
}

/// The family of a connector footprint: the name up to the first token with a digit, with the pitch
/// (`JST_PH_B4B-PH-K_1x04_P2.00mm_Vertical` is `JST_PH P2.00mm`, `PinHeader_1x04_P2.54mm_Vertical` is
/// `PinHeader P2.54mm`)
fn family(pkg: &Package) -> String {
    let tokens: Vec<&str> = pkg.name.split('_').collect();
    let head: Vec<&str> = tokens
        .iter()
        .take_while(|t| !t.chars().any(|c| c.is_ascii_digit()))
        .copied()
        .collect();
    let mut f = if head.is_empty() {
        pkg.name.clone()
    } else {
        head.join("_")
    };
    if let Some(pitch) = tokens.iter().find(|t| {
        t.starts_with('P') && t.ends_with("mm") && t[1..2].chars().all(|c| c.is_ascii_digit())
    }) {
        f = format!("{f} {pitch}");
    }
    f
}

impl Check for Bom3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn fact_rules(&self) -> FactRules {
        FACTS
    }

    /// Over the fitted parts somebody places (no test points, net ties, bare pads or parts out of the BOM): the
    /// minority mount type (THT among SMD), the minority chip case sizes, the minority connector families among the
    /// connectors whose family is a choice, and the minority board side when the board file was read. One finding
    /// for each of the four, and one for the parts mounted another way than the project states.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        let share = cx.param(&META, "minority");
        let parts = placed(cx);
        // Per aspect (mount, case size, connector family, side): the parts of its minority groups, what they are, the
        // fix
        let mut found: Vec<(Vec<PartId>, String, &'static str, Aspect)> = Vec::new();
        let odd = mounted_otherwise(cx);
        if !odd.is_empty() {
            let stated = cx.config().intent.fact_text("mounting");
            let message = format!(
                "{} {} mounted another way than the project file states ({})",
                designators(cx, odd.iter().copied()),
                if odd.len() == 1 { "is" } else { "are" },
                stated.unwrap_or_default(),
            );
            let fix = "a part of the stated mounting, or the way it is made now in intent.mounting";
            found.push((odd, message, fix, Aspect::Stated));
        }
        let mut report = |groups: BTreeMap<String, Vec<PartId>>,
                          what: &str,
                          fix: &'static str,
                          aspect: Aspect| {
            let total: usize = groups.values().map(Vec::len).sum();
            if groups.len() < 2 {
                return;
            }
            let (major, major_n) = groups
                .iter()
                .max_by(|a, c| {
                    a.1.len()
                        .cmp(&c.1.len())
                        .then_with(|| natural_cmp(c.0, a.0))
                })
                .map(|(k, v)| (k.clone(), v.len()))
                .expect("two groups");
            let mut minor: Vec<PartId> = Vec::new();
            let mut listed = Vec::new();
            for (key, ps) in groups {
                if key == major || ps.len() as f64 > share * total as f64 {
                    continue;
                }
                let refs = designators(cx, ps.iter().copied());
                let what = if ps.len() == 1 {
                    what.replacen("parts", "part", 1)
                        .replacen("connectors", "connector", 1)
                } else {
                    what.to_owned()
                };
                listed.push(format!("{} {what} {key} ({refs})", ps.len()));
                minor.extend(ps);
            }
            if minor.is_empty() {
                return;
            }
            minor.sort_by(|a, c| natural_cmp(&b.part(*a).designator, &b.part(*c).designator));
            let message = format!("{} among {major_n} {major}", and_list(&listed));
            found.push((minor, message, fix, aspect));
        };
        let mut mounts: BTreeMap<String, Vec<PartId>> = BTreeMap::new();
        let mut sizes: BTreeMap<String, Vec<PartId>> = BTreeMap::new();
        let mut families: BTreeMap<String, Vec<PartId>> = BTreeMap::new();
        let mut sides: BTreeMap<String, Vec<PartId>> = BTreeMap::new();
        for (p, pkg) in &parts {
            if let Some(m) = pkg.mount {
                mounts.entry(m.name().into()).or_default().push(*p);
            }
            if let Some(s) = pkg.size {
                sizes.entry(s.into()).or_default().push(*p);
            }
            if chosen_family(classes.get(*p)) {
                families.entry(family(pkg)).or_default().push(*p);
            }
            if let Some(side) = pkg.side {
                let s = match side {
                    Side::Front => "front",
                    Side::Back => "back",
                };
                sides.entry(s.into()).or_default().push(*p);
            }
        }
        report(
            mounts,
            "parts",
            "pick an SMD (or through-hole) twin where one exists; if the mix stays, plan the extra soldering step",
            Aspect::Mount,
        );
        report(
            sizes,
            "parts in case",
            "move them to the common case size unless a power, voltage or DC-bias rating needs it",
            Aspect::Other,
        );
        report(
            families,
            "connectors of the family",
            "use the board's common connector family where the mating side allows",
            Aspect::Other,
        );
        report(
            sides,
            "parts on the",
            "move them to the other side where layout allows, or plan the second reflow pass",
            Aspect::Other,
        );
        // One finding per set of parts: a THT header that is also the odd connector family is one finding
        let mut merged: Vec<Merged> = Vec::new();
        for (ps, message, fix, aspect) in found {
            match merged.iter_mut().find(|m| m.0 == ps) {
                Some(m) => {
                    m.1.push(message);
                    m.2.push(fix);
                    m.3.push(aspect);
                }
                None => merged.push((ps, vec![message], vec![fix], vec![aspect])),
            }
        }
        merged
            .into_iter()
            .map(|(ps, messages, fixes, aspects)| {
                cx.finding(&META)
                    .parts(ps)
                    .follows(Fact::Study, !aspects.contains(&Aspect::Stated))
                    .follows(Fact::Mounting, aspects == [Aspect::Mount])
                    .message(messages.join("; "))
                    .fact("minority", share, cx.param_source(&META, "minority"))
                    .fix(fixes.join("; "))
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Bom3));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families() {
        let f = |s: &str| family(&Package::from_footprint(s).unwrap());
        assert_eq!(
            f("Connector_JST:JST_PH_B4B-PH-K_1x04_P2.00mm_Vertical"),
            "JST_PH P2.00mm"
        );
        assert_eq!(
            f("Connector_PinHeader_2.54mm:PinHeader_1x04_P2.54mm_Vertical"),
            "PinHeader P2.54mm"
        );
    }

    #[test]
    fn minorities() {
        // 9 SMD parts and J4 THT; 6 × 0402 and R7 in 0201; J1..J3 JST PH, J4 a pin header; J5 USB-C (no choice)
        assert_eq!(
            crate::testing::fingerprints(&Bom3, "bom-3_assembly_mix"),
            ["BOM-3:part J4", "BOM-3:part R7"]
        );
    }

    // R13 in 0603 and R14 in 0805 among twelve of 0402: one finding. J6 is the pads of a Tag-Connect cable, not an
    // odd connector among J1..J5: nobody places it.
    #[test]
    fn one_finding_for_the_case_sizes() {
        let sch = "bom-3_grouped";
        assert_eq!(
            crate::testing::fingerprints(&Bom3, sch),
            ["BOM-3:part R13|part R14"]
        );
        let report = crate::testing::report_with(&Bom3, sch, &crate::RunOptions::default());
        assert_eq!(
            report.findings[0].message,
            "1 part in case 0603 (R13) and 1 part in case 0805 (R14) among 12 0402"
        );
    }

    /// The mount type comes from the pads, not the attribute: U1's thermal vias and J1's shell pegs are no
    /// through-hole pins, J3's plated pins are
    #[test]
    fn mount_by_pads() {
        use erc_analysis::package::{Mount, Package};
        let design = crate::testing::design("lib-31_mount_attribute");
        let b = &design.boards[0];
        let mounts: Vec<(&str, Option<Mount>)> = (0..b.parts.len())
            .map(erc_model::PartId::from_index)
            .map(|p| {
                (
                    b.part(p).designator.as_str(),
                    Package::of(b, p).and_then(|k| k.mount),
                )
            })
            .collect();
        let tht: Vec<&str> = mounts
            .iter()
            .filter(|m| m.1 == Some(Mount::Tht))
            .map(|m| m.0)
            .collect();
        assert_eq!(tht, ["J2", "J3"]);
        assert!(mounts.iter().all(|m| m.1.is_some()), "{mounts:?}");
    }
}
