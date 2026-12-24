//! The changes as rows to draw: one for each net, part and BOM line that is not the same in both revisions, with the
//! item of the open design it is about. The rows of the nets are made in `nets.rs`, those of the findings in
//! `findings.rs`.

use super::nets;
use super::open::{OnBoard, Open};
use super::panel::CompareFilter;
use better_erc::Severity;
use better_erc::diff::revision::{
    BoardChange, BoardDiff, BomChange, DesignDiff, FieldChange, PartChange, PartChangeKind,
};
use better_erc::model::natural_cmp;
use better_erc::workspace::query::Named;
use better_erc::workspace::{ItemRef, Selection};
use std::collections::HashMap;

/// What changed from an older revision to the open design
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// By board, there the nets, the parts and the BOM lines; the nets by how they changed, all by name in natural
    /// order
    pub rows: Vec<Row>,
    /// The names of the boards that were compared, the project's own first. The instances of one linked board that
    /// changed alike are one: `io@A, io@B`.
    pub boards: Vec<String>,
    /// The linked boards that were not compared
    pub apart: Vec<Apart>,
    /// The nets with the same pins and the same name in both, on all of these boards
    pub same_nets: usize,
}

/// A linked board that has no rows
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Apart {
    pub board: String,
    pub why: Why,
}

/// Why it has none
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The older revision does not link it
    New,
    /// The open design does not link it any more
    Gone,
    /// It could not be compared, with the reason
    Failed(String),
}

/// A net, part, BOM line or finding that is not the same in both
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: CompareFilter,
    /// Its place in [`Changes::boards`]; 0 for a finding
    pub board: usize,
    /// Its name in the open design; in the older revision when the open design does not have it. The check of a finding.
    pub name: String,
    /// `None`: the open design does not have it, has several of the name, or it is a BOM line
    pub found: Option<Found>,
    pub change: Change,
    /// Of a finding
    pub severity: Option<Severity>,
    /// What of it changed (`Value`, `1 pin gone`)
    pub what: Vec<String>,
    /// What only the older revision has: pins, parts of a BOM line, values, the message of a finding
    pub before: Vec<String>,
    /// What only the open design has
    pub now: Vec<String>,
}

/// A row's item in the open design
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub named: Named,
    /// A net's members on every board, all items of a finding, the parts of several instances; none for one part
    pub members: Vec<ItemRef>,
}

impl Found {
    /// Every item it stands for
    pub(super) fn items(&self) -> &[ItemRef] {
        match self.members.as_slice() {
            [] => std::slice::from_ref(&self.named.item),
            members => members,
        }
    }
}

/// How it changed, in the order the nets are listed in
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    Renamed,
    /// Pins that went from one net to another
    Moved,
    Added,
    Removed,
    Changed,
}

impl Change {
    pub(super) fn word(self) -> &'static str {
        match self {
            Change::Renamed => "renamed",
            Change::Moved => "moved",
            Change::Added => "added",
            Change::Removed => "removed",
            Change::Changed => "changed",
        }
    }
}

impl Changes {
    pub(super) fn new(boards: &[BoardDiff], on: &Selection) -> Changes {
        let open = Open::new(on);
        let mut changes = Changes::default();
        let mut kept: Vec<(&str, &DesignDiff)> = Vec::new();
        for (at, board) in boards.iter().enumerate() {
            let why = match &board.change {
                BoardChange::Compared(diff) => {
                    let open = open.as_ref().and_then(|o| o.board(at, &board.board));
                    let mut rows = board_rows(diff, open.as_ref());
                    // The project's own board is no instance of a linked one
                    let is_twin = |(name, other): &(&str, &DesignDiff)| {
                        drawing(name) == drawing(&board.board) && *other == diff
                    };
                    let mut twins = kept.iter().skip(1);
                    if at > 0
                        && let Some(twin) = twins.position(is_twin).map(|p| p + 1)
                    {
                        changes.add_twin(twin, &board.board, rows);
                        continue;
                    }
                    for row in &mut rows {
                        row.board = kept.len();
                    }
                    kept.push((board.board.as_str(), diff));
                    changes.rows.extend(rows);
                    changes.boards.push(board.board.clone());
                    changes.same_nets += diff.nets.same;
                    continue;
                }
                BoardChange::Added => Why::New,
                BoardChange::Removed => Why::Gone,
                BoardChange::Failed(why) => Why::Failed(why.to_string()),
            };
            changes.apart.push(Apart {
                board: board.board.clone(),
                why,
            });
        }
        changes
    }

    /// Adds another instance of the board at `twin`, with the same changes: its items join those of the same rows
    fn add_twin(&mut self, twin: usize, name: &str, rows: Vec<Row>) {
        let known = self.rows.iter_mut().filter(|row| row.board == twin);
        for (row, other) in known.zip(rows) {
            if let (Some(found), Some(other)) = (&mut row.found, other.found) {
                let mut members = found.items().to_vec();
                let more = other.items().iter().filter(|i| !found.items().contains(i));
                members.extend(more.cloned());
                found.members = members;
            }
        }
        let names = &mut self.boards[twin];
        names.push_str(", ");
        names.push_str(name);
    }

