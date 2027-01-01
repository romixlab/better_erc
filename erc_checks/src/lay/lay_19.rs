//! `LAY-19` Assembly drawing without marking codes

use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_analysis::package::Package;
use erc_model::layout::{BoardData, BoardText, Footprint, Layout};
use erc_model::{PartId, Provenance, Subject, natural_cmp};
use erc_parts::mpn::mpns;
use std::collections::BTreeMap;

pub struct Lay19;

static META: CheckMeta = CheckMeta {
    id: "LAY-19",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Layout,
        Need::Board(BoardData::Texts),
    ],
    overlaps: &[],
    params: &[],
};

/// What the names of packages begin with that are too small for a part number, IPC-7351 names by their pitch
const SMALL_CASES: [&str; 30] = [
    "SOT-23", "SOT-323", "SOT-343", "SOT-353", "SOT-363", "SOT-416", "SOT-523", "SOT-543",
    "SOT-553", "SOT-563", "SOT-666", "SOT-723", "SOT-883", "SOT-963", "TSOT-23", "SC-59", "SC-70",
    "SC-74", "SC-75", "SC-88", "SC-89", "SOD-123", "SOD-323", "SOD-523", "SOD-882", "SOD-923",
    "SOT95P", "SOT65P", "SOT50P", "X2SON",
];

/// The part field that states a marking code where the part data has none
const FIELD: &str = "Marking";

/// Parts written out for one package; the finding carries every one
const NAMES_MAX: usize = 6;

/// The package of a footprint by a name in [`SMALL_CASES`], in the way its library writes it: `SOT-23-5` of
/// `SOT-23-5_HandSoldering`
fn small_case(footprint: &str) -> Option<&str> {
    let case = footprint
        .split(['_', ' '])
        .find(|word| SMALL_CASES.iter().any(|c| word.starts_with(c)))?;
    // Three pins are what the plain name means
    Some(match case {
        "SOT-23-3" => "SOT-23",
        _ => case,
    })
}

/// The part number that tells a part from another: its first MPN, else a Value with a digit in it
fn number<'a>(cx: &Ctx<'a>, part: PartId) -> Option<&'a str> {
    let mpn = mpns(cx.view(), part).into_iter().map(|(_, mpn)| mpn).next();
    let value = || {
        let value = cx.view().value_text(part)?;
        value
            .contains(|c: char| c.is_ascii_digit())
            .then_some(value)
    };
    mpn.or_else(value).map(str::trim).filter(|n| !n.is_empty())
}

/// The codes a part may carry, with where they are stated: its field, else the part data
fn codes(cx: &Ctx, part: PartId) -> Vec<(String, Provenance)> {
    let field = cx.view().field_fact(part, FIELD);
    if let Some(fact) = field.filter(|f| !f.value.trim().is_empty()) {
        return vec![(fact.value.trim().to_owned(), fact.source.clone())];
    }
    let Some(entry) = cx.part_data().entries.get(&part) else {
        return Vec::new();
    };
    let of = |m: &erc_model::part_data::Marking| {
        let source = Provenance::Datasheet { doc: m.doc.clone() };
        let codes = m.codes.clone().into_iter();
        codes.map(|code| (code, source.clone())).collect::<Vec<_>>()
    };
    entry.data.markings.iter().flat_map(of).collect()
}

/// Whether a text has `wanted` as a word of its own; the `%` of a code stands for a character that differs, which the
/// text may give or leave out
fn says(text: &str, wanted: &str) -> bool {
    wanted.contains(|c: char| c != '%')
        && text.char_indices().any(|(i, _)| {
            let (before, here) = text.split_at(i);
            !before.ends_with(char::is_alphanumeric) && begins_with(here, wanted)
        })
}

/// Whether a text begins with `wanted` and the word ends there
fn begins_with(text: &str, wanted: &str) -> bool {
    let mut rest = wanted.chars();
    match rest.next() {
        None => !text.starts_with(char::is_alphanumeric),
        Some('%') => {
            begins_with(text, rest.as_str())
                || text
                    .strip_prefix(char::is_alphanumeric)
                    .is_some_and(|after| begins_with(after, rest.as_str()))
        }
        Some(c) => text
            .strip_prefix(c)
            .is_some_and(|after| begins_with(after, rest.as_str())),
    }
}

/// A text that a drawing shows
fn visible(t: &&BoardText) -> bool {
    !t.hidden && !t.layer.is_copper()
}

/// Whether the drawing gives the code of a part: in a text of its footprint, or in a text of the board that also
/// names the part or its part number
fn is_shown(layout: &Layout, f: &Footprint, number: &str, codes: &[(String, Provenance)]) -> bool {
    let field = format!("${{{}}}", FIELD.to_uppercase());
    let gives = |text: &str| codes.iter().any(|(code, _)| says(text, code));
    let mut own = f.texts.iter().filter(visible);
    if own.any(|t| gives(&t.text) || t.text.to_uppercase().contains(&field)) {
        return true;
    }
    let mut board = layout.texts.iter().filter(visible);
    board.any(|t| gives(&t.text) && (says(&t.text, &f.reference) || t.text.contains(number)))
}

/// A part in a small package
struct Small<'a> {
    part: PartId,
    footprint: &'a Footprint,
    number: &'a str,
}

