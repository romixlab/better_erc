//! `WIRE-19` KiCad's own ERC or DRC has open errors

use crate::kicad_report::{Checker, KicadReports, RuleReport, Violation};
use crate::meta::*;
use crate::{Availability, Ctx, Finding};
use erc_model::{NetId, PartId, Provenance, Subject, natural_cmp};
use std::collections::BTreeMap;

pub struct Wire19;

/// The report files, where they do not have the names `kicad-cli` gives them
pub(crate) const REPORTS: Param = Param {
    name: "reports",
    default: 0.0,
    unit: PATHS,
    doc: "the JSON reports of KiCad's ERC and DRC, relative to the project directory; unset: `NAME-erc.json` and \
          `NAME-drc.json` beside the design, as `kicad-cli` names them",
    choices: &[],
};

/// Whether `kicad-cli` makes the reports
pub(crate) const RUN: Param = Param {
    name: "run",
    default: 0.0,
    unit: "",
    doc: "whether the run starts the `kicad-cli` of this PC for fresh reports instead of reading files; each of its \
          two checks takes some seconds",
    choices: &["no", "yes"],
};

static META: CheckMeta = CheckMeta {
    id: "WIRE-19",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::KicadReport],
    overlaps: &[],
    params: &[REPORTS, RUN],
};

/// The rules whose violations are faults whatever severity the project gives them: copper that is missing or joins
/// two nets
const ALWAYS_ERRORS: [&str; 2] = ["unconnected_items", "shorting_items"];

/// The rules that hold the design against the libraries installed where KiCad ran: a PC without them reports every
/// part. `LIB-17` reads the libraries itself.
const LIBRARY_RULES: [&str; 5] = [
    "footprint_link_issues",
    "lib_footprint_issues",
    "lib_footprint_mismatch",
    "lib_symbol_issues",
    "lib_symbol_mismatch",
];

