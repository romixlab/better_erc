//! `DRAW-31` Section of a sheet without a heading

use super::block::is_cost;
use super::draw_32::GROUP_HEADING_SIZE;
use super::draw_44::SECTION_GAP;
use super::near::Grid;
use super::{location, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::geometry::Rect;
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw31;

const PARTS_MIN: Param = Param {
    name: "parts_min",
    default: 4.0,
    unit: "",
    doc: "fewest parts of a group that count as a section",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-31",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[SECTION_GAP, PARTS_MIN, GROUP_HEADING_SIZE],
};

/// How many parts of a section the message names
const NAMED: usize = 3;

/// A group of parts with a clear gap around it
struct Section<'s> {
    /// The first item drawn of it, to point at
    first: &'s Item,
    parts: BTreeSet<&'s str>,
    /// The box around everything drawn of it
    rect: Rect,
}

impl Section<'_> {
    /// How many parts it has of each reference prefix: the same in two sections that draw one circuit twice
    fn make_up(&self) -> BTreeMap<&str, usize> {
        let mut out: BTreeMap<&str, usize> = BTreeMap::new();
        for part in &self.parts {
            *out.entry(prefix(part)).or_default() += 1;
        }
        out
    }
}

/// The letters a reference starts with
fn prefix(reference: &str) -> &str {
    reference.trim_end_matches(|c: char| !c.is_ascii_alphabetic())
}

/// The groups of what is drawn less than `gap` apart, by index
fn groups(items: &[&Item], gap: i64) -> Vec<Vec<usize>> {
    let places = Grid::new(items.iter().map(|i| i.rect).collect());
    let mut left = vec![true; items.len()];
    let mut out = Vec::new();
    for seed in 0..items.len() {
        if !std::mem::take(&mut left[seed]) {
            continue;
        }
        let mut group = vec![seed];
        let mut next = 0;
        while let Some(at) = group.get(next).copied() {
            next += 1;
            for i in places.near(items[at].rect.grown(gap)) {
                if left[i] && items[i].rect.gap(items[at].rect) < gap {
                    left[i] = false;
                    group.push(i);
                }
            }
        }
        group.sort_unstable();
        out.push(group);
    }
    out.sort();
    out
}

/// The sections of a sheet: symbols, labels and wires closer than `gap`, with `parts_min` parts or more
fn sections<'s>(scene: &'s Scene, gap: i64, parts_min: usize) -> Vec<Section<'s>> {
    let drawn = scene.items.iter().filter(|i| {
        matches!(
            i.kind,
            K::Body | K::Pin | K::Power | K::Label | K::Wire | K::Bus
        )
    });
    let items: Vec<&Item> = drawn.collect();
    let part_of = |i: &Item| match i.kind {
        K::Body | K::Pin => i
            .owner
            .map(|s| scene.geometry.symbols[s].reference.as_str()),
        _ => None,
    };
    let of = |group: Vec<usize>| {
        let mut own = group.iter().map(|i| items[*i]);
        let first = own.find(|i| i.kind == K::Body)?;
        let parts: BTreeSet<&str> = group.iter().filter_map(|i| part_of(items[*i])).collect();
        let rect = group.iter().map(|i| items[*i].rect).reduce(Rect::union)?;
        (parts.len() >= parts_min).then_some(Section { first, parts, rect })
    };
    groups(&items, gap).into_iter().filter_map(of).collect()
}

/// The headings of a sheet: free texts of `size` or larger, and bold ones that head no note box
fn headings(scene: &Scene, size: i64) -> Vec<&Item> {
    let boxes = || scene.items.iter().filter(|i| i.kind == K::TextBox);
    let texts = scene.items.iter().filter(|i| i.kind == K::Text);
    let headings = texts.zip(&scene.geometry.texts).filter(|(item, t)| {
        let of_note = || boxes().any(|b| b.rect.contains(t.text.at) || scene.grouped(item, b));
        let stands_out = t.text.size.0 >= size || t.text.bold && !of_note();
        stands_out && !t.text.text.trim().is_empty() && !is_cost(&t.text.text)
    });
    headings.map(|(item, _)| item).collect()
}

/// The fewest sections with a heading of their own from which one without is an exception
const HEADED_MIN: usize = 2;

