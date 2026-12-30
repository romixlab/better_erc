//! Which board has which colour (VIEW-68): a place in the palette of [`draw`](crate::draw) for each board, by the file
//! it is read from. A board has the same one in every project that shows it and in a tab of its own.
//!
//! The first board seen gets the first place. The projects are gone through in the order of their tabs, and one that
//! loads for the first time holds back those after it: which load ends first decides nothing.

use super::{Session, lock};
use better_erc::model::system::JOIN;
use better_erc::model::{BoardId, Subject};
use better_erc::workspace::{Item, ItemRef, LoadState, ProjectInfo, ProjectName, Snapshot};
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;

/// What makes a board the same one in two projects
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    /// The file it is read from
    File(PathBuf),
    /// No file describes it alone: only its project has it
    Of(ItemRef),
}

/// The places of the boards of the open projects; empty while there is only one board to see
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardColours {
    /// Of each project its boards with their places, in the order of the design
    boards: BTreeMap<ProjectName, Vec<(ItemRef, usize)>>,
}

impl BoardColours {
    /// The place of the board that `item` is on; `None` for one that needs no colour
    pub fn place(&self, item: &ItemRef) -> Option<usize> {
        let mut boards = self.boards.get(&item.project)?.iter();
        let (_, place) = boards.find(|(own, _)| own.board == item.board)?;
        Some(*place)
    }

    /// The place of the board of this name
    pub fn place_named(&self, project: &ProjectName, board: &str) -> Option<usize> {
        let mut boards = self.boards.get(project)?.iter();
        let (_, place) = boards.find(|(own, _)| own.board.name == board)?;
        Some(*place)
    }

    /// The place of the first board of a project, which its tab has
    pub fn of_project(&self, project: &ProjectName) -> Option<usize> {
        self.boards.get(project)?.first().map(|(_, place)| *place)
    }

    /// Where `text` names a linked board of `project` before an item of it, and the place of that board: `io@A/` in
    /// `SDA = io@A/SDA`, `#io@A/` in `#io@A/PWR01`. The items of the first board have no board before their name.
    pub fn prefixes(&self, project: &ProjectName, text: &str) -> Vec<(Range<usize>, usize)> {
        let linked = self.boards.get(project).and_then(|b| b.get(1..));
        let linked = linked.unwrap_or_default();
        let mut out = Vec::new();
        if linked.is_empty() {
            return out;
        }
        let mut start = 0;
        for member in text.split(JOIN) {
            let name = member.strip_prefix('#').unwrap_or(member);
            let found = linked.iter().filter_map(|(board, place)| {
                let board = &board.board.name;
                let rest = name.strip_prefix(board.as_str())?;
                rest.starts_with('/').then_some((board.len(), *place))
            });
            if let Some((length, place)) = found.max_by_key(|(length, _)| *length) {
                let sign = member.len() - name.len();
                // With the `/` behind it
                out.push((start..start + sign + length + 1, place));
            }
            start += member.len() + JOIN.len();
        }
        out
    }
}

/// A project as the colours see it
struct Seen {
    project: ProjectName,
    /// Its first load goes on
    is_awaited: bool,
    boards: Vec<(ItemRef, Source)>,
}

impl Seen {
    fn of(project: &ProjectInfo, snapshot: Option<&Snapshot>) -> Seen {
        let loads = matches!(project.state, LoadState::Loading | LoadState::Checking);
        Seen {
            project: project.name.clone(),
            is_awaited: snapshot.is_none() && loads,
            boards: snapshot.map(boards).unwrap_or_default(),
        }
    }
}

fn boards(snapshot: &Snapshot) -> Vec<(ItemRef, Source)> {
    let boards = 0..snapshot.design.boards.len();
    let boards = boards.map(BoardId::from_index).filter_map(|board| {
        let item = snapshot.item(Subject::Board(board))?;
        let source = match snapshot.board_source(board) {
            Some(file) => Source::File(file.to_owned()),
            None => Source::Of(item.clone()),
        };
        Some((item, source))
    });
    boards.collect()
}

/// The boards seen since the start, and the colours made of them
#[derive(Debug, Default)]
pub(super) struct State {
    /// The place of each board, by the order they were first seen in
    places: BTreeMap<Source, usize>,
    /// The projects as they were when the colours were made
    of: Vec<(ProjectName, LoadState, Option<u64>)>,
    colours: Arc<BoardColours>,
}

impl State {
    fn see(&mut self, projects: &[Seen]) {
        let mut boards = BTreeMap::new();
        for seen in projects {
            if seen.is_awaited {
                break;
            }
            let mut own = Vec::with_capacity(seen.boards.len());
            for (item, source) in &seen.boards {
                let next = self.places.len();
                let place = *self.places.entry(source.clone()).or_insert(next);
                own.push((item.clone(), place));
            }
            boards.insert(seen.project.clone(), own);
        }
        // With one board there is nothing to tell apart
        if projects.len() < 2 && projects.iter().all(|p| p.boards.len() < 2) {
            boards.clear();
        }
        let colours = BoardColours { boards };
        if colours != *self.colours {
            self.colours = Arc::new(colours);
        }
    }
}

