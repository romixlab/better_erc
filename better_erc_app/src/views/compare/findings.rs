//! The findings that are new and gone since the older revision, as rows, and how far their comparison is.

use super::open::{Names, Open};
use super::panel::CompareFilter;
use super::query::{Answer, FindingsAnswer};
use super::rows::{Change, Found, Row};
use crate::draw::GroupCount;
use crate::session::Reply;
use better_erc::Finding;
use better_erc::diff::revision_findings::FindingsChange;
use better_erc::model::natural_cmp;
use better_erc::workspace::query::Named;
use better_erc::workspace::{ItemRef, Selection};
use std::sync::Arc;

/// The findings that differ between the two revisions
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindingRows {
    /// The new ones, then those that are gone, each by severity and check
    pub rows: Vec<Row>,
    /// How many findings both have
    pub same: usize,
}

impl FindingRows {
    pub(super) fn new(change: &FindingsChange, on: &Selection) -> FindingRows {
        let open = Open::new(on);
        let linked = open.as_ref().is_some_and(Open::has_linked_boards);
        // Every item by its name: only findings that are gone ask for it
        let names = match change.gone.is_empty() {
            true => None,
            false => open.as_ref().map(Open::names),
        };
        let added = change.added.iter().map(|finding| {
            let items = open.as_ref().map(|open| by_id(open, finding));
            row(finding, Change::Added, items.unwrap_or_default(), linked)
        });
        let gone = change.gone.iter().map(|finding| {
            let items = names.as_ref().map(|names: &Names<'_>| names.items(finding));
            row(finding, Change::Removed, items.unwrap_or_default(), linked)
        });
        let mut rows: Vec<Row> = added.chain(gone).collect();
        rows.sort_by(|a, b| {
            (a.change, a.severity)
                .cmp(&(b.change, b.severity))
                .then_with(|| natural_cmp(&a.name, &b.name))
        });
        FindingRows {
            rows,
            same: change.same,
        }
    }

    /// The rows that have `text` in them, in order
    pub(super) fn shown(&self, text: &str) -> Vec<usize> {
        let text = text.trim().to_lowercase();
        (0..self.rows.len())
            .filter(|i| self.rows[*i].has(&text))
            .collect()
    }
}

/// The items a finding of the open design is about, each net with its members on every board
fn by_id(open: &Open<'_>, finding: &Finding) -> Vec<ItemRef> {
    let mut items: Vec<ItemRef> = Vec::new();
    for item in finding.subjects.iter().flat_map(|s| open.items(s.subject)) {
        if !items.contains(&item) {
            items.push(item);
        }
    }
    items
}

fn row(finding: &Finding, change: Change, items: Vec<ItemRef>, has_linked: bool) -> Row {
    let mut what = Vec::new();
    if FindingsChange::waiver_only(finding) {
        what.push(match change {
            Change::Removed => "waived now, still found".to_owned(),
            _ => "no longer waived, found before too".to_owned(),
        });
    }
    if let Some(cause) = &finding.folded_into {
        what.push(format!("follows from {}", cause.check));
    }
    if has_linked {
        what.push(format!("on {}", finding.board));
    }
    let message = vec![finding.message.clone()];
    let (before, now) = match change {
        Change::Removed => (message, Vec::new()),
        _ => (Vec::new(), message),
    };
    Row {
        found: items.first().cloned().map(|item| Found {
            named: Named {
                item,
                name: finding.check.clone(),
            },
            members: items,
        }),
        severity: Some(finding.severity),
        what,
        before,
        now,
        ..Row::new(CompareFilter::Findings, &finding.check, change)
    }
}

/// How far the comparison of the findings is
#[derive(Clone, Copy)]
pub(super) enum Findings<'a> {
    /// The older revision is being checked
    Pending,
    /// Why they could not be compared
    Failed(&'a str),
    Known {
        answer: &'a Arc<FindingsAnswer>,
        found: &'a FindingRows,
        /// They are from before the open design changed, and are being compared again
        is_old: bool,
    },
}

impl<'a> Findings<'a> {
    pub(super) fn of(reply: &'a Reply<FindingsAnswer>) -> Findings<'a> {
        match (reply.value.as_ref(), &reply.error) {
            // An answer from before the open design changed is of no use beside an error
            (_, Some(why)) => Findings::Failed(why),
            (Some(answer), None) => match &**answer {
                Some(Ok(found)) => Findings::Known {
                    answer,
                    found,
                    is_old: reply.pending,
                },
                Some(Err(why)) => Findings::Failed(why),
                None => Findings::Failed("no project is selected"),
            },
            (None, None) => Findings::Pending,
        }
    }

    pub(super) fn rows(self) -> &'a [Row] {
        match self {
            Findings::Known { found, .. } => &found.rows,
            Findings::Pending | Findings::Failed(_) => &[],
        }
    }

    /// How many are new or gone, for the panel
    pub(super) fn count(self) -> GroupCount {
        match self {
            Findings::Pending => GroupCount::Text("checking".to_owned()),
            Findings::Failed(why) => GroupCount::Unknown(why.to_owned()),
            Findings::Known { found, .. } => GroupCount::Known(found.rows.len()),
        }
    }
}

/// How many rows the page has of both answers; `None` while the design's own are not known or there is none
pub(super) fn total(changes: Option<&Answer>, findings: Option<Findings<'_>>) -> Option<usize> {
    let Some(Some(Ok(changes))) = changes else {
        return None;
    };
    let findings = findings.map_or(0, |f| f.rows().len());
    Some(changes.rows.len() + findings).filter(|total| *total > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(value: Option<FindingsAnswer>, error: Option<&str>) -> Reply<FindingsAnswer> {
        Reply {
            pending: value.is_none() && error.is_none(),
            value: value.map(Arc::new),
            error: error.map(str::to_owned),
        }
    }

    #[test]
    fn a_check_that_runs_is_not_none_found() {
        let running = reply(None, None);
        let state = Findings::of(&running);
        assert!(matches!(state, Findings::Pending));
        assert_eq!(state.count(), GroupCount::Text("checking".to_owned()));

        let none = reply(Some(Some(Ok(FindingRows::default()))), None);
        assert_eq!(Findings::of(&none).count(), GroupCount::Known(0));
    }

    #[test]
    fn an_error_is_not_none_found() {
        let refused = reply(Some(Some(Err("not checked".to_owned()))), None);
        let broken = reply(None, Some("not checked"));
        for reply in [refused, broken] {
            let count = Findings::of(&reply).count();
            assert_eq!(count, GroupCount::Unknown("not checked".to_owned()));
        }
    }
}
