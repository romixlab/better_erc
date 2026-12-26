//! The result of a run: [`Report`], serialisable to JSON with a versioned schema, compared with a baseline report,
//! and rendered as text, Markdown ([`markdown`]) and SARIF 2.1 ([`sarif`]).

pub mod alike;
mod list;
pub mod markdown;
mod needles;
pub mod sarif;
mod text;

use crate::catalogue::catalogue;
use crate::finding::{BaselineState, Finding, NotRun};
use crate::link::names;
use crate::meta::{Severity, Tier};
use crate::project_file::waiver::WaiverOutcome;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write;

/// The version of the JSON schema of [`Report`]; bumped on any incompatible change
pub const SCHEMA_VERSION: u32 = 2;

/// Everything a run found and did
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// [`SCHEMA_VERSION`]
    pub schema: u32,
    /// `better_erc 0.4.0`
    pub tool: String,
    pub summary: Summary,
    /// Every catalogue check: ran, not run (why) or planned, in catalogue order
    pub checks: Vec<CheckStatus>,
    /// Findings of the rules (certain or estimate), worst first, by category
    pub findings: Vec<Finding>,
    /// Candidates of the judgement checks, for a human or an LLM
    pub candidates: Vec<Finding>,
    /// Import notes, analysis notes, coverage notes
    pub notes: Vec<Note>,
    pub timing: Timing,
    /// The delta to a baseline report, when the run was compared with one ([`Report::compare`])
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<Delta>,
    /// The project file's waivers and what each met ([`crate::project_file::waiver::apply`])
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waivers: Vec<WaiverOutcome>,
    /// Where each needle of the position links landed (NET-13)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needles: Vec<crate::needles::NeedleTable>,
}

/// What changed against a baseline report: each finding is marked new or unchanged, and the baseline's findings
/// that are gone are kept here
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Delta {
    /// The baseline's tool line (`better_erc 0.3.8`)
    pub tool: String,
    pub new: usize,
    pub unchanged: usize,
    /// Findings of the baseline this run no longer has
    pub fixed: Vec<Finding>,
}

/// The design and the counts
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub boards: Vec<BoardSummary>,
    /// The variant checked, `None` for the base design
    pub variant: Option<String>,
    pub errors: usize,
    pub warnings: usize,
    pub suggestions: usize,
    pub infos: usize,
    /// Findings a waiver applies to, out of the counts above
    #[serde(default)]
    pub waived: usize,
    /// Findings folded under the one that names their cause ([`crate::cause`]), out of the counts above
    #[serde(default)]
    pub folded: usize,
    /// Findings folded under another of the same check on the same sheet, out of the counts above
    #[serde(default)]
    pub repeats: usize,
    /// How many findings facts about the board made less severe, by the facts as the project file states them
    /// (CFG-15); each is in the counts of its lower severity
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub toned_down: BTreeMap<String, usize>,
    pub candidates: usize,
    pub ran: usize,
    pub not_run: usize,
    pub planned: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BoardSummary {
    pub name: String,
    /// `kicad`, `kicad-netlist`, `altium`, `orcad`
    pub tool: String,
    pub sheets: usize,
    /// Real components (no power symbols)
    pub parts: usize,
    pub nets: usize,
    pub variants: Vec<String>,
    pub layout: bool,
    /// Of a linked board: what it has by itself, out of the summary's counts (CFG-14)
    #[serde(default, skip_serializing_if = "OwnCounts::is_empty")]
    pub own: OwnCounts,
}

/// The findings that a linked board has by itself ([`Finding::linked_own`]), without the waived and the folded ones
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnCounts {
    pub errors: usize,
    pub warnings: usize,
    pub suggestions: usize,
    pub infos: usize,
}