impl Session {
    /// The colours of the boards as they are now, the same `Arc` while nothing of them changes
    pub fn board_colours(&self) -> Arc<BoardColours> {
        let projects = self.workspace().projects();
        let key = |p: &ProjectInfo| (p.name.clone(), p.state, p.generation);
        let of: Vec<_> = projects.iter().map(key).collect();
        {
            let state = lock(&self.0.board_colours);
            if state.of == of {
                return state.colours.clone();
            }
        }
        let snapshots = projects.iter().map(|p| {
            let snapshot = self.workspace().snapshot(&p.name);
            Seen::of(p, snapshot.as_deref())
        });
        let seen: Vec<Seen> = snapshots.collect();
        let mut state = lock(&self.0.board_colours);
        state.see(&seen);
        state.of = of;
        state.colours.clone()
    }
}

/// The board `item` is on, as an item
pub(crate) fn board_of(item: &ItemRef) -> ItemRef {
    ItemRef {
        item: Item::Board,
        ..item.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(text: &str) -> ItemRef {
        text.parse().unwrap()
    }

    /// A loaded project with these boards, each `NAME FILE`, or `NAME` alone for one without a file
    fn seen(project: &str, boards: &[&str]) -> Seen {
        let board = |text: &&str| {
            let (name, file) = match text.split_once(' ') {
                Some((name, file)) => (name, Some(file)),
                None => (*text, None),
            };
            let item = item(&format!("{project}:{name}"));
            let source = match file {
                Some(file) => Source::File(file.into()),
                None => Source::Of(item.clone()),
            };
            (item, source)
        };
        Seen {
            project: ProjectName::new(project).unwrap(),
            is_awaited: false,
            boards: boards.iter().map(board).collect(),
        }
    }

    fn place(state: &State, board: &str) -> Option<usize> {
        state.colours.place(&item(board))
    }

    #[test]
    fn a_board_keeps_its_place_in_every_project_and_in_its_own_tab() {
        let mut state = State::default();
        let fixture = || {
            seen(
                "fixture",
                &["fixture /f", "dut@A /dut", "dut@B /dut", "io /io"],
            )
        };
        state.see(&[fixture()]);
        assert_eq!(place(&state, "fixture:fixture"), Some(0));
        assert_eq!(place(&state, "fixture:dut@A"), Some(1));
        assert_eq!(place(&state, "fixture:dut@B"), Some(1));
        assert_eq!(place(&state, "fixture:io/U1"), Some(2));

        // Another tab before it changes nothing of what was seen
        state.see(&[seen("dut", &["dut /dut"]), fixture()]);
        assert_eq!(place(&state, "dut:dut"), Some(1));
        assert_eq!(place(&state, "fixture:fixture"), Some(0));
        let project = ProjectName::new("dut").unwrap();
        assert_eq!(state.colours.of_project(&project), Some(1));
    }

    #[test]
    fn one_board_alone_has_no_colour() {
        let mut state = State::default();
        state.see(&[seen("a", &["a /a"])]);
        assert_eq!(*state.colours, BoardColours::default());
        state.see(&[seen("a", &["a /a"]), seen("b", &["b"])]);
        assert_eq!(place(&state, "a:a"), Some(0));
        assert_eq!(place(&state, "b:b"), Some(1));
        state.see(&[seen("b", &["b"])]);
        assert_eq!(place(&state, "b:b"), None);
    }

    #[test]
    fn the_order_of_the_tabs_counts_not_that_of_the_loads() {
        let mut state = State::default();
        let first = Seen {
            is_awaited: true,
            ..seen("first", &[])
        };
        let second = || seen("second", &["second /2", "io /io"]);
        state.see(&[first, second()]);
        assert_eq!(place(&state, "second:second"), None);
        state.see(&[seen("first", &["first /1"]), second()]);
        assert_eq!(place(&state, "first:first"), Some(0));
        assert_eq!(place(&state, "second:second"), Some(1));
        assert_eq!(place(&state, "second:io"), Some(2));
    }

    #[test]
    fn each_board_before_a_name_is_found() {
        let mut state = State::default();
        state.see(&[seen("p", &["main /m", "io /io", "io@A /a"])]);
        let project = ProjectName::new("p").unwrap();
        let found = |text: &str| {
            let found = state.colours.prefixes(&project, text).into_iter();
            let found = found.map(|(range, place)| (text[range].to_owned(), place));
            found.collect::<Vec<_>>()
        };
        assert_eq!(found("SDA = io@A/SDA"), [("io@A/".to_owned(), 2)]);
        let two = [("io/".to_owned(), 1), ("io@A/".to_owned(), 2)];
        assert_eq!(found("io/BUS/SDA = io@A/SDA"), two);
        assert_eq!(found("#io/PWR01"), [("#io/".to_owned(), 1)]);
        assert_eq!(found("io@A/J1.3"), [("io@A/".to_owned(), 2)]);
        // A net of the first board, a board that only starts alike, a board without an item
        for text in ["/io/SDA", "main/SDA", "io2/SDA", "io", ""] {
            assert!(found(text).is_empty(), "{text}");
        }
    }
}
