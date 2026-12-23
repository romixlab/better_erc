//! `DRAW-23` Value or a field says DNP while the part's DNP attribute is not set

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::{Fact, PartId};
use std::collections::BTreeSet;

pub struct Draw23;

static META: CheckMeta = CheckMeta {
    id: "DRAW-23",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Variant],
    overlaps: &["BOM-13"],
    params: &[],
};

/// The words for a part left off, case ignored; `NF` is apart, as it also reads as nanofarad
const WORDS: [&str; 5] = ["DNP", "DNF", "DNM", "DNI", "NOPOP"];

/// The same in two words
const NOT_FITTED: [&str; 2] = ["not", "fitted"];

/// What a field named after one of [`WORDS`] says when it means yes
const YES: [&str; 5] = ["1", "x", "y", "yes", "true"];

fn one_of(words: &[&str], text: &str) -> bool {
    words.iter().any(|w| text.eq_ignore_ascii_case(w))
}

/// Whether two words of a text that follow each other are [`NOT_FITTED`]
fn says_not_fitted(words: &[&str]) -> bool {
    words.windows(2).any(|pair| {
        pair.iter()
            .zip(NOT_FITTED)
            .all(|(word, wanted)| word.eq_ignore_ascii_case(wanted))
    })
}

/// Whether a whole text is one of [`WORDS`] or [`NOT_FITTED`]
fn is_mark(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    one_of(&WORDS, text) || words.len() == 2 && says_not_fitted(&words)
}

/// Whether a field marks its part as left off: its whole text is the word, a Value has it as a word of its own
/// (`10k DNP`), or the field is named by it and says yes. A sentence that mentions DNP in another field is a remark.
fn says_dnp(name: &str, text: &str) -> bool {
    let text = text.trim();
    if is_mark(text) || text == "NF" {
        return true;
    }
    if name == "Value" {
        // `${DNP}` is KiCad's text variable: it shows the attribute itself
        let words: Vec<&str> = text
            .split(|c: char| !c.is_alphanumeric() && !"${}".contains(c))
            .filter(|w| !w.is_empty())
            .collect();
        words.iter().any(|w| one_of(&WORDS, w)) || says_not_fitted(&words)
    } else {
        is_mark(name.trim()) && one_of(&YES, text)
    }
}

/// The fields of a part that say so, as the variant shows them
fn marks<'a>(cx: &Ctx<'a>, p: PartId) -> Vec<(&'a str, &'a Fact<String>)> {
    let view = cx.view();
    let part = view.board.part(p);
    let overrides = part
        .variants
        .iter()
        .filter(|v| Some(v.variant) == view.variant)
        .flat_map(|v| &v.fields);
    let names: BTreeSet<&'a str> = part
        .fields
        .iter()
        .chain(overrides)
        .map(|f| f.name.as_str())
        .collect();
    names
        .into_iter()
        .filter_map(|n| Some((n, view.field_fact(p, n)?)))
        .filter(|(n, f)| says_dnp(n, &f.value))
        .collect()
}

impl Check for Draw23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for p in cx.view().fitted_components() {
            let marks = marks(cx, p);
            if marks.is_empty() {
                continue;
            }
            let designator = &b.part(p).designator;
            let said: Vec<String> = marks
                .iter()
                .map(|(n, f)| format!("{n} says `{}`", f.value.trim()))
                .collect();
            let start = cx.finding(&META).part(p).message(format!(
                "{designator}: {}, but the DNP attribute is not set",
                said.join(", ")
            ));
            out.push(
                marks
                    .iter()
                    .fold(start, |f, (n, fact)| {
                        f.fact(format!("{designator}.{n}"), &fact.value, fact.source.clone())
                    })
                    .fix("set the DNP attribute and keep the part's real value, or remove the text if it is fitted")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw23));

#[cfg(test)]
mod tests {
    use super::says_dnp;

    #[test]
    fn what_says_dnp() {
        for (name, text) in [
            ("Value", "DNP"),
            ("Value", "10k dnp"),
            ("Value", "100n (DNF)"),
            ("Value", "10k-DNP"),
            ("Value", "DNP:10k"),
            ("Value", "10k*DNM"),
            ("Value", "DNP?"),
            ("Value", "NF"),
            ("Config", "DNF"),
            ("DNP", "yes"),
            ("Value", "DNI"),
            ("Value", "10k NOPOP"),
            ("Value", "10k (not fitted)"),
            ("Assembly", "Not Fitted"),
            ("NOPOP", "1"),
        ] {
            assert!(says_dnp(name, text), "{name} {text}");
        }
    }

    #[test]
    fn what_does_not() {
        for (name, text) in [
            ("Value", "10k"),
            ("Value", "100 NF"),
            ("Value", "OPT3001DNPR"),
            ("Value", "10k ${DNP}"),
            ("Note", "DNP on revision B"),
            ("DNP", "no"),
            ("NF", "1"),
            ("Value", "DNI1200"),
            ("Value", "fitted"),
            ("Note", "not fitted on revision B"),
        ] {
            assert!(!says_dnp(name, text), "{name} {text}");
        }
    }

    #[test]
    fn fires_on_its_sheet() {
        // R4 has the attribute, R7's note is a remark and R9's DNP field says no. R1 says NOPOP, R5 DNI and C1 not
        // fitted, each in a field of its own.
        assert_eq!(
            crate::testing::fingerprints(&super::Draw23, "draw-23_dnp_text"),
            [
                "DRAW-23:part C1",
                "DRAW-23:part R1",
                "DRAW-23:part R2",
                "DRAW-23:part R3",
                "DRAW-23:part R5",
                "DRAW-23:part R6",
                "DRAW-23:part R8"
            ]
        );
    }
}
