//! Which part is in which block: sheets as drawn, functions around an IC or connector, or the parts.
//!
//! Every part is in one closed block, or it is left over with a reason. Blocks of the same thing with the same
//! neighbours become one with a count, also where the neighbours are such blocks themselves: three half bridges with a
//! motor connector each are one block of three half bridges beside one of three connectors.

use super::own::{Own, OwnName};
use super::serve::{self, Served};
use super::{At, BlockId, BlockOptions, Boards, LeftoverReason, Level};
use erc_analysis::value::format_si;
use erc_model::{BoardId, NetId, SheetId, Subject, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// How far away from two blocks a difference still keeps them apart
const ALIKE_STEPS_MAX: usize = 16;

/// A net with more blocks on it than this is shared, such as a bus or a supply of the board. With no more it is a line
/// between the two, also when it is a rail one switches for the other.
const OWN_NET_BLOCKS_MAX: usize = 2;

/// What a block stands for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum What<'s> {
    /// A block of the project file, by its name
    Own(OwnName<'s>),
    /// A sheet with those below it
    Sheet(SheetId),
    /// The parts drawn on the root sheet itself
    Root(SheetId),
    /// An IC or connector with what serves it
    Function(At),
    /// What serves an IC or connector that is in another block, such as on another sheet
    Piece(At),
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
    /// The main parts of the same blocks it stands for, its own first; empty for one without a main part
    pub alike: Vec<At>,
}

impl Draft<'_> {
    /// Whether it holds more than the box itself shows
    pub fn can_open(&self) -> bool {
        match self.what {
            What::Part(_) => false,
            What::Function(_) => self.parts.len() > 1,
            What::Own(_) | What::Sheet(_) | What::Root(_) | What::Piece(_) => {
                !self.parts.is_empty()
            }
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
        interfaces: interfaces(boards),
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
    interfaces: Interfaces,
    options: &'r BlockOptions,
    out: Reduced<'s>,
}

impl<'s> Reducer<'_, 's> {
    /// The blocks of the project file with what serves their parts; takes theirs out of `free`
    fn own(&mut self, own: &Own<'s>, free: &mut BTreeSet<At>) {
        let mut taken: BTreeMap<OwnName<'s>, BTreeSet<At>> = BTreeMap::new();
        // What is named goes before what comes along
        for (name, block) in &own.blocks {
            let parts = block.parts.iter().filter(|p| free.remove(p));
            taken.entry(*name).or_default().extend(parts);
        }
        for (name, block) in &own.blocks {
            let parts = block.on_sheets.iter().filter(|p| free.remove(p));
            taken.entry(*name).or_default().extend(parts);
        }
        for parts in taken.values_mut() {
            let served = |p: &At| matches!(&self.served[p], Ok(main) if parts.contains(main));
            let along: Vec<At> = free.iter().filter(|p| served(p)).copied().collect();
            for part in &along {
                free.remove(part);
            }
            parts.extend(along);
        }
        for (name, parts) in taken {
            let hidden = own.blocks[&name].def.hide;
            let Some(board) = parts.first().map(|(board, _)| *board) else {
                continue;
            };
            if hidden {
                let why = || LeftoverReason::Hidden(name.to_string());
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
            let (role, what) = match parts.contains(&main) {
                true => ("function", What::Function(main)),
                false => ("piece", What::Piece(main)),
            };
            let id = self.id(role, Subject::Part(main.0, main.1), parent);
            let at = self.add(id, parent, main.0, what, parts);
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
                What::Own(_) | What::Sheet(_) | What::Root(_) | What::Piece(_) => Vec::new(),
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
        let drafts = self.out.drafts.split_off(first);
        let groups = self.groups(&drafts);
        let mut places: BTreeMap<usize, usize> = BTreeMap::new();
        for (mut draft, group) in drafts.into_iter().zip(groups) {
            let next = self.out.drafts.len();
            let at = *places.entry(group).or_insert(next);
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

    /// The group of each block: those of one group are the same thing with the same neighbours
    ///
    /// Blocks that look the same start in one group. A group is split while its blocks have neighbours of different
    /// groups, so that neighbours that are alike count as the same.
    fn groups(&self, drafts: &[Draft<'_>]) -> Vec<usize> {
        let nets = self.nets(drafts);
        let mains: Vec<Option<At>> = drafts.iter().map(main_of).collect();
        let places = mains.iter().enumerate();
        let places: BTreeMap<At, usize> = places.filter_map(|(i, m)| Some(((*m)?, i))).collect();
        let mut looks = Vec::with_capacity(drafts.len());
        let mut beside: Vec<BTreeSet<Neighbour>> = Vec::with_capacity(drafts.len());
        for (index, draft) in drafts.iter().enumerate() {
            looks.push(match self.look(draft, &nets) {
                Some(look) => Ok(look),
                None => Err(index),
            });
            let mut next_to = BTreeSet::new();
            for net in draft.parts.iter().flat_map(|at| self.lines(*at, &nets)) {
                let blocks = nets[&net].iter();
                let others = blocks.filter(|other| Some(**other) != mains[index]);
                next_to.extend(others.map(|other| match places.get(other) {
                    Some(at) => Neighbour::Block(*at),
                    None => Neighbour::Outside(*other),
                }));
            }
            beside.push(next_to);
        }
        let rows = self.rows(&mains, &beside);
        let mut together = vec![BTreeSet::new(); drafts.len()];
        for (index, next_to) in beside.into_iter().enumerate() {
            let next_to = next_to.into_iter().map(|n| match n {
                Neighbour::Block(at) => Neighbour::Block(rows[at]),
                outside @ Neighbour::Outside(_) => outside,
            });
            let others = next_to.filter(|n| *n != Neighbour::Block(rows[index]));
            together[rows[index]].extend(others);
        }

        let (mut groups, mut count) = numbered(rows.iter().map(|row| &looks[*row]));
        for _ in 0..ALIKE_STEPS_MAX {
            let keys = rows.iter().map(|row| {
                let own = groups[*row];
                let mut next_to: BTreeMap<Neighbour, usize> = BTreeMap::new();
                for neighbour in &together[*row] {
                    let group = match neighbour {
                        Neighbour::Block(at) => Neighbour::Block(groups[*at]),
                        Neighbour::Outside(at) => Neighbour::Outside(*at),
                    };
                    // Channels in a row are on each other's lines too, the first and the last on fewer
                    if group != Neighbour::Block(own) {
                        *next_to.entry(group).or_default() += 1;
                    }
                }
                (own, next_to)
            });
            let (split, more) = numbered(keys.collect::<Vec<_>>());
            groups = split;
            if more == count {
                break;
            }
            count = more;
        }
        groups
    }

    /// The first block of the row each block is in: LEDs with a controller inside pass their data on from one to the next,
    /// which is one strip. Every other block is a row by itself.
    fn rows(&self, mains: &[Option<At>], beside: &[BTreeSet<Neighbour>]) -> Vec<usize> {
        let led = |at: usize| {
            let main = mains[at].filter(|m| self.boards.class(*m).is_led())?;
            let is_function = self.served.get(&main) == Some(&Ok(main));
            let part = self.boards.board(main.0).part(main.1);
            let value = part.field("Value").unwrap_or_default();
            is_function.then_some((value, part.lib_id.as_str()))
        };
        let mut rows: Vec<usize> = (0..mains.len()).collect();
        let mut seen = vec![false; mains.len()];
        for first in 0..mains.len() {
            let Some(kind) = led(first).filter(|_| !seen[first]) else {
                continue;
            };
            let mut next = vec![first];
            while let Some(at) = next.pop() {
                if std::mem::replace(&mut seen[at], true) {
                    continue;
                }
                rows[at] = first;
                for neighbour in &beside[at] {
                    if let Neighbour::Block(other) = neighbour
                        && led(*other) == Some(kind)
                    {
                        next.push(*other);
                    }
                }
            }
        }
        rows
    }

    /// The nets of these blocks, each with the main parts of the functions on it, or its parts where a part is a block
    fn nets(&self, drafts: &[Draft<'_>]) -> Nets {
        let mut out = Nets::new();
        for draft in drafts {
            let is_function = matches!(draft.what, What::Function(_) | What::Piece(_));
            for net in draft.parts.iter().flat_map(|at| self.nets_of(*at)) {
                out.entry(net).or_insert_with(|| {
                    let (board, net) = net;
                    let b = self.boards.board(board);
                    let parts = b.net(net).pins.iter().map(|p| (board, b.pin(*p).part));
                    let blocks = parts.filter_map(|part| match self.served.get(&part)? {
                        Ok(main) if is_function => Some(*main),
                        Err(_) if is_function => None,
                        _ => Some(part),
                    });
                    blocks.collect()
                });
            }
        }
        out
    }

    fn nets_of(&self, (board, part): At) -> BTreeSet<(BoardId, NetId)> {
        let b = self.boards.board(board);
        let nets = b.part(part).pins.iter().filter_map(|p| b.pin(*p).net);
        nets.map(|net| (board, net)).collect()
    }

    /// Whether a net feeds or grounds more than the block at its other end
    fn is_shared_supply(&self, net: (BoardId, NetId), nets: &Nets) -> bool {
        serve::is_power(self.boards, net.0, net.1) && nets[&net].len() > OWN_NET_BLOCKS_MAX
    }

    /// The nets of a part but the supplies it shares with others
    fn lines(&self, at: At, nets: &Nets) -> Vec<(BoardId, NetId)> {
        let of_part = self.nets_of(at).into_iter();
        of_part
            .filter(|net| !self.is_shared_supply(*net, nets))
            .collect()
    }

    /// The voltages that a main part makes, and those on its pins that are no supply it shares with others
    fn volts(&self, main: At, nets: &Nets) -> Vec<String> {
        let circuit = self.boards.on[&main.0].circuit;
        let analyses = &circuit.analyses;
        let own = self.lines(main, nets).into_iter();
        let own = own.filter_map(|(board, net)| circuit.net(board, net));
        let mut rails: BTreeSet<NetId> = own.filter(|n| analyses.power.is_rail(*n)).collect();
        let part = circuit.part(main.0, main.1);
        let converters = part.map(|part| analyses.power_tree.of_part(part));
        rails.extend(converters.into_iter().flatten().filter_map(|c| c.output));
        let volts = rails
            .into_iter()
            .filter_map(|n| analyses.power_tree.volts(n));
        let mut volts: Vec<String> = volts.map(|v| format_si(v, Unit::Volt)).collect();
        volts.sort();
        volts
    }

    /// What a block looks like by itself; `None` for one that stands for itself
    fn look(&self, draft: &Draft<'_>, nets: &Nets) -> Option<Look> {
        let main = main_of(draft)?;
        let class = self.boards.class(main);
        if class.is_programmable() {
            return None;
        }
        let part = self.boards.board(main.0).part(main.1);
        // Capacitors on supplies are beside one channel or another, which is no difference
        let mut parts: BTreeMap<&'static str, usize> = BTreeMap::new();
        for at in &draft.parts {
            let lines = self.lines(*at, nets);
            let is_own = |net: &(BoardId, NetId)| nets[net].len() <= OWN_NET_BLOCKS_MAX;
            if *at != main && lines.iter().any(is_own) {
                *parts.entry(self.boards.class(*at).name()).or_default() += 1;
            }
        }
        let interface = |(board, net): (BoardId, NetId)| {
            let net = self.boards.on[&board].circuit.net(board, net)?;
            self.interfaces.get(&(board, net)).copied()
        };
        let of_main = self.nets_of(main);
        let supplies = of_main.iter().filter(|n| self.is_shared_supply(**n, nets));
        Some(Look {
            board: main.0.index(),
            class: class.name(),
            value: part.field("Value").unwrap_or_default().to_owned(),
            lib_id: part.lib_id.clone(),
            parts,
            supplies: supplies.map(|(_, net)| net.index()).collect(),
            volts: self.volts(main, nets),
            interfaces: if class.is_connector() {
                of_main.iter().copied().filter_map(interface).collect()
            } else {
                BTreeSet::new()
            },
        })
    }
}

/// The interface each net is on, by the board and the net of its circuit
type Interfaces = BTreeMap<(BoardId, NetId), &'static str>;

fn interfaces(boards: &Boards<'_>) -> Interfaces {
    let mut out = Interfaces::new();
    for (board, on) in &boards.on {
        let analyses = &on.circuit.analyses;
        for bus in &analyses.i2c.buses {
            out.extend([bus.scl, bus.sda].map(|net| ((*board, net), "I2C")));
        }
        for interface in &analyses.interfaces.interfaces {
            let nets = interface.lines.iter().map(|l| (*board, l.net));
            out.extend(nets.map(|net| (net, interface.kind.name())));
        }
    }
    out
}

fn main_of(draft: &Draft<'_>) -> Option<At> {
    match draft.what {
        What::Function(main) | What::Part(main) => Some(main),
        What::Own(_) | What::Sheet(_) | What::Root(_) | What::Piece(_) => None,
    }
}

/// A number for each different key, in the order they come, and how many there are
fn numbered<K: Ord>(keys: impl IntoIterator<Item = K>) -> (Vec<usize>, usize) {
    let mut known: BTreeMap<K, usize> = BTreeMap::new();
    let mut numbers = Vec::new();
    for key in keys {
        let next = known.len();
        numbers.push(*known.entry(key).or_insert(next));
    }
    (numbers, known.len())
}

/// The blocks on each net, by their main parts
type Nets = BTreeMap<(BoardId, NetId), BTreeSet<At>>;

/// What a block shares a line with
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Neighbour {
    /// A block among those compared, or their group, by its number
    Block(usize),
    /// A part of a block elsewhere
    Outside(At),
}

/// What two blocks have in common when one may stand for both, their neighbours aside
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Look {
    board: usize,
    class: &'static str,
    value: String,
    lib_id: String,
    /// The parts on lines of its own that serve it, by class
    parts: BTreeMap<&'static str, usize>,
    /// The supplies it shares with other blocks
    supplies: BTreeSet<usize>,
    /// The voltages it makes, and those of the rails on it that no third block shares, as text
    volts: Vec<String>,
    /// What a connector is for: two pin headers of one kind can carry different interfaces
    interfaces: BTreeSet<&'static str>,
}

#[cfg(test)]
mod tests {
    use super::numbered;

    #[test]
    fn equal_keys_have_one_number() {
        assert_eq!(numbered(["b", "a", "b"]), (vec![0, 1, 0], 2));
    }
}
