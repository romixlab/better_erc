//! `DRAW-37` Note box about a part without a leader to it

use super::block::is_cost;
use super::draw_37_leaders::{Leader, TIP_REACH, leaders};
use super::{is_directive, location, nm, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};
use std::collections::BTreeSet;

pub struct Draw37;

const BESIDE: Param = Param {
    name: "beside",
    default: 10.0,
    unit: "mm",
    doc: "a note no farther than this from its part stands beside it and needs no leader",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-37",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[BESIDE],
};

/// The words of a text that could be references
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// The one part a note is about: its text starts with the part's reference, after its kind if it names one
/// (`Critical: Q1 ...`), and names no other part of the sheet. A list that starts with a part goes on to other
/// things, so it is about none.
fn about<'t>(text: &'t str, references: &BTreeSet<&str>) -> Option<&'t str> {
    if text.trim_start().starts_with(['*', '-', '•']) {
        return None;
    }
    let mut starts = text
        .split_whitespace()
        .filter(|w| w.contains(char::is_alphanumeric));
    let mut first = starts.next()?;
    if first.ends_with(':') && !references.contains(first.trim_end_matches(':')) {
        first = starts.next()?;
    }
    let part = words(first).next().filter(|w| references.contains(w))?;
    let mut named = words(text).filter(|w| references.contains(w));
    named.all(|w| w == part).then_some(part)
}

/// The gap from a note to the nearest thing drawn of a part, all its units on the sheet counted; `None` when the
/// note frames the part or is grouped with it
fn gap(scene: &Scene, note: &Item, reference: &str) -> Option<i64> {
    let symbols = &scene.geometry.symbols;
    let drawn = scene.items.iter().filter(|i| {
        matches!(i.kind, K::Body | K::Pin | K::Field)
            && i.owner.is_some_and(|s| symbols[s].reference == reference)
    });
    let mut least = None;
    for item in drawn {
        if note.rect.encloses(item.rect) || scene.grouped(note, item) {
            return None;
        }
        let d = note.rect.gap(item.rect);
        least = Some(least.map_or(d, |l: i64| l.min(d)));
    }
    least
}

/// The fewest words of a free text that say something about a part: `U3 supply` is a caption
const TEXT_WORDS_MIN: usize = 4;

/// The notes of a sheet with their text: its text boxes, and its free texts but captions, cost lines and simulator
/// directives
fn notes<'s>(scene: &'s Scene) -> impl Iterator<Item = (&'s Item, &'s str)> {
    let g = scene.geometry;
    let of_kind = |kind: K| scene.items.iter().filter(move |i| i.kind == kind);
    let boxes = g.text_boxes.iter().map(|b| b.text.text.as_str());
    let texts = g.texts.iter().map(|t| t.text.text.as_str());
    let free = of_kind(K::Text).zip(texts).filter(|(_, t)| {
        t.split_whitespace().count() >= TEXT_WORDS_MIN && !is_cost(t) && !is_directive(t)
    });
    of_kind(K::TextBox).zip(boxes).chain(free)
}

/// The parts at the tip of a leader
fn parts_at_tip<'s>(scene: &'s Scene, leader: &Leader) -> BTreeSet<&'s str> {
    let symbols = &scene.geometry.symbols;
    let Some(tip) = leader.tip() else {
        return BTreeSet::new();
    };
    scene
        .items
        .iter()
        .filter(|i| matches!(i.kind, K::Body | K::Pin) && i.rect.grown(TIP_REACH).contains(tip))
        .filter_map(|i| Some(&symbols[i.owner?]))
        .filter(|s| !s.power)
        .map(|s| s.reference.as_str())
        .collect()
}

/// Where the leaders of a note end when each ends at other parts than the note's; `None` as soon as one ends at the
/// part, or at a wire or a label, which may be what the note says of it
fn other_target<'s>(scene: &'s Scene, own: &[&Leader], part: &str) -> Option<BTreeSet<&'s str>> {
    let mut out = BTreeSet::new();
    for leader in own {
        let at = parts_at_tip(scene, leader);
        if at.is_empty() || at.contains(part) {
            return None;
        }
        out.extend(at);
    }
    (!out.is_empty()).then_some(out)
}

