//! What changed on the sheets since the revision chosen on the Compare page (VIEW-56).
//!
//! | What | Where |
//! |---|---|
//! | Which sheets, parts and nets of the two designs are the same | `links.rs` |
//! | A sheet of one design with the nets of its wires | `drawn.rs` |
//! | The marks of a sheet, and what is gone from it | `model.rs`: parts, wires, labels, sheets |
//! | Those of flags, junctions, sheet pins, net classes | `joints.rs` |
//! | Those of buses and their entries | `buses.rs` |
//! | The switch over the sheet that shows the marks | `switch.rs` |

mod buses;
mod drawn;
mod joints;
mod links;
mod model;
mod switch;

pub(super) use switch::Switch;

use crate::session::{Query, Reply, Session};
use better_erc::diff::revision::{Revision, older};
use better_erc::model::Pt;
use better_erc::model::geometry::{Rect, Segment, SheetGeometry};
use better_erc::model::{Board, BoardId, SheetId, Subject};
use better_erc::workspace::{ItemRef, ProjectName, Scope, Selection};
use std::collections::BTreeMap;
use std::sync::Arc;

/// How something differs from the older revision
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    New,
    Changed,
    Gone,
}

impl Kind {
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::New => "New",
            Self::Changed => "Changed",
            Self::Gone => "Gone",
        }
    }
}

/// Where a mark is drawn
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Around(Rect),
    Along(Segment),
}

impl Place {
    fn is_near(self, at: Pt, reach: i64) -> bool {
        match self {
            Self::Around(r) => r.grown(reach).contains(at),
            Self::Along(line) => line.distance_to(at) <= reach as f64,
        }
    }

    fn touches(self, other: Rect) -> bool {
        match self {
            Self::Around(r) => r.touches(other),
            Self::Along(line) => line.bbox().touches(other),
        }
    }
}

/// One thing that is not the same in both revisions, on one sheet
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Change {
    pub(super) kind: Kind,
    /// `R2`, `label B_SDA`, `wire of /B_SDA`
    pub(super) name: String,
    /// What of it changed, a line each (`Value: 10k to 12k`)
    pub(super) what: Vec<String>,
    pub(super) places: Vec<Place>,
    /// Where the pointer finds it beside `places`: the texts of a part, and its body when one pin of it changed
    pub(super) around: Vec<Rect>,
}

impl Change {
    /// The change in words, without what of it changed
    pub(super) fn title(&self) -> String {
        format!("{}: {}", self.kind.word(), self.name)
    }

    fn is_near(&self, (at, reach): (Pt, i64), under: &[Rect]) -> bool {
        let around = self.around.iter().map(|r| Place::Around(*r));
        let mut places = self.places.iter().copied().chain(around);
        places.any(|p| {
            let is_of_these = under.is_empty() || under.iter().any(|item| p.touches(*item));
            is_of_these && p.is_near(at, reach)
        })
    }
}

/// The changes on one sheet
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct SheetMarks {
    pub(super) changes: Vec<Change>,
    /// What only the older drawing has, where it was
    pub(super) gone: SheetGeometry,
    /// Only one revision of the board has a project file, so another net class would not show
    are_classes_unknown: bool,
}

impl SheetMarks {
    /// The changes no further than `reach` nanometres from a point. `under` has the boxes of the items the point is on:
    /// then only the changes at these count, not one of the label beside it.
    pub(super) fn at(
        &self,
        (at, reach): (Pt, i64),
        under: &[Rect],
    ) -> impl Iterator<Item = &Change> {
        let changes = self.changes.iter();
        changes.filter(move |c| c.is_near((at, reach), under))
    }
}

/// The changes on the sheets of a project and the boards linked to it
#[derive(Clone, Debug, Default)]
pub(super) struct SheetChanges(BTreeMap<ItemRef, Arc<SheetMarks>>);

impl SheetChanges {
    /// Those of a sheet, none when it is as it was; `None` when its board was not compared, for which
    /// [`NOT_COMPARED`] is the reason
    pub(super) fn of(&self, sheet: &ItemRef) -> Option<&Arc<SheetMarks>> {
        self.0.get(sheet)
    }
}

/// Why the sheets of a linked board have no marks
const NOT_COMPARED: &str = "Not compared: this linked board is not in the older revision, or one side of it cannot be read";

/// What the marks cannot say when one revision has no project file
const NO_CLASSES: &str = "Net classes are not compared: only one of the two revisions has a KiCad project file, which assigns them";

/// What is known of the changes of a project
#[derive(Clone, Debug)]
pub(super) enum Known {
    /// No revision is chosen to compare with
    NotChosen,
    /// The comparison with the open design as it is now is not ready: marks of another state of it would lie at the wrong
    /// places
    Reading(Revision),
    Failed(Revision, String),
    Sheets(Revision, Arc<SheetChanges>),
}

impl Known {
    fn of(old: Revision, reply: Reply<Compared>) -> Self {
        match (reply.error, reply.value.filter(|_| !reply.pending)) {
            (Some(why), _) => Self::Failed(old, why),
            (None, None) => Self::Reading(old),
            (None, Some(answer)) => match &*answer {
                Ok(changes) => Self::Sheets(old, Arc::clone(changes)),
                Err(why) => Self::Failed(old, why.clone()),
            },
        }
    }

