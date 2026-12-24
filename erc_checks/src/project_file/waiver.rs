//! `[[waiver]]`: a finding accepted for this project, keyed by its fingerprint, optionally pinned to the hash of
//! the inputs that were judged. Applied after the run: a waived finding stays in the report, marked, and does not
//! fail the run; a waiver whose input hash no longer matches, or whose expiry has passed, is not applied and says
//! why.

use crate::catalogue::catalogue;
use crate::finding::Finding;
use crate::link::{LinkedDef, names};
use crate::report::{Report, Status};
use crate::short_id;
use erc_model::Time;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// One `[[waiver]]` entry
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiver {
    /// The finding's fingerprint (`I2C-1:net /SDA|part R5`)
    pub fingerprint: String,
    /// Only on this board, when the design has several
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<String>,
    /// The finding's input hash when it was judged (`in1:...`); a different hash now makes the waiver stale
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_hash: Option<String>,
    pub who: String,
    pub date: Time,
    pub reason: String,
    /// The day after which it no longer applies
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<Time>,
}

/// Who accepted a finding, when and why
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Accepted {
    pub who: String,
    pub reason: String,
    pub date: Time,
    /// The day after which it no longer applies
    pub expires: Option<Time>,
}

/// `git config user.name` as it is in `dir`, when git is there and it is set. It starts a program: not for the thread
/// of a UI.
pub fn git_user(dir: &Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["config", "user.name"])
        .current_dir(dir)
        .output()
        .ok()?;
    let name = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// What became of a waiver on one finding
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum WaiverStatus {
    /// The finding is waived
    Applied,
    /// The inputs judged changed: the finding stands
    Stale {
        /// The hash the waiver holds
        was: String,
        /// The finding's hash now, `None` when the check no longer gives one
        now: Option<String>,
    },
    /// Past its expiry: the finding stands
    Expired,
}

/// A waiver as it met a finding, on the finding
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingWaiver {
    #[serde(flatten)]
    pub status: WaiverStatus,
    pub who: String,
    pub date: Time,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<Time>,
    /// The linked board whose own project file has the waiver (CFG-14); `None` for the host's
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked: Option<String>,
}

/// A waiver of the project file and what it met, on the report
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaiverOutcome {
    pub waiver: Waiver,
    /// What it did to the findings it matched; `None` when it matched none: the finding is fixed, its subjects
    /// changed, or its check did not run
    pub status: Option<WaiverStatus>,
    /// The findings it matched
    pub findings: usize,
}

impl Waiver {
    /// A waiver of `finding`, pinned to its input hash. In a design of several `boards` it is for the finding's own.
    pub fn of(finding: &Finding, boards: usize, accepted: &Accepted) -> Waiver {
        Waiver {
            fingerprint: finding.fingerprint.clone(),
            board: (boards > 1 || finding.identity.is_unqualified).then(|| finding.board.clone()),
            input_hash: finding.input_hash.clone(),
            who: accepted.who.clone(),
            date: accepted.date,
            reason: accepted.reason.clone(),
            expires: accepted.expires,
        }
    }

    /// Whether it is for this finding, as a waiver of the host's project file. A fingerprint that does not say which
    /// linked board it is on matches only a waiver that does.
    pub fn is_for(&self, f: &Finding) -> bool {
        let board = self.board.as_deref();
        (board.is_some() || !f.identity.is_unqualified) && names::means(f, &self.fingerprint, board)
    }

    /// Whether it is for this finding, as a waiver in the project file of the linked board `def`. It covers only what
    /// the board has by itself, never what the host or the joint brings.
    fn matches_own(&self, f: &Finding, def: &LinkedDef) -> bool {
        let is_board = |b: &String| def.board.as_ref().is_some_and(|own| own.name == *b);
        f.linked_own
            && f.identity.by_itself.as_ref() == Some(&self.fingerprint)
            && self.board.as_ref().is_none_or(is_board)
    }

    /// What it does to a finding it matches, on `today`
    fn judge(&self, f: &Finding, today: Time) -> WaiverStatus {
        if let Some(was) = &self.input_hash
            && f.input_hash.as_ref() != Some(was)
        {
            return WaiverStatus::Stale {
                was: was.clone(),
                now: f.input_hash.clone(),
            };
        }
        match self.expires {
            // An expiry date covers that whole day
            Some(e) if today.0 >= e.0 + 86_400 => WaiverStatus::Expired,
            _ => WaiverStatus::Applied,
        }
    }
}