/// What is wrong with a note, in words, and the parts its leader ends at instead of the one it is about
type Fault<'s> = (String, Vec<&'s str>);

/// What is wrong with a note about `part`, in words, and the parts its leader ends at instead
fn fault<'s>(
    cx: &Ctx,
    scene: &'s Scene,
    led: &[Leader],
    note: &Item,
    part: &str,
) -> Option<Fault<'s>> {
    let own: Vec<&Leader> = led.iter().filter(|l| std::ptr::eq(l.note, note)).collect();
    // `None` too for a note that frames the part
    let away = gap(scene, note, part).filter(|d| *d > nm(cx, &META, &BESIDE))?;
    if own.is_empty() {
        return Some((format!("{} away", cx.units().len(away)), Vec::new()));
    }
    let others: Vec<&str> = other_target(scene, &own, part)?.into_iter().collect();
    Some((format!("its leader ends at {}", others.join(", ")), others))
}

impl Check for Draw37 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the notes about one part of the sheet that stand away from it and have no leader, or one that ends at
    /// another part, together
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let g = scene.geometry;
            let parts = g.symbols.iter().filter(|s| !s.power);
            let references: BTreeSet<&str> = parts.map(|s| s.reference.as_str()).collect();
            let led = leaders(scene);
            let far: Vec<(&Item, &str, Fault)> = notes(scene)
                .filter_map(|(note, text)| {
                    let part = about(text, &references)?;
                    Some((note, part, fault(cx, scene, &led, note, part)?))
                })
                .collect();
            if far.is_empty() {
                continue;
            }
            let sheet = sheet_subject(cx, scene);
            let list: Vec<String> = far
                .iter()
                .map(|(note, part, (why, _))| format!("{} ({part}, {why})", note.name))
                .collect();
            let what = match far.len() {
                1 => "note about a part".to_owned(),
                n => format!("{n} notes about a part"),
            };
            let named = far
                .iter()
                .flat_map(|(_, part, (_, others))| others.iter().chain([part]))
                .filter_map(|part| cx.board().part_by_designator(part));
            let mut f = cx.finding(&META).subject(sheet).related_parts(named);
            for (note, _, _) in &far {
                f = f
                    .scene_item(sheet, note)
                    .location(location(scene, note, note.rect.min));
            }
            out.push(
                f.message(format!(
                    "{what} on the sheet, away from it and with no leader to it: {}",
                    list.join(", ")
                ))
                .fix("draw a dotted leader from the note to the part, or move the note beside it")
                .candidate()
                .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw37));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_about_the_part_it_starts_with() {
        let on_sheet = BTreeSet::from(["R1", "R2", "Q3"]);
        let about = |t| about(t, &on_sheet);
        assert_eq!(about("R1 must stay an anti-surge part."), Some("R1"));
        assert_eq!(about("R1: keep 10k"), Some("R1"));
        assert_eq!(
            about("Critical:\n--\nQ3 needs copper. Q3 gets hot."),
            Some("Q3")
        );
        assert_eq!(about("R1 and R2 set the gain"), None);
        assert_eq!(about("R1/R2 set the gain"), None);
        assert_eq!(about("Swap R1 for a larger one"), None);
        assert_eq!(
            about("* R1 sets the gain\n* The rail is off at reset"),
            None
        );
        assert_eq!(about("R10 is on another sheet"), None);
        assert_eq!(about(""), None);
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&Draw37, "draw-37_note_without_leader"),
            ["DRAW-37:item text box \"R1 must stay an anti-sur...\"|sheet /"]
        );
    }

    #[test]
    fn free_texts_and_where_a_leader_ends() {
        // The text about R1 has no leader, the leader of the box about R2 ends at R3. Right: the text about R4 with a
        // leader to it, the caption, the box about R5 whose leader ends at a wire
        let name = "draw-37_free_texts";
        let report = crate::testing::report_with(&Draw37, name, &crate::RunOptions::default());
        let [found] = report.candidates.as_slice() else {
            panic!("one candidate for the sheet: {:?}", report.candidates);
        };
        let message = &found.message;
        assert!(message.contains("2 notes"), "{message}");
        assert!(message.contains("(R1, "), "{message}");
        assert!(message.contains("(R2, its leader ends at R3)"), "{message}");
    }
}
