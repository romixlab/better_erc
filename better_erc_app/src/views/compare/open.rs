//! The items of the open design, found by the names that a comparison has.

use super::rows::Found;
use better_erc::checks::finding::subject_ref;
use better_erc::model::{Board, BoardId, NetId, PartId, PinId, SheetId, Subject};
use better_erc::workspace::query::{Named, NetRow};
use better_erc::workspace::{ItemRef, Selection, Snapshot};
use better_erc::{Finding, SubjectRef};
use std::collections::HashMap;

/// The open design with its linked boards
pub(super) struct Open<'a> {
    snapshot: &'a Snapshot,
    /// The nets as the views show them, and where each member is in them
    rows: Vec<NetRow>,
    row_of: HashMap<ItemRef, usize>,
    /// The values the parts state
    values: HashMap<ItemRef, String>,
}

/// One of its boards
pub(super) struct OnBoard<'a> {
    open: &'a Open<'a>,
    id: BoardId,
    /// `None` for a name that several items have
    nets: HashMap<&'a str, Option<usize>>,
    parts: HashMap<&'a str, Option<usize>>,
}

/// The place of each name, `None` when it is there more than once
fn places<'a>(names: impl Iterator<Item = &'a str>) -> HashMap<&'a str, Option<usize>> {
    let mut places = HashMap::new();
    for (i, name) in names.enumerate() {
        let place = places.entry(name).or_insert(Some(i));
        if *place != Some(i) {
            *place = None;
        }
    }
    places
}

