//! Which part is in which block: sheets as drawn, functions around an IC or connector, or the parts.
//!
//! Every part is in one closed block, or it is left over with a reason. Blocks of the same thing with the same
//! neighbours become one with a count.

use super::own::Own;
use super::serve::{self, Served};
use super::{At, BlockId, BlockOptions, Boards, LeftoverReason, Level};
use erc_model::{BoardId, SheetId, Subject};
use std::collections::{BTreeMap, BTreeSet};

/// What a block stands for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum What<'s> {
    /// A block of the project file, by its name
    Own(&'s str),
    /// A sheet with those below it
    Sheet(SheetId),
    /// The parts drawn on the root sheet itself
    Root(SheetId),
    /// An IC or connector with what serves it
    Function(At),
    Part(At),
}

/// A block before it has its words
#[derive(Debug)]
pub(super) struct Draft<'s> {
    pub id: BlockId,
    /// Its place in [`Reduced::drafts`]
    pub parent: Option<usize>,
    pub board: BoardId,
    pub what: What<'s>,
    /// With those of the blocks in it
    pub parts: BTreeSet<At>,
    pub is_open: bool,
    /// The main parts of the same blocks it stands for, its own first; empty for a sheet
    pub alike: Vec<At>,
}

impl Draft<'_> {
    /// Whether it holds more than the box itself shows
    pub fn can_open(&self) -> bool {
        match self.what {
            What::Part(_) => false,
            What::Function(_) => self.parts.len() > 1,
            What::Own(_) | What::Sheet(_) | What::Root(_) => !self.parts.is_empty(),
        }
    }
}

/// The boards as blocks
#[derive(Debug, Default)]
pub(super) struct Reduced<'s> {
    /// A block stands before those in it
    pub drafts: Vec<Draft<'s>>,
    /// The closed block each part is in
    pub shown: BTreeMap<At, usize>,
    pub leftovers: Vec<(At, LeftoverReason)>,
}

pub(super) fn reduce<'s>(
    boards: &Boards<'s>,
    own: &Own<'s>,
    options: &BlockOptions,
) -> Reduced<'s> {
    let mut reducer = Reducer {
        boards,
        served: serve::served(boards),
        options,
        out: Reduced::default(),
    };
    let mut free: BTreeSet<At> = boards.parts().collect();
    reducer.own(own, &mut free);
    for board in boards.on.keys() {
        let parts = free.iter().filter(|(on, _)| on == board).copied().collect();
        match options.level {
            Level::Sheets => reducer.sheets(*board, None, None, &parts),
            Level::Functions => reducer.functions(None, &parts),
            Level::Parts => reducer.parts(None, &parts),
        }
    }
    reducer.out
}

struct Reducer<'r, 's> {
    boards: &'r Boards<'s>,
    served: Served,
    options: &'r BlockOptions,
    out: Reduced<'s>,
}