/// The one section without a heading on a sheet where every other one has its own; `None` when there is no such rule
/// on the sheet, or when the section draws the circuit of one with a heading once more. A heading belongs to the
/// section nearest to it, and to each section in a frame with it.
fn unheaded<'a, 's>(
    scene: &Scene,
    all: &'a [Section<'s>],
    headings: &[&Item],
) -> Option<&'a Section<'s>> {
    let mut headed: BTreeSet<usize> = BTreeSet::new();
    for heading in headings {
        let nearest = (0..all.len()).min_by_key(|i| all[*i].rect.gap(heading.rect));
        headed.extend(nearest);
        let frames = scene
            .geometry
            .graphics
            .iter()
            .filter(|g| g.kind == "rectangle" && g.bbox.encloses(heading.rect));
        for frame in frames {
            headed.extend((0..all.len()).filter(|i| frame.bbox.encloses(all[*i].rect)));
        }
    }
    let mut without = (0..all.len()).filter(|i| !headed.contains(i));
    let (one, more) = (without.next()?, without.next());
    if more.is_some() || headed.len() < HEADED_MIN {
        return None;
    }
    let same = |i: &usize| all[*i].make_up() == all[one].make_up();
    (!headed.iter().any(same)).then(|| &all[one])
}

/// `R1, R2, R3 and 4 more`
fn named(parts: &BTreeSet<&str>) -> String {
    let first: Vec<&str> = parts.iter().copied().take(NAMED).collect();
    match parts.len().saturating_sub(NAMED) {
        0 => first.join(", "),
        more => format!("{} and {more} more", first.join(", ")),
    }
}

/// The finding for the one section without a heading
fn exception(cx: &Ctx, scene: &Scene, section: &Section) -> Finding {
    let sheet = sheet_subject(cx, scene);
    let parts = section.parts.iter();
    let parts = parts.filter_map(|r| cx.board().part_by_designator(r));
    cx.finding(&META)
        .subject(sheet)
        .scene_item(sheet, section.first)
        .related_parts(parts)
        .location(location(
            scene,
            section.first,
            section.first.rect.center(),
        ))
        .message(format!(
            "the one section without a heading on a sheet where the others have one: {}",
            named(&section.parts)
        ))
        .fix("put a heading above it that names its function")
        .candidate()
        .build()
}

impl Check for Draw31 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet: two sections or more, not all the same circuit, and no heading anywhere; or a single section without
    /// one beside two or more with their own
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let gap = nm(cx, &META, &SECTION_GAP);
        let size = nm(cx, &META, &GROUP_HEADING_SIZE);
        let parts_min = cx.param(&META, PARTS_MIN.name).max(1.0) as usize;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let all = sections(scene, gap, parts_min);
            let headings = headings(scene, size);
            if !headings.is_empty() {
                out.extend(unheaded(scene, &all, &headings).map(|s| exception(cx, scene, s)));
                continue;
            }
            let kinds: BTreeSet<BTreeMap<&str, usize>> = all.iter().map(Section::make_up).collect();
            if kinds.len() < 2 {
                continue;
            }
            let list: Vec<String> = all.iter().map(|s| named(&s.parts)).collect();
            let parts = all.iter().flat_map(|s| &s.parts);
            let parts = parts.filter_map(|r| cx.board().part_by_designator(r));
            let mut f = cx
                .finding(&META)
                .subject(sheet_subject(cx, scene))
                .related_parts(parts);
            for s in &all {
                f = f.location(location(scene, s.first, s.first.rect.center()));
            }
            out.push(
                f.message(format!(
                    "{} sections and no heading that names one: {}",
                    all.len(),
                    list.join("; ")
                ))
                .fix("put a heading above each section that names its function")
                .candidate()
                .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw31));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::fingerprints;

    #[test]
    fn parts_are_named_up_to_a_few() {
        assert_eq!(named(&BTreeSet::from(["C1", "R1"])), "C1, R1");
        let five = BTreeSet::from(["C1", "C2", "R1", "R2", "R3"]);
        assert_eq!(named(&five), "C1, C2, R1 and 2 more");
        assert_eq!(prefix("TP12"), "TP");
        assert_eq!(prefix("R1_A"), "R1_A");
    }

    #[test]
    fn fires_without_headings() {
        assert_eq!(
            fingerprints(&Draw31, "draw-31_no_headings"),
            ["DRAW-31:sheet /"]
        );
    }

    #[test]
    fn one_section_without_a_heading() {
        // R9 to R12 with C1. Right: the two others, and R13 to R16 in a frame with a heading at its far end
        assert_eq!(
            fingerprints(&Draw31, "draw-31_one_without"),
            ["DRAW-31:item R9 body|sheet /"]
        );
    }

    #[test]
    fn quiet_with_a_heading_or_one_circuit_twice() {
        for sheet in ["draw-31_headings", "draw-31_same_circuit"] {
            assert!(fingerprints(&Draw31, sheet).is_empty(), "{sheet}");
        }
    }
}