    /// How many rows are of this kind
    pub(super) fn count(&self, kind: CompareFilter) -> usize {
        self.rows.iter().filter(|row| row.kind == kind).count()
    }

    /// The rows on a page filtered by `kind` that have `text` in them, in order
    pub(super) fn shown(&self, text: &str, kind: Option<CompareFilter>) -> Vec<usize> {
        let text = text.trim().to_lowercase();
        (0..self.rows.len())
            .filter(|i| {
                let row = &self.rows[*i];
                kind.is_none_or(|k| k == row.kind) && row.has(&text)
            })
            .collect()
    }
}

/// The name of the linked board an instance is of: `io` of `io@A`
fn drawing(instance: &str) -> &str {
    instance.split_once('@').map_or(instance, |(name, _)| name)
}

fn board_rows(diff: &DesignDiff, open: Option<&OnBoard<'_>>) -> Vec<Row> {
    let mut rows = nets::rows(&diff.nets, open);
    rows.extend(diff.parts.iter().map(|part| part_row(part, open)));
    rows.extend(diff.bom.iter().map(bom_row));
    rows.sort_by(|a, b| {
        let place = |row: &Row| {
            let kind = CompareFilter::ALL.iter().position(|k| *k == row.kind);
            let change = (row.kind == CompareFilter::Nets).then_some(row.change);
            (kind, change)
        };
        place(a)
            .cmp(&place(b))
            .then_with(|| natural_cmp(&a.name, &b.name))
            .then_with(|| a.before.cmp(&b.before))
    });
    rows
}

impl Row {
    /// A row that says nothing yet, of the first board
    pub(super) fn new(kind: CompareFilter, name: &str, change: Change) -> Row {
        Row {
            kind,
            board: 0,
            name: name.to_owned(),
            found: None,
            change,
            severity: None,
            what: Vec::new(),
            before: Vec::new(),
            now: Vec::new(),
        }
    }

    /// Whether a text of the row holds `text`, which is in lowercase
    pub(super) fn has(&self, text: &str) -> bool {
        let lists = [&self.what, &self.before, &self.now];
        let texts = lists.into_iter().flatten().map(String::as_str);
        texts
            .chain([self.name.as_str(), self.change.word()])
            .chain(self.severity.map(Severity::name))
            .any(|t| t.to_lowercase().contains(text))
    }

    /// Why the open design's item is not there to click; `None` when it is
    pub(super) fn why_not_found(&self) -> Option<&'static str> {
        match (&self.found, self.kind, self.change) {
            (Some(_), ..) => None,
            (None, CompareFilter::Bom, _) => Some("Parts that are ordered as one line of the BOM"),
            (None, CompareFilter::Findings, _) => {
                Some("Not to select: the open design does not have what it is about")
            }
            (None, _, Change::Removed) => {
                Some("Not to select: the open design does not have it any more")
            }
            (None, ..) => Some("Not to select: several items of the open design have this name"),
        }
    }
}

/// `1 pin`, `3 pins`
pub(super) fn counted(count: usize, noun: &str) -> String {
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{s}")
}

fn part_row(part: &PartChange, open: Option<&OnBoard<'_>>) -> Row {
    let (change, fields): (Change, &[FieldChange]) = match &part.kind {
        PartChangeKind::Added => (Change::Added, &[]),
        PartChangeKind::Removed => (Change::Removed, &[]),
        PartChangeKind::Fields(fields) => (Change::Changed, fields.as_slice()),
    };
    let found = match change {
        Change::Removed => None,
        _ => open.and_then(|o| o.part(&part.designator)),
    };
    let mut now: Vec<String> = fields
        .iter()
        .map(|f| field(&f.field, f.now.as_deref()))
        .collect();
    if change == Change::Added
        && let (Some(open), Some(found)) = (open, &found)
    {
        let value = open.value(&found.named.item);
        now.extend(value.map(|v| format!("Value: {v}")));
    }
    Row {
        found,
        what: fields.iter().map(|f| f.field.clone()).collect(),
        before: fields
            .iter()
            .map(|f| field(&f.field, f.was.as_deref()))
            .collect(),
        now,
        ..Row::new(CompareFilter::Parts, &part.designator, change)
    }
}

/// A field with its text in one of the revisions
fn field(name: &str, text: Option<&str>) -> String {
    match text {
        None => format!("no {name}"),
        Some("") => format!("{name}: empty"),
        Some(text) => format!("{name}: {text}"),
    }
}

