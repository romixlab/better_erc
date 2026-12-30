//! Every net a trace can start from, for the page's panel: the rows of the net query, by board.

use super::query::{GROUND, board_name, matched, words};
use crate::session::Query;
use crate::views::NetsFilter;
use better_erc::lookup::NetPower;
use better_erc::workspace::query::NetRow;
use better_erc::workspace::{Item, ItemRef, ProjectName, Selection};
use std::collections::{BTreeMap, BTreeSet};

/// The nets of a group whose names have all the words of a text
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct ListQuery {
    pub text: String,
    /// `None`: every net
    pub group: Option<NetsFilter>,
}

/// The answer to a [`ListQuery`]
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Listed {
    pub lines: Vec<Line>,
    /// The nets in the lines
    pub shown: usize,
    /// The nets of every open design
    pub total: usize,
}

/// A line of the list
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Line {
    /// The board of the nets under it, when several are open
    Board {
        project: ProjectName,
        board: String,
        /// The name that tells it from those of every open project
        name: String,
    },
    Net(Box<Listing>),
}

/// A net of the list, under the board that names it
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Listing {
    pub item: ItemRef,
    /// The net with its members on other boards
    pub items: Vec<ItemRef>,
    pub name: String,
    /// Its voltage or class, and the other boards it runs over
    pub trail: String,
    /// The same in full, for the hover
    pub about: String,
    /// Why no trace starts there
    pub why_not: Option<&'static str>,
}

impl Listed {
    /// The place of the first line whose net has one of `items`
    pub(super) fn place(&self, items: &[ItemRef]) -> Option<usize> {
        self.lines.iter().position(|line| match line {
            Line::Net(net) => net.items.iter().any(|i| items.contains(i)),
            Line::Board { .. } => false,
        })
    }

    /// The net at `at`, when a trace can start there
    pub(super) fn start(&self, at: usize) -> Option<&Listing> {
        match self.lines.get(at)? {
            Line::Net(net) if net.why_not.is_none() => Some(net),
            _ => None,
        }
    }

    /// The first net a trace can start from
    pub(super) fn first(&self) -> Option<usize> {
        (0..self.lines.len()).find(|at| self.start(*at).is_some())
    }

    /// The next net a trace can start from, down or up from `at`; `at` where there is none
    pub(super) fn next(&self, at: usize, is_down: bool) -> usize {
        let is_start = |i: &usize| self.start(*i).is_some();
        let next = match is_down {
            true => (at + 1..self.lines.len()).find(is_start),
            false => (0..at).rev().find(is_start),
        };
        next.unwrap_or(at)
    }
}

impl Query for ListQuery {
    type Answer = Listed;

    fn run(&self, on: &Selection) -> Listed {
        let mut boards = Vec::new();
        for selected in &on.projects {
            let snapshot = &selected.snapshot;
            for board in &selected.boards {
                let own = snapshot.design.board(*board).name.clone();
                let shown = board_name(snapshot, *board);
                boards.push((snapshot.project.clone(), own, shown));
            }
        }
        listed(self, &on.nets(), &boards)
    }
}

/// The nets in the order of `boards`: the project, the board and the name to show
fn listed(query: &ListQuery, nets: &[NetRow], boards: &[(ProjectName, String, String)]) -> Listed {
    let words = words(&query.text);
    let places: BTreeMap<(&ProjectName, &str), usize> = boards
        .iter()
        .enumerate()
        .map(|(at, (project, own, _))| ((project, own.as_str()), at))
        .collect();
    let place = |item: &ItemRef| {
        places
            .get(&(&item.project, item.board.name.as_str()))
            .copied()
    };
    let mut by_board: BTreeMap<Option<usize>, Vec<Line>> = BTreeMap::new();
    let mut shown = 0;
    for net in nets {
        if query.group.as_ref().is_some_and(|g| !g.shows(net)) || !names_match(&words, net) {
            continue;
        }
        let others: BTreeSet<usize> = net.members.iter().filter_map(place).collect();
        let own = place(&net.net.item);
        let others = others.into_iter().filter(|b| Some(*b) != own);
        let others: Vec<&str> = others.map(|b| boards[b].2.as_str()).collect();
        let line = Line::Net(Box::new(listing(net, &others)));
        by_board.entry(own).or_default().push(line);
        shown += 1;
    }
    let mut lines = Vec::with_capacity(shown + by_board.len());
    for (at, nets) in by_board {
        if boards.len() > 1
            && let Some(at) = at
        {
            let (project, board, name) = boards[at].clone();
            lines.push(Line::Board {
                project,
                board,
                name,
            });
        }
        lines.extend(nets);
    }
    Listed {
        lines,
        shown,
        total: nets.len(),
    }
}

/// The name of a net on its own board
fn own_name(item: &ItemRef) -> &str {
    match &item.item {
        Item::Net(net) => &net.name,
        _ => "",
    }
}

/// Whether one of the net's members has a name with every word
fn names_match(words: &[String], net: &NetRow) -> bool {
    let mut names = net.members.iter().chain([&net.net.item]).map(own_name);
    names.any(|name| {
        let last = name.rsplit('/').next().unwrap_or(name);
        matched(words, &[name, last]).is_some()
    })
}

fn listing(net: &NetRow, others: &[&str]) -> Listing {
    let what = match net.power {
        NetPower::Ground => Some("ground".to_owned()),
        NetPower::Rail { volts: Some(volts) } => Some(super::diagram::volts(Some(volts))),
        NetPower::Rail { volts: None } => Some("rail".to_owned()),
        NetPower::Signal => net.class.clone(),
    };
    let about = match (&net.power, &what) {
        (NetPower::Signal, Some(class)) => format!("Class {class}"),
        (NetPower::Signal, None) => "The design states no class".to_owned(),
        (NetPower::Rail { volts: None }, _) => "A rail of unknown voltage".to_owned(),
        (NetPower::Rail { .. }, Some(volts)) => format!("A rail of {volts}"),
        _ => "A ground".to_owned(),
    };
    let about = match others.is_empty() {
        true => about,
        false => format!("{about}\nAlso on {}", others.join(", ")),
    };
    let trail = what
        .iter()
        .map(String::as_str)
        .chain(others.iter().copied());
    Listing {
        item: net.net.item.clone(),
        items: net.members.clone(),
        name: own_name(&net.net.item).to_owned(),
        trail: trail.collect::<Vec<_>>().join(" · "),
        about,
        why_not: match net.power {
            NetPower::Signal | NetPower::Rail { .. } => None,
            NetPower::Ground => Some(GROUND),
        },
    }
}
