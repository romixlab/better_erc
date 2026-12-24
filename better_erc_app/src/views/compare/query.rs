//! What the view and the panel ask. The findings are a question of their own: the older revision has to be checked
//! for them, and the nets, parts and BOM lines do not wait for that.

use super::findings::FindingRows;
use super::rows::Changes;
use crate::session::{Query, Reply, Session};
use better_erc::diff::revision::{Revision, RevisionError, compare_boards};
use better_erc::diff::revision_findings::compare_findings;
use better_erc::workspace::{ProjectName, Scope, Selection};

/// What changed from an older revision to the project selected
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CompareQuery {
    pub old: Revision,
}

/// `None` when no project is selected
pub(super) type Answer = Option<Result<Changes, RevisionError>>;

impl Query for CompareQuery {
    type Answer = Answer;

    fn run(&self, on: &Selection) -> Answer {
        let snapshot = &on.projects.first()?.snapshot;
        let main = snapshot.dir.join(&snapshot.main);
        let boards = compare_boards(&snapshot.design, &main, &self.old);
        Some(boards.map(|boards| Changes::new(&boards, on)))
    }
}

/// The findings that are new and gone since an older revision of the project selected
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CompareFindingsQuery {
    pub old: Revision,
}

/// `None` when no project is selected; the error says why there is nothing to compare
pub(super) type FindingsAnswer = Option<Result<FindingRows, String>>;

impl Query for CompareFindingsQuery {
    type Answer = FindingsAnswer;

    fn run(&self, on: &Selection) -> FindingsAnswer {
        let snapshot = &on.projects.first()?.snapshot;
        let run = match &snapshot.run {
            Ok(run) => run,
            Err(why) => return Some(Err(format!("The open design was not checked: {why}"))),
        };
        let main = snapshot.dir.join(&snapshot.main);
        let change = compare_findings(&run.report, &main, &self.old, &snapshot.opened);
        Some(match change {
            Ok(change) => Ok(FindingRows::new(&change, on)),
            Err(why) => Err(why.to_string()),
        })
    }
}

/// The answers to both questions
pub(super) struct Compared {
    pub changes: Reply<Answer>,
    pub findings: Reply<FindingsAnswer>,
}

/// What changed in `project` since `old`, with the boards linked to it. The findings are asked for second: with one
/// worker free, the quick question goes first.
pub(super) fn compared(session: &Session, project: &ProjectName, old: Revision) -> Compared {
    let scope = Scope::System(project.clone());
    let changes = session.ask(&scope, &CompareQuery { old: old.clone() });
    let findings = session.ask(&scope, &CompareFindingsQuery { old });
    Compared { changes, findings }
}