impl OwnCounts {
    pub(crate) fn of<'f>(findings: impl IntoIterator<Item = &'f Finding>) -> OwnCounts {
        let mut out = OwnCounts::default();
        let own = findings
            .into_iter()
            .filter(|f| f.linked_own && !f.waived() && f.folded_into.is_none());
        for f in own {
            let count = match f.severity {
                Severity::Error => &mut out.errors,
                Severity::Warning => &mut out.warnings,
                Severity::Suggestion => &mut out.suggestions,
                Severity::Info => &mut out.infos,
            };
            *count += 1;
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        *self == OwnCounts::default()
    }
}

impl Summary {
    /// `3 toned down by host_board = true, 1 by stage = "study"`; `None` when no fact lowered a finding
    pub fn toned_down_text(&self) -> Option<String> {
        let mut counts = self.toned_down.iter().map(|(by, n)| format!("{n} by {by}"));
        let first = counts.next()?.replacen(" by ", " toned down by ", 1);
        let all: Vec<String> = std::iter::once(first).chain(counts).collect();
        Some(all.join(", "))
    }
}

impl BoardSummary {
    /// `sensor: 6 errors, 40 warnings of its own; check it by itself`, for a linked board that has some
    pub fn own_line(&self) -> Option<String> {
        let own = &self.own;
        let counts = [
            (own.errors, "error"),
            (own.warnings, "warning"),
            (own.suggestions, "suggestion"),
        ];
        let counts = counts.iter().filter(|(n, _)| *n > 0);
        let mut counts: Vec<String> = counts.map(|(n, w)| plural(*n, w)).collect();
        if own.infos > 0 {
            counts.push(format!("{} info", own.infos));
        }
        let line = format!(
            "{}: {} of its own; check it by itself",
            self.name,
            counts.join(", ")
        );
        (!counts.is_empty()).then_some(line)
    }
}

/// What happened to one catalogue check
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckStatus {
    pub id: String,
    pub title: String,
    pub severity: Severity,
    pub tier: Tier,
    #[serde(flatten)]
    pub status: Status,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum Status {
    /// It ran on every board: its finding count and time
    Ran { findings: usize, micros: u64 },
    /// A need was missing
    NotRun(NotRun),
    /// In the catalogue, no code yet
    Planned,
}

/// Something the reader should know that is not a finding
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// `import`, `analysis`, `coverage`, `facts`
    pub kind: String,
    /// Where (a file and element for import notes, a board for the others)
    pub at: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    /// The checks, wall clock (they run in parallel)
    pub checks_micros: u64,
    /// The whole run
    pub total_micros: u64,
}