    /// The changes on a sheet; `None` while they are not known
    pub(super) fn marks(&self, sheet: &ItemRef) -> Option<&Arc<SheetMarks>> {
        match self {
            Self::Sheets(_, changes) => changes.of(sheet),
            _ => None,
        }
    }

    /// Why nothing is known although a revision is chosen, for a notice
    pub(super) fn failure(&self) -> Option<String> {
        match self {
            Self::Failed(old, why) => Some(format!("What changed since {old} is not known. {why}")),
            _ => None,
        }
    }

    /// What is known of a sheet, in lines for a hover; none when no revision is chosen
    pub(super) fn about(&self, sheet: &ItemRef) -> Vec<String> {
        match self {
            Self::NotChosen => Vec::new(),
            Self::Reading(old) => vec![format!("Comparing with {old}")],
            Self::Failed(..) => self.failure().into_iter().collect(),
            Self::Sheets(old, changes) => match changes.of(sheet) {
                None => vec![NOT_COMPARED.to_owned()],
                Some(marks) => {
                    let head = format!("{} since {old}", count(marks.changes.len()));
                    let titles = marks.changes.iter().map(Change::title);
                    let classes = marks.are_classes_unknown.then(|| NO_CLASSES.to_owned());
                    [head].into_iter().chain(titles).chain(classes).collect()
                }
            },
        }
    }
}

/// `1 change`, `3 changes`
pub(super) fn count(changes: usize) -> String {
    match changes {
        0 => "No changes".to_owned(),
        1 => "1 change".to_owned(),
        n => format!("{n} changes"),
    }
}

/// The changes since the revision that the project is compared with
pub(super) fn known(session: &Session, project: &ProjectName) -> Known {
    let scope = Scope::System(project.clone());
    let Some(old) = session.compared_with(&scope) else {
        return Known::NotChosen;
    };
    let reply = session.ask(&scope, &ChangesQuery { old: old.clone() });
    Known::of(old, reply)
}

/// The changes, or why the revisions cannot be compared
type Compared = Result<Arc<SheetChanges>, String>;

/// The changes on every sheet of a project. The tree, the layer and the tooltip ask this one, so the older design is
/// read once for all of them, on a worker thread.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ChangesQuery {
    old: Revision,
}

impl Query for ChangesQuery {
    type Answer = Compared;

    fn run(&self, on: &Selection) -> Self::Answer {
        let Some(selected) = on.projects.first() else {
            return Ok(Arc::default());
        };
        let snapshot = &selected.snapshot;
        let main = snapshot.dir.join(&snapshot.main);
        let was = older(&main, &self.old).map_err(|e| e.to_string())?;
        let mut sheets = BTreeMap::new();
        for (i, now) in snapshot.design.boards.iter().enumerate() {
            let is_own = i == 0;
            let Some(was) = partner(&was.boards, now, is_own) else {
                continue;
            };
            let marks = match model::compare(was, now) {
                Ok(marks) => marks,
                Err(unread) if is_own => {
                    return Err(format!(
                        "The sheet {} is missing or cannot be read, so its parts and nets are unknown",
                        unread.0
                    ));
                }
                Err(_) => continue,
            };
            let board = BoardId::from_index(i);
            sheets.extend(marks.into_iter().enumerate().filter_map(|(s, marks)| {
                let sheet = Subject::Sheet(board, SheetId::from_index(s));
                Some((snapshot.item(sheet)?, Arc::new(marks)))
            }));
        }
        Ok(Arc::new(SheetChanges(sheets)))
    }
}

/// The older board of a board: the own boards are a pair whatever their names, linked ones pair by name
fn partner<'a>(was: &'a [Board], now: &Board, is_own: bool) -> Option<&'a Board> {
    let (own, linked) = was.split_first()?;
    match is_own {
        true => Some(own),
        false => linked.iter().find(|b| b.name == now.name),
    }
}

/// The marks of a sheet of the first project of `on` since the design at `old`, for a picture of them
#[cfg(test)]
pub(super) fn since(on: &Selection, sheet: &ItemRef, old: std::path::PathBuf) -> Arc<SheetMarks> {
    let old = Revision::Path(old);
    let changes = ChangesQuery { old }.run(on).expect("both are read");
    Arc::clone(changes.of(sheet).expect("the sheet was compared"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_changes_of_the_design_as_it_was_are_not_shown() {
        let reply = |pending| Reply {
            value: Some(Arc::new(Ok(Arc::default()))),
            pending,
            error: None,
        };
        let old = Revision::Git("v1".to_owned());
        assert!(matches!(
            Known::of(old.clone(), reply(false)),
            Known::Sheets(..)
        ));
        assert!(matches!(Known::of(old, reply(true)), Known::Reading(_)));
    }

    #[test]
    fn a_mark_beside_the_item_under_the_point_is_not_named() {
        let label = |y: i64| Rect::of(Pt::new(0, y), Pt::new(100, y + 10));
        let (marked, beside) = (label(0), label(20));
        let marks = SheetMarks {
            changes: vec![model::plain(
                Kind::New,
                "label A".to_owned(),
                [Place::Around(marked)],
            )],
            ..SheetMarks::default()
        };
        let named = |y: i64, under: &[Rect]| marks.at((Pt::new(50, y), 30), under).count();
        assert_eq!(named(25, &[beside]), 0);
        assert_eq!(named(5, &[marked]), 1);
        // On no item the reach decides
        assert_eq!(named(25, &[]), 1);
        assert_eq!(named(45, &[]), 0);
    }
}