fn bom_row(line: &BomChange) -> Row {
    let (was, now) = (line.was.len(), line.now.len());
    let (change, what) = match (was, now) {
        (0, _) => (Change::Added, counted(now, "part")),
        (_, 0) => (Change::Removed, counted(was, "part")),
        _ => (Change::Changed, format!("{was} → {}", counted(now, "part"))),
    };
    Row {
        what: vec![what],
        before: more_in(&line.was, &line.now),
        now: more_in(&line.now, &line.was),
        ..Row::new(CompareFilter::Bom, &line.line, change)
    }
}

/// The designators `of` has more often than `other`: one can be there several times before annotation (`R?`)
fn more_in(of: &[String], other: &[String]) -> Vec<String> {
    let mut left: HashMap<&str, usize> = HashMap::new();
    for designator in other {
        *left.entry(designator).or_default() += 1;
    }
    let is_more = |designator: &&String| match left.get_mut(designator.as_str()) {
        Some(count) if *count > 0 => {
            *count -= 1;
            false
        }
        _ => true,
    };
    of.iter().filter(is_more).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::diff::revision::RevisionError;
    use better_erc::model::netcmp::NetDiff;
    use better_erc::workspace::Scope;

    fn texts(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn a_field_that_is_not_there_is_not_an_empty_one() {
        let change = PartChange {
            designator: "R1".to_owned(),
            kind: PartChangeKind::Fields(vec![FieldChange {
                field: "MPN".to_owned(),
                was: None,
                now: Some(String::new()),
            }]),
        };
        let row = part_row(&change, None);
        assert_eq!(row.before, ["no MPN"]);
        assert_eq!(row.now, ["MPN: empty"]);
    }

    #[test]
    fn a_bom_line_lists_the_parts_that_differ() {
        let line = |was: &[&str], now: &[&str]| {
            bom_row(&BomChange {
                line: "10k".to_owned(),
                was: texts(was),
                now: texts(now),
            })
        };
        let fewer = line(&["R1", "R2", "R?", "R?"], &["R1", "R?", "R5"]);
        assert_eq!(fewer.change, Change::Changed);
        assert_eq!(fewer.what, ["4 → 3 parts"]);
        assert_eq!(fewer.before, ["R2", "R?"]);
        assert_eq!(fewer.now, ["R5"]);
        assert_eq!(line(&[], &["R1"]).change, Change::Added);
        assert_eq!(line(&["R1"], &[]).what, ["1 part"]);
    }

    /// A board where a part `R1` has another value, and its BOM line another part
    fn board(name: &str, now: &str) -> BoardDiff {
        let part = PartChange {
            designator: "R1".to_owned(),
            kind: PartChangeKind::Fields(vec![FieldChange {
                field: "Value".to_owned(),
                was: Some("1k".to_owned()),
                now: Some(now.to_owned()),
            }]),
        };
        BoardDiff {
            board: name.to_owned(),
            change: BoardChange::Compared(DesignDiff {
                nets: NetDiff {
                    same: 3,
                    ..NetDiff::default()
                },
                parts: vec![part],
                bom: Vec::new(),
            }),
        }
    }

    fn changes(boards: &[BoardDiff]) -> Changes {
        let nothing_open = Selection {
            scope: Scope::Workspace,
            projects: Vec::new(),
        };
        Changes::new(boards, &nothing_open)
    }

    #[test]
    fn two_instances_that_changed_alike_are_one_board() {
        let changes = changes(&[
            board("main", "2k"),
            board("io@A", "2k"),
            board("io@B", "2k"),
        ]);
        assert_eq!(changes.boards, ["main", "io@A, io@B"]);
        let of: Vec<usize> = changes.rows.iter().map(|row| row.board).collect();
        assert_eq!(of, [0, 1]);
        assert_eq!(changes.same_nets, 6);
    }

    #[test]
    fn boards_that_changed_differently_or_are_not_the_same_stay_apart() {
        let boards = [
            board("io", "2k"),
            board("io@A", "2k"),
            board("io@B", "3k"),
            board("sensor", "2k"),
        ];
        let changes = changes(&boards);
        assert_eq!(changes.boards, ["io", "io@A", "io@B", "sensor"]);
        assert_eq!(changes.rows.len(), 4);
    }

    #[test]
    fn a_board_that_was_not_compared_says_why() {
        let apart = |name: &str, change| BoardDiff {
            board: name.to_owned(),
            change,
        };
        let why = RevisionError::NoParts("older.net".to_owned());
        let changes = changes(&[
            board("main", "2k"),
            apart("new", BoardChange::Added),
            apart("old", BoardChange::Removed),
            apart("bad", BoardChange::Failed(why.clone())),
        ]);
        assert_eq!(changes.boards, ["main"]);
        let whys: Vec<&Why> = changes.apart.iter().map(|a| &a.why).collect();
        assert_eq!(whys, [&Why::New, &Why::Gone, &Why::Failed(why.to_string())]);
    }
}