impl Report {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a report serialises")
    }

    pub fn from_json(text: &str) -> Result<Report, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// Compares the findings with a previous report's (architecture 4.4): a finding is new or unchanged by board and
    /// fingerprint (a fingerprint found twice in the baseline matches two findings), the baseline's findings
    /// without a match are fixed. Candidates are not compared: they are lists to judge, not verdicts. Nor is what a
    /// linked board has by itself (CFG-14).
    pub fn compare(&mut self, baseline: &Report) {
        let mut left: BTreeMap<(String, String), usize> = BTreeMap::new();
        for f in baseline.findings.iter().filter(|f| !f.linked_own) {
            *left.entry(names::stored_key(f)).or_default() += 1;
        }
        // An older baseline lists what a linked board has by itself: those are not fixed, and say nothing of a finding
        // that is listed now
        let own = self.findings.iter().filter(|f| f.linked_own);
        for f in own {
            take(&mut left, f);
        }
        let (mut new, mut unchanged) = (0, 0);
        for f in self.findings.iter_mut().filter(|f| !f.linked_own) {
            let state = if take(&mut left, f) {
                unchanged += 1;
                BaselineState::Unchanged
            } else {
                new += 1;
                BaselineState::New
            };
            f.baseline = Some(state);
        }
        let mut fixed = Vec::new();
        let listed = baseline.findings.iter().filter(|f| !f.linked_own);
        for f in listed.rev() {
            if let Some(n) = left.get_mut(&names::stored_key(f))
                && *n > 0
            {
                *n -= 1;
                fixed.push(f.clone());
            }
        }
        fixed.reverse();
        self.baseline = Some(Delta {
            tool: baseline.tool.clone(),
            new,
            unchanged,
            fixed,
        });
    }

    /// What the linked boards have by themselves, findings and candidates (CFG-14)
    pub fn linked_own(&self) -> impl Iterator<Item = &Finding> {
        let all = self.findings.iter().chain(&self.candidates);
        all.filter(|f| f.linked_own)
    }

    /// [`BoardSummary::own_line`] of each linked board that has findings by itself
    pub fn own_lines(&self) -> impl Iterator<Item = String> {
        self.summary
            .boards
            .iter()
            .filter_map(BoardSummary::own_line)
    }

    /// The checks that did not run, with why
    pub fn not_run(&self) -> impl Iterator<Item = &NotRun> {
        self.checks.iter().filter_map(|c| match &c.status {
            Status::NotRun(n) => Some(n),
            _ => None,
        })
    }

    /// Plain text: findings worst first and grouped by category (in catalogue order), the findings of the style
    /// checks ([`crate::STYLE`]) as a group of their own, candidates, the checks
    /// that did not run with what would enable them, notes, the baseline delta, and a summary line
    pub fn to_text(&self) -> String {
        self.to_text_with(Render::default())
    }

    /// [`Report::to_text`] with ANSI colours (severity, headings, new findings), for a terminal; a writer like
    /// `anstream` strips them again on a pipe or with `NO_COLOR`
    pub fn to_text_color(&self) -> String {
        self.to_text_with(Render {
            color: true,
            ..Render::default()
        })
    }

    /// [`Report::to_text`] as `render` says: coloured or not, with or without the related subjects
    pub fn to_text_with(&self, render: Render) -> String {
        let st = text::Styles::new(render.color);
        let mut out = String::new();
        for b in &self.summary.boards {
            let variant = self
                .summary
                .variant
                .as_ref()
                .map_or(String::new(), |v| format!(", variant {v}"));
            writeln!(
                out,
                "{}{}{} ({}: {} sheets, {} parts, {} nets{}{variant})",
                st.bold.render(),
                b.name,
                st.bold.render_reset(),
                b.tool,
                b.sheets,
                b.parts,
                b.nets,
                if b.layout { ", layout" } else { "" }
            )
            .unwrap();
        }
        let cat = catalogue();
        let mut category = None;
        let (lines, style) = list::split_style(list::lines(of_host(&self.findings), render.merge));
        for l in &lines {
            let c = l.check().split('-').next().unwrap_or("");
            if category != Some(c) {
                category = Some(c);
                let title = cat
                    .categories
                    .iter()
                    .find(|x| x.id == c)
                    .map_or(c, |x| x.title.as_str());
                writeln!(
                    out,
                    "\n{}{c} - {title}{}",
                    st.bold.render(),
                    st.bold.render_reset()
                )
                .unwrap();
            }
            text::write_lines(&mut out, l, &st, render);
        }
        if style.count > 0 {
            writeln!(
                out,
                "\n{}Drawing style ({}){}",
                st.bold.render(),
                style.count,
                st.bold.render_reset()
            )
            .unwrap();
            for l in &style.lines {
                text::write_lines(&mut out, l, &st, render);
            }
        }
        if of_host(&self.candidates).next().is_some() {
            writeln!(
                out,
                "\n{}Candidates (to judge){}",
                st.bold.render(),
                st.bold.render_reset()
            )
            .unwrap();
            text::write_findings(&mut out, of_host(&self.candidates), &st, render);
        }
        let owns: Vec<String> = self.own_lines().collect();
        if !owns.is_empty() {
            let (bold, reset) = (st.bold.render(), st.bold.render_reset());
            writeln!(out, "\n{bold}Linked boards by themselves{reset}").unwrap();
            for line in owns {
                writeln!(out, "  {line}").unwrap();
            }
            if render.linked {
                text::write_findings(&mut out, self.linked_own(), &st, render);
            }
        }
        if let Some(d) = &self.baseline
            && !d.fixed.is_empty()
        {
            writeln!(
                out,
                "\n{}Fixed since the baseline{}",
                st.bold.render(),
                st.bold.render_reset()
            )
            .unwrap();
            text::write_findings(&mut out, &d.fixed, &st, render);
        }
        let not_run: Vec<&NotRun> = self.not_run().collect();
        if !not_run.is_empty() {
            writeln!(
                out,
                "\n{}Not run{}",
                st.bold.render(),
                st.bold.render_reset()
            )
            .unwrap();
            for n in not_run {
                writeln!(out, "  {:<8} needs {}: {}", n.check, n.need, n.hint).unwrap();
            }
        }
        for t in &self.needles {
            let h = needles::heading(t);
            writeln!(out, "\n{}{h}{}", st.bold.render(), st.bold.render_reset()).unwrap();
            needles::text(&mut out, t);
        }
        if !self.notes.is_empty() {
            writeln!(out, "\n{}Notes{}", st.bold.render(), st.bold.render_reset()).unwrap();
            for n in &self.notes {
                writeln!(out, "  {} {}: {}", n.kind, n.at, n.message).unwrap();
            }
        }
        writeln!(out, "\n{}", self.summary_line()).unwrap();
        out
    }

    /// `2 errors, 0 warnings, ... · checks: 11 ran, 0 not run, 502 planned · 3 ms`, with the baseline delta when
    /// there is one
    pub fn summary_line(&self) -> String {
        let s = &self.summary;
        let baseline = self.baseline.as_ref().map_or(String::new(), |d| {
            format!(
                " · baseline: {} new, {} unchanged, {} fixed",
                d.new,
                d.unchanged,
                d.fixed.len()
            )
        });
        let waived = if s.waived > 0 {
            format!(", {} waived", s.waived)
        } else {
            String::new()
        };
        let repeats = if s.repeats > 0 {
            format!(", {} repeated on a sheet", s.repeats)
        } else {
            String::new()
        };
        let folded = if s.folded > 0 {
            format!(", {} under their cause", s.folded)
        } else {
            String::new()
        };
        let toned_down = s
            .toned_down_text()
            .map_or(String::new(), |t| format!(" · {t}"));
        format!(
            "{}, {}, {}, {} info, {}{waived}{repeats}{folded}{toned_down}{baseline} · checks: {} ran, {} not run, {} planned · {} ms",
            plural(s.errors, "error"),
            plural(s.warnings, "warning"),
            plural(s.suggestions, "suggestion"),
            s.infos,
            plural(s.candidates, "candidate"),
            s.ran,
            s.not_run,
            s.planned,
            self.timing.total_micros / 1000
        )
    }
}

