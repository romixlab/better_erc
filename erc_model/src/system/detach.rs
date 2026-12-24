//! A design with linked boards taken off (NET-29).

use crate::{Board, BoardId, Design};
use std::collections::BTreeSet;

/// The boards that leave with those of `names`: themselves, and those linked to the first board only through them. The
/// first board never leaves, and a name no other board has is passed over.
pub fn gone_with(design: &Design, names: &BTreeSet<&str>) -> BTreeSet<BoardId> {
    let boards = || (0..design.boards.len()).map(BoardId::from_index);
    let host = BoardId(0);
    let named: BTreeSet<BoardId> = boards()
        .filter(|b| *b != host && names.contains(design.board(*b).name.as_str()))
        .collect();
    let before = reached(design, &BTreeSet::new());
    let after = reached(design, &named);
    let lost = before.difference(&after).copied();
    lost.chain(named.iter().copied()).collect()
}

/// The design without the boards of `names` and those that go with them ([`gone_with`]). Each keeps its id and its name
/// with nothing on it, and the connectors it was on are open ([`Board::open`]).
pub fn detach(design: &Design, names: &BTreeSet<&str>) -> Design {
    let gone = gone_with(design, names);
    let mut boards = design.boards.clone();
    for id in &gone {
        boards[id.index()] = Board {
            name: design.board(*id).name.clone(),
            ..Board::default()
        };
    }
    let mut links = Vec::new();
    for link in &design.links {
        let is_gone = [link.a, link.b].map(|(board, _)| gone.contains(&board));
        let (left, taken) = match is_gone {
            [false, false] => {
                links.push(link.clone());
                continue;
            }
            [true, true] => continue,
            [false, true] => (link.a, link.b),
            [true, false] => (link.b, link.a),
        };
        let name = design.board(taken.0).name.clone();
        boards[left.0.index()].open.insert(left.1, name);
    }
    Design { boards, links }
}

/// The boards linked to the first one, directly or through others, without passing one of `without`
fn reached(design: &Design, without: &BTreeSet<BoardId>) -> BTreeSet<BoardId> {
    let mut out = BTreeSet::from([BoardId(0)]);
    let mut open = vec![BoardId(0)];
    while let Some(at) = open.pop() {
        for link in &design.links {
            let next = match (link.a.0 == at, link.b.0 == at) {
                (true, _) => link.b.0,
                (_, true) => link.a.0,
                _ => continue,
            };
            if !without.contains(&next) && out.insert(next) {
                open.push(next);
            }
        }
    }
    out
}