impl<'s> Reducer<'_, 's> {
    /// The blocks of the project file with what serves the parts they name; takes theirs out of `free`
    fn own(&mut self, own: &Own<'s>, free: &mut BTreeSet<At>) {
        let mut taken: BTreeMap<&'s str, BTreeSet<At>> = BTreeMap::new();
        // What is named goes before what comes along
        for (name, block) in &own.blocks {
            let parts = block.parts.iter().filter(|p| free.remove(p));
            taken.entry(name).or_default().extend(parts);
        }
        for (name, block) in &own.blocks {
            let parts = block.on_sheets.iter().filter(|p| free.remove(p));
            taken.entry(name).or_default().extend(parts);
        }
        for (name, block) in &own.blocks {
            let served = |p: &At| matches!(&self.served[p], Ok(main) if block.parts.contains(main));
            let along: Vec<At> = free.iter().filter(|p| served(p)).copied().collect();
            for part in &along {
                free.remove(part);
            }
            taken.entry(name).or_default().extend(along);
        }
        for (name, parts) in taken {
            let hidden = own.blocks[name].def.hide;
            let Some(board) = parts.first().map(|(board, _)| *board) else {
                continue;
            };
            if hidden {
                let why = || LeftoverReason::Hidden(name.to_owned());
                self.out.leftovers.extend(parts.iter().map(|p| (*p, why())));
                continue;
            }
            let id = BlockId::new(format!("own {name}"));
            let at = self.add(id, None, board, What::Own(name), parts.clone());
            // At the level of parts nothing is closed
            if self.options.level == Level::Parts {
                self.out.drafts[at].is_open = true;
                self.parts(Some(at), &parts);
            } else if self.out.drafts[at].is_open {
                self.functions(Some(at), &parts);
            } else {
                self.show(at);
            }
        }
    }

    /// The sheets in `sheet`, or in the root of the board, and the parts drawn on it itself
    fn sheets(
        &mut self,
        board: BoardId,
        parent: Option<usize>,
        sheet: Option<SheetId>,
        parts: &BTreeSet<At>,
    ) {
        let b = self.boards.board(board);
        let ids = || (0..b.sheets.len()).map(SheetId::from_index);
        let root = ids().find(|s| b.sheet(*s).parent.is_none());
        let Some(at) = sheet.or(root) else {
            return self.functions(parent, parts);
        };
        let sheet_of = |part: &At| b.part(part.1).sheet;
        let itself: BTreeSet<At> = parts
            .iter()
            .filter(|p| sheet_of(p) == at)
            .copied()
            .collect();
        if parent.is_some() {
            self.functions(parent, &itself);
        } else if !itself.is_empty() {
            let id = self.id("root", Subject::Sheet(board, at), None);
            let block = self.add(id, None, board, What::Root(at), itself.clone());
            if self.out.drafts[block].is_open {
                self.functions(Some(block), &itself);
            } else {
                self.show(block);
            }
        }
        for child in ids().filter(|s| b.sheet(*s).parent == Some(at)) {
            let below = |mut s: SheetId| loop {
                if s == child {
                    break true;
                }
                match b.sheet(s).parent {
                    Some(up) => s = up,
                    None => break false,
                }
            };
            let inside: BTreeSet<At> = parts
                .iter()
                .filter(|p| below(sheet_of(p)))
                .copied()
                .collect();
            // A sheet without parts of its own, or whose parts a block of the project file took
            if inside.is_empty() {
                continue;
            }
            let id = self.id("sheet", Subject::Sheet(board, child), None);
            let block = self.add(id, parent, board, What::Sheet(child), inside.clone());
            if self.out.drafts[block].is_open {
                self.sheets(board, Some(block), Some(child), &inside);
            } else {
                self.show(block);
            }
        }
    }

    /// The functions that have a part among `parts`, with those parts only
    fn functions(&mut self, parent: Option<usize>, parts: &BTreeSet<At>) {
        let mut by_main: BTreeMap<At, BTreeSet<At>> = BTreeMap::new();
        let mut alone = BTreeSet::new();
        for part in parts {
            match &self.served[part] {
                Ok(main) => {
                    by_main.entry(*main).or_default().insert(*part);
                }
                // It was in the block that is open now: it stays in there as a box of its own
                Err(LeftoverReason::ServesNothing) if parent.is_some() => {
                    alone.insert(*part);
                }
                Err(reason) => self.out.leftovers.push((*part, reason.clone())),
            }
        }
        let first = self.out.drafts.len();
        for (main, parts) in by_main {
            let id = self.id("function", Subject::Part(main.0, main.1), parent);
            let at = self.add(id, parent, main.0, What::Function(main), parts);
            self.show(at);
        }
        self.join_alike(first);
        for at in first..self.out.drafts.len() {
            let draft = &mut self.out.drafts[at];
            draft.is_open &= draft.can_open();
            if draft.is_open {
                let parts = draft.parts.clone();
                self.parts(Some(at), &parts);
            }
        }
        self.parts(parent, &alone);
    }

    /// A block for each part
    fn parts(&mut self, parent: Option<usize>, parts: &BTreeSet<At>) {
        let first = self.out.drafts.len();
        for part in parts {
            if let Some(reason) = serve::left_out(self.boards, *part) {
                self.out.leftovers.push((*part, reason));
                continue;
            }
            let id = self.id("part", Subject::Part(part.0, part.1), None);
            let at = self.add(id, parent, part.0, What::Part(*part), [*part].into());
            self.show(at);
        }
        self.join_alike(first);
    }

    /// The id of a block for an item, and for a piece of it the block it is in
    fn id(&self, role: &str, subject: Subject, within: Option<usize>) -> BlockId {
        let snapshot = &self.boards.selected.snapshot;
        let item = snapshot
            .item(subject)
            .expect("the subject is of the snapshot's design");
        let item = item.without_project();
        BlockId(match within {
            Some(at) => format!("{role} {item} in {}", self.out.drafts[at].id),
            None => format!("{role} {item}"),
        })
    }

    fn add(
        &mut self,
        id: BlockId,
        parent: Option<usize>,
        board: BoardId,
        what: What<'s>,
        parts: BTreeSet<At>,
    ) -> usize {
        self.out.drafts.push(Draft {
            is_open: self.options.open.contains(&id),
            id,
            parent,
            board,
            alike: match what {
                What::Function(main) | What::Part(main) => vec![main],
                What::Own(_) | What::Sheet(_) | What::Root(_) => Vec::new(),
            },
            what,
            parts,
        });
        let at = self.out.drafts.len() - 1;
        let draft = &mut self.out.drafts[at];
        draft.is_open &= draft.can_open();
        at
    }

    /// Puts the parts of a closed block into it
    fn show(&mut self, at: usize) {
        let parts = self.out.drafts[at].parts.iter();
        self.out.shown.extend(parts.map(|p| (*p, at)));
    }

    /// Joins the blocks from `first` on that are the same thing with the same neighbours; nothing may refer to those
    /// behind `first` but [`Reduced::shown`]
    fn join_alike(&mut self, first: usize) {
        let mut groups: BTreeMap<Alike, usize> = BTreeMap::new();
        let drafts = self.out.drafts.split_off(first);
        for mut draft in drafts {
            let key = self.alike(&draft);
            let next = self.out.drafts.len();
            let at = key.map_or(next, |key| *groups.entry(key).or_insert(next));
            if at == next {
                self.out.drafts.push(draft);
                continue;
            }
            let into = &mut self.out.drafts[at];
            into.is_open |= draft.is_open;
            into.alike.append(&mut draft.alike);
            into.parts.append(&mut draft.parts);
        }
        for at in first..self.out.drafts.len() {
            self.show(at);
        }
    }

    /// What two blocks have in common when one may stand for both; `None` for one that stands for itself
    fn alike(&self, draft: &Draft<'_>) -> Option<Alike> {
        let (What::Function(main) | What::Part(main)) = draft.what else {
            return None;
        };
        let class = self.boards.class(main);
        if class.is_programmable() {
            return None;
        }
        let b = self.boards.board(main.0);
        let part = b.part(main.1);
        let mut next_to: BTreeSet<At> = BTreeSet::new();
        let mut supplies = BTreeSet::new();
        for (board, id) in &draft.parts {
            let nets = b.part(*id).pins.iter().filter_map(|p| b.pin(*p).net);
            for net in nets {
                if serve::is_power(self.boards, *board, net) {
                    supplies.insert(net.index());
                    continue;
                }
                let others = b.net(net).pins.iter().map(|p| (*board, b.pin(*p).part));
                let others = others.filter(|other| !draft.parts.contains(other));
                next_to.extend(others.filter_map(|other| match draft.what {
                    What::Function(_) => self.served.get(&other)?.as_ref().ok().copied(),
                    _ => Some(other),
                }));
            }
        }
        Some(Alike {
            board: main.0.index(),
            class: class.name(),
            value: part.field("Value").unwrap_or_default().to_owned(),
            lib_id: part.lib_id.clone(),
            parts: draft.parts.len(),
            next_to,
            supplies,
        })
    }
}

/// The same thing in the same place of the circuit
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Alike {
    board: usize,
    class: &'static str,
    value: String,
    lib_id: String,
    parts: usize,
    next_to: BTreeSet<At>,
    supplies: BTreeSet<usize>,
}