/// The findings that a report lists: all but those a linked board has by itself
fn of_host(findings: &[Finding]) -> impl Iterator<Item = &Finding> {
    findings.iter().filter(|f| !f.linked_own)
}

/// Takes one of the baseline's findings that `f` is
fn take(left: &mut BTreeMap<(String, String), usize>, f: &Finding) -> bool {
    names::keys(f).any(|key| match left.get_mut(&key) {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    })
}

pub(crate) fn plural(n: usize, w: &str) -> String {
    format!("{n} {w}{}", if n == 1 { "" } else { "s" })
}

/// How [`Report::to_text_with`], [`Report::to_markdown_with`] and [`Report::to_sarif_with`] render: the default
/// is plain, with the related subjects, similar findings in blocks
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Render {
    /// ANSI colours, text only
    pub color: bool,
    /// [`Finding::related`]: a dim `related:` line in text, a line in the Markdown subjects cell, SARIF
    /// `relatedLocations`
    pub related: bool,
    /// Show the findings of one check and severity that say the same as one block that names each of them
    /// ([`alike`]), without their facts and input hashes; text and Markdown only, SARIF has each finding whole
    pub merge: bool,
    /// List what the linked boards have by themselves too ([`Finding::linked_own`]), not only its counts
    pub linked: bool,
}

impl Default for Render {
    fn default() -> Self {
        Render {
            color: false,
            related: true,
            merge: true,
            linked: false,
        }
    }
}