impl FindingWaiver {
    fn new(waiver: &Waiver, status: WaiverStatus, linked: Option<&str>) -> FindingWaiver {
        FindingWaiver {
            status,
            who: waiver.who.clone(),
            date: waiver.date,
            reason: waiver.reason.clone(),
            expires: waiver.expires,
            linked: linked.map(str::to_owned),
        }
    }

    /// Whether the finding is waived
    pub fn applied(&self) -> bool {
        self.status == WaiverStatus::Applied
    }
}

/// Applies the waivers to the report's findings and candidates, on `today`: marks each finding a waiver matches,
/// takes the waived ones out of the severity counts into `summary.waived`, folds the rest again (a waived finding is
/// no [cause](crate::cause)), and lists every waiver with what it met. The findings that a linked board has by itself
/// (CFG-14) meet the waivers of that board's own project file too, after the host's; these are not listed.
pub fn apply(
    report: &mut Report,
    waivers: &[Waiver],
    linked: &BTreeMap<String, LinkedDef>,
    today: Time,
) {
    let mut outcomes: Vec<WaiverOutcome> = waivers
        .iter()
        .map(|w| WaiverOutcome {
            waiver: w.clone(),
            status: None,
            findings: 0,
        })
        .collect();
    for f in report
        .findings
        .iter_mut()
        .chain(report.candidates.iter_mut())
    {
        // The first waiver that applies wins; else the first that matched, to say why it did not
        let mut chosen: Option<(usize, WaiverStatus)> = None;
        for (i, w) in waivers.iter().enumerate() {
            if !w.is_for(f) {
                continue;
            }
            let status = w.judge(f, today);
            outcomes[i].findings += 1;
            if outcomes[i].status != Some(WaiverStatus::Applied) {
                outcomes[i].status = Some(status.clone());
            }
            let better = status == WaiverStatus::Applied
                && chosen
                    .as_ref()
                    .is_none_or(|(_, s)| *s != WaiverStatus::Applied);
            if chosen.is_none() || better {
                chosen = Some((i, status));
            }
        }
        if let Some((i, status)) = chosen {
            f.waiver = Some(FindingWaiver::new(&waivers[i], status, None));
        }
        if f.linked_own && !f.waived() {
            let own = own_waiver(f, linked, today);
            let is_better = |own: &FindingWaiver| own.applied() || f.waiver.is_none();
            if let Some(own) = own.filter(is_better) {
                f.waiver = Some(own);
            }
        }
    }
    crate::engine::settle(report);
    report.waivers = outcomes;
}

/// What the project file of the linked board that a finding is on waives of it: the first waiver that applies, else
/// the first that matched
fn own_waiver(
    f: &Finding,
    linked: &BTreeMap<String, LinkedDef>,
    today: Time,
) -> Option<FindingWaiver> {
    let entry = f.board.split_once('@').map_or(&*f.board, |(name, _)| name);
    let def = linked.get(entry)?;
    let waivers = &def.project.waivers;
    let met = waivers.iter().filter(|w| w.matches_own(f, def));
    let mut met: Vec<FindingWaiver> = met
        .map(|w| FindingWaiver::new(w, w.judge(f, today), Some(entry)))
        .collect();
    met.sort_by_key(|w| !w.applied());
    met.into_iter().next()
}

/// Whether a run with the selectors `only` could show the finding of a waiver that matched none: its check ran, and
/// no finding id (`#k3f`) left findings out. A check id the catalogue does not have never runs, so its waiver is
/// always judged.
pub(crate) fn judged(w: &Waiver, report: &Report, only: &[String]) -> bool {
    let id = w
        .fingerprint
        .split_once(':')
        .map_or(w.fingerprint.as_str(), |(id, _)| id);
    if catalogue().entry(id).is_none() {
        return true;
    }
    !only.iter().any(|o| short_id::is_query(o))
        && report
            .checks
            .iter()
            .any(|c| c.id == id && matches!(c.status, Status::Ran { .. }))
}

/// A day as `2026-11-25`
pub fn day(t: Time) -> String {
    let mut s = t.to_string();
    s.truncate(10);
    s
}
