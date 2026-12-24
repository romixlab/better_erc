//! The findings of two revisions of a design compared (RPT-30): what a change brought and what it took away.
//!
//! Both sides are checked by this berc, the older one with the project file, the parts snapshot and the libraries of
//! its own revision, so a difference comes from the design and not from the checks.

use super::git::Wanted;
use super::older::Place;
use super::revision::{Revision, RevisionError};
use crate::{CheckOptions, Finding, OpenOptions, Project, Report, RunOptions, Status};
use erc_checks::project_file;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What changed in the findings from the older revision to the open design. A finding waived on both sides is in none
/// of the three.
///
/// A finding that both sides have and only one waives is listed too, with the waiver in [`Finding::waiver`]
/// ([`FindingsChange::waiver_only`]): in [`FindingsChange::gone`] the open design waives it, in
/// [`FindingsChange::added`] the older one did.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FindingsChange {
    /// Findings the open design does not have, and those it waives now
    pub gone: Vec<Finding>,
    /// Findings the older revision did not have, and those it waived
    pub added: Vec<Finding>,
    /// How many both have, waived in neither
    pub same: usize,
}

impl FindingsChange {
    /// The change from the report `old` to `new`. Findings match by board and fingerprint, one found twice needs two
    /// matches; the own boards are the same board whatever their names. A finding of a check that did not run for
    /// `new` is not gone, and is left out. So is what a linked board has by itself (CFG-14): it is no change of this
    /// design.
    pub fn between<'n>(old: &'n Report, new: &'n Report) -> FindingsChange {
        let ran: BTreeSet<&str> = new
            .checks
            .iter()
            .filter(|check| matches!(check.status, Status::Ran { .. }))
            .map(|check| check.id.as_str())
            .collect();
        // The older findings without a match yet, by their place in the report
        let mut left: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
        for (i, finding) in old.findings.iter().enumerate() {
            left.entry(key(old, finding)).or_default().push(i);
        }
        let mut take = |finding: &'n Finding, fits: &dyn Fn(&Finding) -> bool| {
            let candidates = left.get_mut(&key(new, finding))?;
            let at = candidates.iter().position(|i| fits(&old.findings[*i]))?;
            Some(&old.findings[candidates.remove(at)])
        };
        let mut out = FindingsChange::default();
        for finding in new.findings.iter().filter(|f| f.linked_own) {
            take(finding, &|_| true);
        }
        // Those waived alike pair first
        let mut unmatched = Vec::new();
        for finding in new.findings.iter().filter(|f| !f.linked_own) {
            match take(finding, &|was| {
                !was.linked_own && was.waived() == finding.waived()
            }) {
                Some(_) if finding.waived() => {}
                Some(_) => out.same += 1,
                None => unmatched.push(finding),
            }
        }
        for finding in unmatched {
            match take(finding, &|was| !was.linked_own) {
                Some(_) if finding.waived() => out.gone.push(finding.clone()),
                Some(was) => out.added.push(Finding {
                    waiver: was.waiver.clone(),
                    ..finding.clone()
                }),
                None if finding.waived() => {}
                None => out.added.push(finding.clone()),
            }
        }
        let left: BTreeSet<usize> = left.into_values().flatten().collect();
        let left = left.into_iter().map(|i| &old.findings[i]);
        let gone = left.filter(|f| !f.waived() && !f.linked_own && ran.contains(f.check.as_str()));
        out.gone.extend(gone.cloned());
        out
    }

    /// Whether a finding listed here is on both sides and only its waiver came or went
    pub fn waiver_only(finding: &Finding) -> bool {
        finding.waived()
    }

    /// Whether the findings are the same
    pub fn is_empty(&self) -> bool {
        self.gone.is_empty() && self.added.is_empty()
    }
}

/// What a finding is matched by: the board, empty for the design's own, and the fingerprint
fn key<'r>(report: &'r Report, finding: &'r Finding) -> (&'r str, &'r str) {
    let own = report.summary.boards.first();
    let board = if own.is_some_and(|own| own.name == finding.board) {
        ""
    } else {
        finding.board.as_str()
    };
    (board, &finding.fingerprint)
}

/// Checks the older revision `old` of the design with the main file `main`, in the variant `new` was checked in, and
/// compares its findings with those of `new`. `opts` is what the open design was opened with: KiCad's font and the
/// caller's settings are the same on both sides. It reads files, runs all checks and may run git: not for the thread of
/// a UI.
///
/// # Errors
///
/// The older revision cannot be read or checked: it, its project file, its parts snapshot or a linked board; a
/// linked board outside the repository has no older state to check.
pub fn compare_findings(
    new: &Report,
    main: &Path,
    old: &Revision,
    opts: &OpenOptions,
) -> Result<FindingsChange, RevisionError> {
    let older = check_older(main, old, new.summary.variant.as_deref(), opts)?;
    Ok(FindingsChange::between(&older, new))
}

/// The report of the older revision `old` in `variant`, by its own project file under the settings of `opts`
///
/// # Errors
///
/// Those of [`compare_findings`].
pub fn check_older(
    main: &Path,
    old: &Revision,
    variant: Option<&str>,
    opts: &OpenOptions,
) -> Result<Report, RevisionError> {
    let place = Place::of(main, old, Wanted::Check)?;
    let file = project_file::find(&place.dir, &place.main)
        .map(|name| project_file::load(&place.dir, &name))
        .transpose()
        .map_err(|e| place.error(&e.to_string()))?;
    let mut linked = file.iter().flat_map(|file| file.config.linked.values());
    if let Some(error) = linked.find_map(|def| place.outside(&def.path)) {
        return Err(error);
    }
    let opts = OpenOptions {
        // Kept imports are of the files on disk, a commit's are gone after this
        boards: None,
        ..opts.clone()
    };
    let main = place.dir.join(&place.main);
    let opened = Project::open_with(&main, &opts, &mut |_| {});
    let project = opened.map_err(|e| place.error(&e.to_string()))?;
    let options = CheckOptions {
        run: RunOptions {
            variant: variant.map(str::to_owned),
            config: opts.config.clone(),
            ..RunOptions::default()
        },
        ..CheckOptions::default()
    };
    let run = project.check(&options);
    run.map(|run| run.report)
        .map_err(|e| place.error(&e.to_string()))
}