/// Which violations of a rule a check here reports too
#[derive(Clone, Copy)]
enum Part {
    All,
    /// Those with every item described by this word
    ItemsSay(&'static str),
    /// All but those with this word in the description
    AllBut(&'static str),
}

/// KiCad's rules that a check here covers: the rule, which of its violations, the check
const COVERED: &[(&str, Part, &str)] = &[
    // ERC
    ("bus_to_net_conflict", Part::All, "WIRE-16"),
    ("different_unit_footprint", Part::All, "LIB-13"),
    ("different_unit_net", Part::All, "LIB-13"),
    ("duplicate_reference", Part::All, "NAME-12"),
    ("duplicate_sheet_suffix", Part::All, "NAME-12"),
    ("endpoint_off_grid", Part::All, "DRAW-3"),
    ("four_way_junction", Part::All, "WIRE-15"),
    ("ground_pin_not_ground", Part::All, "WIRE-14"),
    ("hier_label_mismatch", Part::All, "WIRE-4"),
    ("isolated_pin_label", Part::All, "WIRE-1"),
    ("label_dangling", Part::All, "WIRE-3"),
    ("label_multiple_wires", Part::All, "WIRE-15"),
    ("missing_bidi_pin", Part::All, "LIB-14"),
    ("missing_input_pin", Part::All, "LIB-14"),
    ("missing_power_pin", Part::All, "LIB-14"),
    ("missing_unit", Part::All, "LIB-14"),
    ("multiple_net_names", Part::All, "WIRE-18"),
    ("net_not_bus_member", Part::All, "WIRE-16"),
    ("no_connect_connected", Part::All, "WIRE-7"),
    ("pin_map_unmapped_pin", Part::All, "LIB-16"),
    ("pin_not_connected", Part::All, "WIRE-8"),
    ("power_pin_not_driven", Part::All, "RAIL-5"),
    ("ref_suffix_mismatch", Part::All, "NAME-12"),
    ("same_local_global_label", Part::All, "WIRE-12"),
    ("same_local_global_power", Part::All, "WIRE-12"),
    ("similar_label_and_power", Part::All, "WIRE-2"),
    ("similar_labels", Part::All, "WIRE-2"),
    ("similar_power", Part::All, "WIRE-2"),
    ("single_global_label", Part::All, "WIRE-6"),
    ("unannotated", Part::All, "NAME-12"),
    ("unit_value_mismatch", Part::All, "LIB-13"),
    // DRC
    ("copper_edge_clearance", Part::All, "LAY-22"),
    ("duplicate_footprints", Part::All, "LAY-1"),
    ("extra_footprint", Part::All, "LAY-1"),
    (
        "footprint_symbol_mismatch",
        Part::AllBut("bill of materials"),
        "LAY-1",
    ),
    ("footprint_type_mismatch", Part::All, "LIB-31"),
    ("malformed_courtyard", Part::All, "LIB-12"),
    ("mirrored_text_on_front_layer", Part::All, "LAY-23"),
    ("missing_courtyard", Part::All, "LIB-12"),
    ("missing_footprint", Part::All, "LAY-1"),
    ("net_conflict", Part::All, "LAY-1"),
    ("nonmirrored_text_on_back_layer", Part::All, "LAY-23"),
    ("silk_over_copper", Part::All, "LAY-23"),
    ("text_height", Part::ItemsSay("Silkscreen"), "LAY-23"),
];

/// How many parts, nets and violations a finding names one by one in its message and facts; all of its parts and
/// nets are in its related subjects
const NAMED_MAX: usize = 4;
const FACTS_MAX: usize = 3;

/// The longest description of a violation that is repeated, characters
const DESCRIPTION_MAX: usize = 160;

/// Who reports a violation here instead of this check
enum Left {
    /// This check's id
    Check(&'static str),
    /// Nobody: it is about the installed libraries
    Libraries,
}

/// Whether the files the check `id` reads are there. What the analyses made of them does not matter: where no pin has
/// a role, `RAIL-5` does not run, and KiCad's undriven power pins are still its to judge.
fn reads_the_board(cx: &Ctx, id: &str) -> bool {
    let is_file = |n: &&Need| matches!(n, Need::Layout | Need::Drawing | Need::Geometry);
    crate::meta::check(id).is_some_and(|c| {
        let mut files = c.meta().needs.iter().filter(is_file);
        files.all(|n| !matches!(cx.availability(*n), Availability::Missing { .. }))
    })
}

fn left_to(cx: &Ctx, v: &Violation) -> Option<Left> {
    if LIBRARY_RULES.contains(&v.rule.as_str()) {
        return Some(Left::Libraries);
    }
    let (_, part, id) = COVERED.iter().find(|(rule, ..)| *rule == v.rule)?;
    let same = match part {
        Part::All => true,
        Part::ItemsSay(word) => {
            !v.items.is_empty() && v.items.iter().all(|i| i.description.contains(word))
        }
        Part::AllBut(word) => !v.description.contains(word),
    };
    (same && reads_the_board(cx, id)).then_some(Left::Check(id))
}

/// The parts and nets of the board that a violation names
#[derive(Default)]
struct Named {
    parts: Vec<PartId>,
    nets: Vec<NetId>,
}

impl Named {
    /// Reads the words of `text`. KiCad writes a net in brackets or parentheses; in those of a symbol's pin stand
    /// its name and type, so `is_symbol` leaves nets out.
    fn read(&mut self, cx: &Ctx, text: &str, is_symbol: bool) {
        let b = cx.board();
        let mut depth = 0_u32;
        let split = |c: char| c.is_whitespace() || "[](),;:'\"".contains(c);
        for piece in text.split_inclusive(split) {
            let word = piece.trim_end_matches(split);
            if depth == 0 {
                if let Some(p) = b.part_by_designator(word)
                    && !self.parts.contains(&p)
                {
                    self.parts.push(p);
                }
            } else if !is_symbol
                && let Some(n) = b.net_by_name(word)
                && !self.nets.contains(&n)
            {
                self.nets.push(n);
            }
            if piece.ends_with(['[', '(']) {
                depth += 1;
            } else if piece.ends_with([']', ')']) {
                depth = depth.saturating_sub(1);
            }
        }
    }
}

/// A text of the report as it can stand in a message: one line, not endless
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(DESCRIPTION_MAX)
        .collect()
}

fn severity_of(rule: &str, violations: &[&Violation]) -> Severity {
    if ALWAYS_ERRORS.contains(&rule) || violations.iter().any(|v| v.severity == "error") {
        Severity::Error
    } else {
        Severity::Warning
    }
}

/// The open violations of one rule in a report
fn finding(cx: &Ctx, report: &RuleReport, rule: &str, violations: &[&Violation]) -> Finding {
    let board = Subject::Board(cx.board_id);
    let checker = report.checker.name();
    let mut named = Named::default();
    for v in violations {
        named.read(cx, &v.description, false);
        for item in &v.items {
            named.read(
                cx,
                &item.description,
                item.description.starts_with("Symbol"),
            );
        }
    }
    let b = cx.board();
    let names = |mut all: Vec<&str>| {
        all.sort_by(|a, b| natural_cmp(a, b));
        crate::text::first_of(&all, NAMED_MAX)
    };
    let parts = names(
        named
            .parts
            .iter()
            .map(|p| b.part(*p).designator.as_str())
            .collect(),
    );
    let nets = names(named.nets.iter().map(|n| b.net(*n).name.as_str()).collect());
    let at = match (parts.is_empty(), nets.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!(", at {parts}"),
        (true, false) => format!(", on {nets}"),
        (false, false) => format!(", at {parts}, on {nets}"),
    };
    let first = plain(&violations[0].description);
    let alike = violations
        .iter()
        .all(|v| v.description == violations[0].description);
    let (count, what) = match violations.len() {
        1 => ("one violation".to_owned(), first),
        n if alike => (format!("{n} violations"), first),
        n => (format!("{n} violations"), format!("the first: {first}")),
    };
    let origin = Provenance::Derived {
        rule: format!("{checker} report {}", report.file),
    };
    let mut f = cx
        .finding(&META)
        .subject(board)
        .item(board, format!("{checker} {rule}"))
        .severity(severity_of(rule, violations))
        .related_parts(named.parts)
        .related_nets(named.nets)
        .message(format!(
            "KiCad's {checker} has {count} of `{rule}` open ({what}){at}"
        ))
        .fix(
            "open the checker in KiCad and fix each one, or exclude it there with a comment that says why, then make \
             the report again",
        );
    for (i, v) in violations.iter().enumerate() {
        let items: Vec<String> = v.items.iter().map(|i| plain(&i.description)).collect();
        // A waiver of the finding goes stale when a violation joins or leaves it
        f = f.input(
            format!("{checker} {rule}"),
            format!("{}|{}", v.description, items.join("|")),
        );
        if i < FACTS_MAX && !items.is_empty() {
            f = f.fact(
                format!("{rule} {}", i + 1),
                items.join("; "),
                origin.clone(),
            );
        }
    }
    if let Some(date) = &report.date {
        f = f.fact("report made", plain(date), origin);
    }
    if !report.newer.is_empty() {
        f = f.fact(
            "saved after the report",
            report.newer.join(", "),
            Provenance::Assumed {
                rule: "what the report says still holds".into(),
            },
        );
    }
    f.build()
}

/// Notes what the reports do not say: how old they are, what they leave out, which are missing
fn note_gaps(cx: &Ctx, found: &KicadReports) {
    for gap in &found.gaps {
        cx.note(format!("WIRE-19: {gap}"));
    }
    for report in &found.reports {
        let (checker, file) = (report.checker, &report.file);
        if !report.newer.is_empty() {
            cx.note(format!(
                "WIRE-19: {} saved after the {checker} report {file}: make the report again",
                crate::text::and_list(&report.newer)
            ));
        }
        let severities = report.severities.as_deref().unwrap_or_default();
        if !severities.is_empty() {
            let absent: Vec<&str> = ["error", "warning"]
                .into_iter()
                .filter(|s| !severities.iter().any(|have| have == s))
                .collect();
            if !absent.is_empty() {
                cx.note(format!(
                    "WIRE-19: the {checker} report {file} leaves out violations of severity {}: make it with \
                     --severity-all",
                    absent.join(" and ")
                ));
            }
        }
    }
    let has = |checker| found.reports.iter().any(|r| r.checker == checker);
    if !has(Checker::Erc) && Availability::of(Need::Drawing, cx) == Availability::Available {
        cx.note("WIRE-19: no report of KiCad's ERC, only of its DRC".into());
    }
    if !has(Checker::Drc) && cx.board().layout.is_some() {
        cx.note("WIRE-19: no report of KiCad's DRC, only of its ERC".into());
    }
}

/// Notes the violations that are not reported here, by who reports them
fn note_left(cx: &Ctx, checker: Checker, left: &BTreeMap<(&str, Option<&str>), usize>) {
    for who in [true, false] {
        let list: Vec<String> = left
            .iter()
            .filter(|((_, id), _)| id.is_some() == who)
            .map(|((rule, id), n)| match id {
                Some(id) => format!("{n} of `{rule}` ({id})"),
                None => format!("{n} of `{rule}`"),
            })
            .collect();
        if list.is_empty() {
            continue;
        }
        let why = if who {
            "left to the checks here that look for the same"
        } else {
            "left out, since they depend on the libraries of the PC that made the report"
        };
        cx.note(format!(
            "WIRE-19: {checker} violations {why}: {}",
            crate::text::and_list(&list)
        ));
    }
}

impl Check for Wire19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The violations of each report that are not excluded, one finding per rule
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(found) = cx.kicad_reports() else {
            return Vec::new();
        };
        note_gaps(cx, found);
        let mut out = Vec::new();
        for report in &found.reports {
            let mut open: BTreeMap<&str, Vec<&Violation>> = BTreeMap::new();
            let mut left: BTreeMap<(&str, Option<&str>), usize> = BTreeMap::new();
            for v in report.violations.iter().filter(|v| !v.excluded) {
                let rule = v.rule.as_str();
                match left_to(cx, v) {
                    None => open.entry(rule).or_default().push(v),
                    Some(Left::Check(id)) => *left.entry((rule, Some(id))).or_default() += 1,
                    Some(Left::Libraries) => *left.entry((rule, None)).or_default() += 1,
                }
            }
            note_left(cx, report.checker, &left);
            out.extend(
                open.iter()
                    .map(|(rule, violations)| finding(cx, report, rule, violations)),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Wire19));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kicad_report::parse;
    use crate::testing;
    use crate::{RunOptions, run};
    use std::sync::Arc;

    const SHEET: &str = "wire-19_open_drc";

    /// What the check says of the sheet with this DRC report and these design files saved after it
    fn with_report(violations: &str, newer: &[&str]) -> crate::Report {
        let text = format!(
            r#"{{"$schema": "https://schemas.kicad.org/drc.v1.json", "date": "2027-01-01T08:00:00",
                "included_severities": ["error"], "violations": [{violations}]}}"#
        );
        let mut report = parse("t-drc.json", &text).unwrap();
        report.newer = newer.iter().map(|n| (*n).to_owned()).collect();
        let opts = RunOptions {
            only: vec!["WIRE-19".into()],
            kicad_reports: Some(Arc::new(KicadReports {
                reports: vec![report],
                gaps: Vec::new(),
            })),
            ..RunOptions::default()
        };
        run(&testing::design(SHEET), &opts).unwrap()
    }

    fn violation(rule: &str, severity: &str, rest: &str) -> String {
        format!(
            r#"{{"type": "{rule}", "severity": "{severity}", "description": "d",
                "items": [{{"description": "Pad 1 [/VOUT] of R1 on F.Cu"}}]{rest}}}"#
        )
    }

    #[test]
    fn open_violations() {
        assert_eq!(
            testing::fingerprints(&Wire19, SHEET),
            [
                "WIRE-19:board wire-19_open_drc|item DRC clearance",
                "WIRE-19:board wire-19_open_drc|item DRC isolated_copper",
                "WIRE-19:board wire-19_open_drc|item DRC unconnected_items",
                "WIRE-19:board wire-19_open_drc|item DRC via_dangling",
            ]
        );
    }

    /// Its report lists only what the libraries of the PC and other checks account for
    #[test]
    fn a_clean_report() {
        assert!(testing::fingerprints(&Wire19, "wire-19_clean_erc").is_empty());
    }

    #[test]
    fn severities_follow_kicad_but_for_opens_and_shorts() {
        let all = [
            violation("shorting_items", "warning", ""),
            violation("track_width", "error", ""),
            violation("via_dangling", "warning", ""),
            violation("hole_to_hole", "error", r#", "excluded": true"#),
        ];
        let report = with_report(&all.join(","), &[]);
        let found: Vec<(Severity, &str)> = report
            .findings
            .iter()
            .map(|f| {
                let rule = f.fingerprint.rsplit(' ').next().unwrap();
                (f.severity(), rule)
            })
            .collect();
        assert_eq!(found.len(), 3, "{found:?}");
        for want in [
            (Severity::Error, "shorting_items"),
            (Severity::Error, "track_width"),
            (Severity::Warning, "via_dangling"),
        ] {
            assert!(found.contains(&want), "{want:?} in {found:?}");
        }
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.message.contains("severity warning")),
            "{:?}",
            report.notes
        );
    }

    /// `LAY-1` compares the nets of pads itself; the flag of the BOM it does not
    #[test]
    fn what_a_check_here_covers_is_left_to_it() {
        let flag = r#"{"type": "footprint_symbol_mismatch", "severity": "warning",
            "description": "'Exclude from bill of materials' settings differ", "items": []}"#;
        let all = [violation("net_conflict", "warning", ""), flag.to_owned()];
        let report = with_report(&all.join(","), &[]);
        assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
        assert!(
            report.findings[0]
                .fingerprint
                .ends_with("footprint_symbol_mismatch")
        );
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.message.contains("1 of `net_conflict` (LAY-1)")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn a_report_older_than_the_board_is_an_estimate() {
        let one = violation("track_width", "error", "");
        let now = with_report(&one, &[]);
        let old = with_report(&one, &["a.kicad_pcb"]);
        assert_eq!(now.findings[0].confidence, crate::Confidence::Certain);
        assert_eq!(old.findings[0].confidence, crate::Confidence::Estimate);
        assert!(old.notes.iter().any(|n| n.message.contains("a.kicad_pcb")));
    }

    #[test]
    fn every_covering_check_is_registered() {
        for (rule, _, id) in COVERED {
            assert!(crate::meta::check(id).is_some(), "{rule}: {id}");
        }
    }
}