/// The fitted parts of each small package that holds parts of more than one part number
fn alike<'a>(cx: &Ctx<'a>, layout: &'a Layout) -> BTreeMap<String, Vec<Small<'a>>> {
    let b = cx.board();
    let mut out: BTreeMap<String, Vec<Small>> = BTreeMap::new();
    for footprint in &layout.footprints {
        let fitted = |p: &PartId| b.is_component(*p) && cx.fitted(*p);
        let Some(part) = footprint.part.filter(fitted) else {
            continue;
        };
        let package = Package::of(b, part);
        let case = package.as_ref().and_then(|p| small_case(&p.name));
        if let (Some(case), Some(number)) = (case, number(cx, part)) {
            out.entry(case.to_owned()).or_default().push(Small {
                part,
                footprint,
                number,
            });
        }
    }
    out.retain(|_, parts| {
        parts
            .iter()
            .any(|p| !p.number.eq_ignore_ascii_case(parts[0].number))
    });
    for parts in out.values_mut() {
        parts.sort_by(|x, y| natural_cmp(&x.footprint.reference, &y.footprint.reference));
    }
    out
}

impl Check for Lay19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted parts with different part numbers in one small package, whose marking codes no text of the board file
    /// gives: one finding for the board
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let mut said = Vec::new();
        let mut parts = Vec::new();
        let mut facts = BTreeMap::new();
        for (case, group) in alike(cx, layout) {
            let mut names = Vec::new();
            for p in &group {
                let codes = codes(cx, p.part);
                if is_shown(layout, p.footprint, p.number, &codes) {
                    continue;
                }
                parts.push(p.part);
                let known: Vec<&str> = codes.iter().map(|(code, _)| code.as_str()).collect();
                let marked = match known.as_slice() {
                    [] => String::new(),
                    known => format!(", marked {}", known.join(" or ")),
                };
                names.push(format!("{} ({}{marked})", p.footprint.reference, p.number));
                if let Some((_, source)) = codes.first() {
                    facts.insert(p.number, (known.join(", "), source.clone()));
                }
            }
            if !names.is_empty() {
                said.push(format!("{case}: {}", first_of(&names, NAMES_MAX)));
            }
        }
        if parts.is_empty() {
            return Vec::new();
        }
        let start = cx
            .finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_parts(parts)
            .message(format!(
                "parts with different part numbers look alike, and no text on the board gives their marking codes: {}",
                said.join("; ")
            ))
            .fact(
                "board file",
                "texts of the board and its footprints",
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .input("parts", said.join("; "));
        let finding = facts
            .into_iter()
            .fold(start, |f, (number, (codes, source))| {
                f.fact(format!("marking of {number}"), codes, source)
            });
        vec![
            finding
                .fix(format!(
                    "write the marking code of each part on the fab layer beside it, or in a list with the designators; \
                     state a code that is not known here in a field `{FIELD}` of the symbol"
                ))
                .candidate()
                .build(),
        ]
    }
}

inventory::submit!(Registered(&Lay19));

#[cfg(test)]
mod tests {
    use super::{Lay19, says, small_case};
    use crate::testing::{fingerprints, report_with, with_project};

    // Q1, Q3 (one part number) and Q2 in SOT-23 without a code. D1, D2 in SOD-523 with their codes on the fab layer
    // (right). Q4: alone in its package (right).
    #[test]
    fn look_alikes_without_a_code() {
        let schematic = "lay-19_look_alikes";
        assert_eq!(
            fingerprints(&Lay19, schematic),
            ["LAY-19:board lay-19_look_alikes"]
        );
        let report = report_with(&Lay19, schematic, &with_project(schematic));
        let message = &report.candidates[0].message;
        let listed =
            "SOT-23: Q1 (BSS138-7-F, marked K38), Q2 (EX3401) and Q3 (BSS138-7-F, marked K38)";
        assert!(message.ends_with(listed), "{message}");
    }

    // The same with a list of the codes on the fab layer, Q2's from its field
    #[test]
    fn a_list_on_the_drawing() {
        let found = fingerprints(&Lay19, "lay-19_codes_listed");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn small_packages_by_name() {
        for (name, case) in [
            ("SOT-23", Some("SOT-23")),
            ("SOT-23-3", Some("SOT-23")),
            ("SOT-23-5_HandSoldering", Some("SOT-23-5")),
            ("D_SOD-523", Some("SOD-523")),
            ("SOT-223-3_TabPin2", None),
            ("SOIC-8_3.9x4.9mm_P1.27mm", None),
            ("R_0603_1608Metric", None),
        ] {
            assert_eq!(small_case(name), case, "{name}");
        }
    }

    #[test]
    fn codes_in_a_text() {
        assert!(says("Q1, Q3: K38", "K38"));
        assert!(says("D4 = 43", "43%"));
        assert!(!says("K380", "K38"));
        assert!(!says("K38", "%"));
    }

    #[test]
    fn codes_with_a_date_letter_or_a_sign() {
        assert!(says("D4: 43W", "43%"));
        assert!(!says("D4: 43WX", "43%"));
        assert!(says("U3 = p1A", "%1A"));
        assert!(says("U5: 1AM-", "1AM-"));
        assert!(!says("U5: 1AM", "1AM-"));
    }
}
