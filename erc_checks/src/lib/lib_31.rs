//! `LIB-31` Footprint attribute disagrees with its pads

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::package::{Mount, NotSoldered, PadMount, PegPad, attribute_mount};
use erc_model::layout::BoardData;
use erc_model::{PartId, Provenance, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib31;

static META: CheckMeta = CheckMeta {
    id: "LIB-31",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Layout,
        Need::Board(BoardData::Library),
        Need::Board(BoardData::Pads),
    ],
    overlaps: &["BOM-3"],
    params: &[],
};

/// What is wrong with one library footprint, the same on each of its placements
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    /// The attribute says through-hole, every soldered pin is SMD
    ThroughOnSmd,
    /// The attribute says SMD, these pins are plated through-hole
    SmdOnThrough(Vec<String>),
    /// The attribute and the pins say SMD; these left-out pads lack KiCad's fabrication property
    Unmarked,
}

/// The left-out pads by reason, each number once (`unnumbered` for a pad without one)
fn by_reason<'p>(pads: impl Iterator<Item = &'p PegPad>) -> BTreeMap<NotSoldered, Vec<&'p str>> {
    let mut by: BTreeMap<NotSoldered, Vec<&str>> = BTreeMap::new();
    for p in pads {
        let n = if p.number.is_empty() {
            "unnumbered"
        } else {
            p.number.as_str()
        };
        let list = by.entry(p.why).or_default();
        if !list.contains(&n) {
            list.push(n);
        }
    }
    by
}

/// `thermal vias (pad 21)`, `shell or mounting pegs (pads SH, S1)`, `thermal vias (unnumbered)`
fn label(why: NotSoldered, numbers: &[&str]) -> String {
    let named: Vec<&str> = numbers
        .iter()
        .copied()
        .filter(|n| *n != "unnumbered")
        .collect();
    let mut parts = Vec::new();
    if !named.is_empty() {
        let s = if named.len() == 1 { "" } else { "s" };
        parts.push(format!("pad{s} {}", named.join(", ")));
    }
    if named.len() < numbers.len() {
        parts.push("unnumbered".to_owned());
    }
    format!("{} ({})", why.name(), parts.join(", "))
}

/// `thermal vias (pad 21), shell or mounting pegs (pad SH)`
fn left_out_text(by: &BTreeMap<NotSoldered, Vec<&str>>) -> String {
    by.iter()
        .map(|(why, ns)| label(*why, ns))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What to mark so KiCad's DRC footprint type check leaves the pads out; `None` when every one is marked
fn mark_fix(pads: &[PegPad]) -> Option<String> {
    let by = by_reason(pads.iter().filter(|p| !p.marked));
    if by.is_empty() {
        return None;
    }
    let marks: Vec<String> = by
        .iter()
        .map(|(why, ns)| {
            let property = match why {
                NotSoldered::ThermalVia => "heatsink",
                NotSoldered::Peg => "mechanical",
            };
            format!("the {} as {property} pads", label(*why, ns))
        })
        .collect();
    Some(format!(
        "mark {} (Pad Properties, Fabrication property), so KiCad's DRC footprint type check agrees",
        marks.join(" and ")
    ))
}

/// One library footprint's finding: its parts and what the first placement said
struct Group {
    parts: Vec<PartId>,
    left_out: String,
    mark: Option<String>,
}

impl Check for Lib31 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library footprint placed for a part whose `attr` (SMD or through-hole) differs from what its pads say
    /// (`PadMount`): one finding per footprint name over all its parts. Also an SMD footprint whose thermal vias or
    /// pegs are plain through-hole pads, which KiCad's DRC reports as a type mismatch.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let components: BTreeSet<PartId> = cx.components().collect();
        let mut groups: BTreeMap<(String, Verdict), Group> = BTreeMap::new();
        for f in &layout.footprints {
            let Some(p) = f.part.filter(|p| components.contains(p)) else {
                continue;
            };
            let (Some(attr), Some(pads)) = (attribute_mount(f), PadMount::of(layout, f)) else {
                continue;
            };
            let mark = mark_fix(&pads.left_out);
            let verdict = match (attr, pads.mount) {
                (Mount::Tht, Mount::Smd) => Verdict::ThroughOnSmd,
                (Mount::Smd, Mount::Tht) => Verdict::SmdOnThrough(pads.through.clone()),
                (Mount::Smd, Mount::Smd) if mark.is_some() => Verdict::Unmarked,
                _ => continue,
            };
            let left_out = match verdict {
                Verdict::Unmarked => {
                    left_out_text(&by_reason(pads.left_out.iter().filter(|l| !l.marked)))
                }
                _ => left_out_text(&by_reason(pads.left_out.iter())),
            };
            groups
                .entry((f.lib_id.clone(), verdict))
                .or_insert_with(|| Group {
                    parts: Vec::new(),
                    left_out,
                    mark,
                })
                .parts
                .push(p);
        }
        groups
            .into_iter()
            .map(|((lib_id, verdict), mut g)| {
                g.parts
                    .sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
                let refs: Vec<&str> = g.parts.iter().map(|p| b.part(*p).designator.as_str()).collect();
                let refs = refs.join(", ");
                let (message, fix, attr, severity) = match &verdict {
                    Verdict::ThroughOnSmd => {
                        let why = if g.left_out.is_empty() {
                            String::new()
                        } else {
                            format!("; its through-hole pads are {}", g.left_out)
                        };
                        let mark = g.mark.as_ref().map_or(String::new(), |m| format!("; {m}"));
                        (
                            format!(
                                "{lib_id} ({refs}): attribute through-hole, but every soldered pin is SMD{why}"
                            ),
                            format!(
                                "set the footprint's attribute to SMD in the library (it drives the \
                                 pick-and-place and position files) and update the board from the library{mark}"
                            ),
                            "through_hole",
                            Severity::Warning,
                        )
                    }
                    Verdict::SmdOnThrough(pins) => (
                        format!(
                            "{lib_id} ({refs}): attribute SMD, but pins {} are plated through-hole",
                            pins.join(", ")
                        ),
                        "set the footprint's attribute to through-hole in the library and update the board \
                         from the library"
                            .to_owned(),
                        "smd",
                        Severity::Warning,
                    ),
                    Verdict::Unmarked => (
                        format!(
                            "{lib_id} ({refs}): SMD, but its {} are plain through-hole pads: KiCad's DRC reports \
                             footprint_type_mismatch",
                            g.left_out
                        ),
                        format!("in the library, {}", g.mark.unwrap_or_default()),
                        "smd",
                        Severity::Suggestion,
                    ),
                };
                cx.finding(&META)
                    .parts(g.parts)
                    .severity(severity)
                    .message(message)
                    .fact(
                        "attr",
                        attr,
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .input("footprint", &lib_id)
                    .input("attr", attr)
                    .fix(fix)
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib31));

#[cfg(test)]
mod tests {
    // U1: QFN, attribute through-hole, thermal vias numbered as the exposed pad. J1: USB-C receptacle, attribute
    // through-hole, SMD pins and SH shell pegs. J2: pin header, attribute through-hole (right). U2: SOIC,
    // attribute SMD (right). J3: pin header, attribute SMD. U3: QFN, attribute SMD, an unnumbered via inside the
    // exposed pad without a fabrication property. U4: QFN, attribute SMD, via marked heatsink (right).
    const SCHEMATIC: &str = "lib-31_mount_attribute";

    #[test]
    fn mount_attribute() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib31, SCHEMATIC),
            [
                "LIB-31:part J1",
                "LIB-31:part J3",
                "LIB-31:part U1",
                "LIB-31:part U3"
            ]
        );
    }
}