impl<'a> Open<'a> {
    /// `None` when nothing is open
    pub(super) fn new(on: &'a Selection) -> Option<Open<'a>> {
        let snapshot = &on.projects.first()?.snapshot;
        let rows = on.nets();
        let members = rows.iter().enumerate();
        let row_of = members
            .flat_map(|(at, row)| row.members.iter().map(move |m| (m.clone(), at)))
            .collect();
        let parts = on.parts().into_iter();
        Some(Open {
            snapshot,
            rows,
            row_of,
            values: parts
                .filter_map(|p| Some((p.part.item, p.value?)))
                .collect(),
        })
    }

    /// The board `name`, the one at `at` of a comparison. The first is the project's own, whatever its name.
    pub(super) fn board(&'a self, at: usize, name: &str) -> Option<OnBoard<'a>> {
        let id = BoardId::from_index(match at {
            0 => 0,
            _ => self.linked(name)?,
        });
        let board: &Board = self.snapshot.design.boards.get(id.index())?;
        Some(OnBoard {
            open: self,
            id,
            nets: places(board.nets.iter().map(|n| n.name.as_str())),
            parts: places(board.parts.iter().map(|p| p.designator.as_str())),
        })
    }

    /// The place of a linked board
    fn linked(&self, name: &str) -> Option<usize> {
        let mut boards = self.snapshot.design.boards.iter().enumerate().skip(1);
        boards.find(|(_, b)| b.name == name).map(|(at, _)| at)
    }

    pub(super) fn has_linked_boards(&self) -> bool {
        self.snapshot.design.boards.len() > 1
    }

    /// The items `subject` stands for, a net's on every board
    pub(super) fn items(&self, subject: Subject) -> Vec<ItemRef> {
        let Some(item) = self.snapshot.item(subject) else {
            return Vec::new();
        };
        match self.row_of.get(&item) {
            Some(at) => self.rows[*at].members.clone(),
            None => vec![item],
        }
    }

    /// Every item by the names that a finding gives them
    pub(super) fn names(&'a self) -> Names<'a> {
        let mut names: HashMap<(usize, String, String), Option<Subject>> = HashMap::new();
        for (at, board) in self.snapshot.design.boards.iter().enumerate() {
            let id = BoardId::from_index(at);
            let parts = (0..board.parts.len()).map(|i| Subject::Part(id, PartId::from_index(i)));
            let pins = (0..board.pins.len()).map(|i| Subject::Pin(id, PinId::from_index(i)));
            let nets = (0..board.nets.len()).map(|i| Subject::Net(id, NetId::from_index(i)));
            let sheets =
                (0..board.sheets.len()).map(|i| Subject::Sheet(id, SheetId::from_index(i)));
            for subject in parts.chain(pins).chain(nets).chain(sheets) {
                let named = subject_ref(board, subject);
                names
                    .entry((at, named.kind, named.name))
                    .and_modify(|known| *known = None)
                    .or_insert(Some(subject));
            }
        }
        Names {
            open: self,
            names,
            nets: places(self.rows.iter().map(|row| row.net.name.as_str())),
        }
    }
}

/// The items of the open design by name, for the findings of an older one: its numbers mean nothing here
pub(super) struct Names<'a> {
    open: &'a Open<'a>,
    /// By the place of the board, the kind and the name; `None` for a name that several items have
    names: HashMap<(usize, String, String), Option<Subject>>,
    /// The nets by the name they have over all boards (`SDA = io/SDA`)
    nets: HashMap<&'a str, Option<usize>>,
}

impl Names<'_> {
    /// What a finding of the older design is about, as far as the open design has it. Of a part, pin or sheet the
    /// finding tells the board only when it is about one linked board: of others none is taken for it.
    pub(super) fn items(&self, finding: &Finding) -> Vec<ItemRef> {
        let mut linked = finding.subjects.iter().map(|s| s.subject.board().index());
        let first = linked.clone().find(|board| *board > 0);
        let is_one = linked.all(|board| board == 0 || Some(board) == first);
        let linked = is_one.then(|| self.open.linked(&finding.board)).flatten();
        let mut items: Vec<ItemRef> = Vec::new();
        for item in finding.subjects.iter().flat_map(|s| self.of(s, linked)) {
            if !items.contains(&item) {
                items.push(item);
            }
        }
        items
    }

    fn of(&self, s: &SubjectRef, linked: Option<usize>) -> Vec<ItemRef> {
        let board = match s.subject.board().index() {
            0 => Some(0),
            _ => linked,
        };
        if let Subject::Board(_) = s.subject {
            let id = board.map(|at| Subject::Board(BoardId::from_index(at)));
            return id.map_or_else(Vec::new, |subject| self.open.items(subject));
        }
        if s.kind == "net"
            && let Some(Some(at)) = self.nets.get(s.name.as_str())
        {
            return self.open.rows[*at].members.clone();
        }
        let key = board.map(|at| (at, s.kind.clone(), s.name.clone()));
        let subject = key.and_then(|key| self.names.get(&key).copied().flatten());
        subject.map_or_else(Vec::new, |subject| self.open.items(subject))
    }
}

impl OnBoard<'_> {
    pub(super) fn net(&self, name: &str) -> Option<Found> {
        let id = NetId::from_index((*self.nets.get(name)?)?);
        let subject = Subject::Net(self.id, id);
        let item = self.open.snapshot.item(subject)?;
        Some(Found {
            named: Named {
                item,
                name: name.to_owned(),
            },
            members: self.open.items(subject),
        })
    }

    pub(super) fn part(&self, designator: &str) -> Option<Found> {
        let id = PartId::from_index((*self.parts.get(designator)?)?);
        let item = self.open.snapshot.item(Subject::Part(self.id, id))?;
        Some(Found {
            named: Named {
                item,
                name: designator.to_owned(),
            },
            members: Vec::new(),
        })
    }

    /// The value the schematic gives a part
    pub(super) fn value(&self, part: &ItemRef) -> Option<&str> {
        self.open.values.get(part).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_there_twice_has_no_place() {
        let places = places(["R1", "R?", "R?", "R?"].into_iter());
        assert_eq!(places["R1"], Some(0));
        assert_eq!(places["R?"], None);
    }
}
