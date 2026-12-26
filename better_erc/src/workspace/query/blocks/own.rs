//! The blocks a person names in the project file (VIEW-62): which parts each holds, and what in the file does not fit
//! the design any more.
//!
//! A linked board brings the blocks of its own project file along, each with the board in front of its name
//! (`sensor/Power`). The host's file goes first: its block of that name stands in place of the linked board's, and a
//! part that it puts into a block is in no block of the linked board's file. A note tells both.

use super::{At, Boards};
use erc_checks::internals::apply::part_by_key;
use erc_checks::project_file::blocks::{
    BlockDef, SeenPart, TABLE, is_own_part, is_own_sheet, linked_name, of_linked, sheet_place,
};
use erc_checks::project_file::nets::toml_key;
use erc_model::{BoardId, SheetId};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The name of a block: the text of the project file, for one of a linked board's file with the board in front
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct OwnName<'s> {
    /// The linked board whose own file names it; `None` for the project's file
    board: Option<&'s str>,
    name: &'s str,
}

impl fmt::Display for OwnName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.board {
            Some(board) => f.write_str(&linked_name(board, self.name)),
            None => f.write_str(self.name),
        }
    }
}

/// The named blocks of the project files on the boards of a diagram
#[derive(Default)]
pub(super) struct Own<'s> {
    pub blocks: BTreeMap<OwnName<'s>, OwnBlock<'s>>,
    /// A sentence for each entry that does not fit
    pub notes: Vec<String>,
}

/// A block of a project file with what it means here
pub(super) struct OwnBlock<'s> {
    pub def: &'s BlockDef,
    /// The parts it names
    pub parts: BTreeSet<At>,
    /// The parts of the sheets it names. A sheet that is below those of two blocks is in the one that names it, or
    /// the sheet nearest above it.
    pub on_sheets: BTreeSet<At>,
}

impl<'s> Own<'s> {
    pub fn of(boards: &Boards<'s>) -> Own<'s> {
        let mut own = Own::default();
        let snapshot = &boards.selected.snapshot;
        // A board is linked by the project file, so without one there is no linked board either
        let Some(file) = &snapshot.project_file else {
            return own;
        };
        let sheets = Sheets::of(boards);
        own.host(boards, &sheets, &file.config.blocks);
        let mut held: BTreeMap<At, OwnName<'s>> = BTreeMap::new();
        for (name, block) in &own.blocks {
            let parts = block.parts.iter().chain(&block.on_sheets);
            held.extend(parts.map(|at| (*at, *name)));
        }
        // What a block names goes before what is on the sheets of another
        for (name, block) in &own.blocks {
            held.extend(block.parts.iter().map(|at| (*at, *name)));
        }
        for board in boards.on.keys() {
            let Some(config) = of_linked(&file.config, &snapshot.design, *board) else {
                continue;
            };
            let linked = Linked {
                board: *board,
                name: &boards.board(*board).name,
                file: config.file.as_deref().unwrap_or_default(),
                host: &file.file,
            };
            let mut blocks = Vec::new();
            for (name, def) in &config.blocks {
                let of_host = linked_name(linked.name, name);
                match file.config.blocks.contains_key(&of_host) {
                    true => own.notes.push(linked.replaced(name)),
                    false => blocks.push((name.as_str(), def)),
                }
            }
            own.linked(boards, &sheets, &linked, &blocks, &held);
        }
        own
    }

    /// The blocks of the project's own file
    fn host(
        &mut self,
        boards: &Boards<'s>,
        sheets: &Sheets,
        blocks: &'s BTreeMap<String, BlockDef>,
    ) {
        let design = &boards.selected.snapshot.design;
        let own_boards = boards.selected.snapshot.own_boards;
        let mut named: Vec<NamedSheet<'_>> = Vec::new();
        for (name, def) in blocks {
            let own_name = OwnName { board: None, name };
            let table = format!("{TABLE}.{}", toml_key(name));
            if def.parts.is_empty() && def.sheets.is_empty() {
                self.notes
                    .push(format!("{table}: it names no part and no sheet"));
            }
            let mut parts = BTreeSet::new();
            for (reference, seen) in &def.parts {
                match part_by_key(design, reference) {
                    Some(at) => {
                        self.compare(boards, (&table, reference), at, seen);
                        if boards.on.contains_key(&at.0) {
                            parts.insert(at);
                        }
                    }
                    None => {
                        let note = format!("{table}: no board has a part {reference}");
                        self.notes.push(note);
                    }
                }
            }
            for key in &def.sheets {
                let (boards, path, has_board) = match sheet_place(design, key) {
                    Some((Some(board), path)) => (vec![board], path, true),
                    Some((None, path)) => {
                        let own = (0..own_boards).map(BoardId::from_index);
                        (own.collect(), path, false)
                    }
                    None => (Vec::new(), "", false),
                };
                let on = boards.into_iter().filter(|b| sheets.has(*b, path));
                let before = named.len();
                named.extend(on.map(|board| NamedSheet {
                    own: own_name,
                    board,
                    path,
                    has_board,
                }));
                if named.len() == before {
                    self.notes.push(format!("{table}: no sheet {key}"));
                }
            }
            let block = OwnBlock {
                def,
                parts,
                on_sheets: BTreeSet::new(),
            };
            self.blocks.insert(own_name, block);
        }
        for (name, parts) in sheets.shared_out(&named) {
            if let Some(block) = self.blocks.get_mut(&name) {
                block.on_sheets = parts;
            }
        }
    }

    /// The blocks of a linked board's own file, without the parts that `held` has in a block of the host's file
    fn linked(
        &mut self,
        boards: &Boards<'s>,
        sheets: &Sheets,
        linked: &Linked<'s>,
        blocks: &[(&'s str, &'s BlockDef)],
        held: &BTreeMap<At, OwnName<'s>>,
    ) {
        let board = boards.board(linked.board);
        let mut named: Vec<NamedSheet<'_>> = Vec::new();
        let mut found: BTreeMap<OwnName<'s>, OwnBlock<'s>> = BTreeMap::new();
        for &(name, def) in blocks {
            let own_name = OwnName {
                board: Some(linked.name),
                name,
            };
            let table = linked.table(name);
            let mut parts = BTreeSet::new();
            // What the file says of boards linked to that one is about another product
            for (reference, seen) in def.parts.iter().filter(|(r, _)| is_own_part(r)) {
                match board.part_by_designator(reference) {
                    Some(part) => {
                        let at = (linked.board, part);
                        self.compare(boards, (&table, reference), at, seen);
                        parts.insert(at);
                    }
                    None => {
                        let note = format!("{table}: {} has no part {reference}", linked.name);
                        self.notes.push(note);
                    }
                }
            }
            for path in def.sheets.iter().filter(|p| is_own_sheet(p)) {
                match sheets.has(linked.board, path) {
                    true => named.push(NamedSheet {
                        own: own_name,
                        board: linked.board,
                        path,
                        has_board: true,
                    }),
                    false => {
                        let note = format!("{table}: {} has no sheet {path}", linked.name);
                        self.notes.push(note);
                    }
                }
            }
            let block = OwnBlock {
                def,
                parts,
                on_sheets: BTreeSet::new(),
            };
            found.insert(own_name, block);
        }
        for (name, parts) in sheets.shared_out(&named) {
            if let Some(block) = found.get_mut(&name) {
                block.on_sheets = parts;
            }
        }
        for (name, mut block) in found {
            let mut taken: BTreeMap<OwnName<'s>, BTreeSet<At>> = BTreeMap::new();
            let mut is_free = |at: &At| match held.get(at) {
                Some(by) => {
                    taken.entry(*by).or_default().insert(*at);
                    false
                }
                None => true,
            };
            block.parts.retain(&mut is_free);
            block.on_sheets.retain(&mut is_free);
            for (by, parts) in taken {
                let mut names: Vec<&str> = parts
                    .iter()
                    .map(|(_, part)| board.part(*part).designator.as_str())
                    .collect();
                names.sort_by(|x, y| erc_model::natural_cmp(x, y));
                self.notes.push(format!(
                    "{}: {} of {} is in {TABLE}.{} of {}, which goes first",
                    linked.table(name.name),
                    names.join(", "),
                    linked.name,
                    toml_key(by.name),
                    linked.host
                ));
            }
            self.blocks.insert(name, block);
        }
    }

    /// Tells where a part has another value or footprint than when a person put it into the block
    fn compare(
        &mut self,
        boards: &Boards<'_>,
        (table, reference): (&str, &str),
        (board, part): At,
        seen: &SeenPart,
    ) {
        let part = boards.board(board).part(part);
        for (field, was) in [("Value", &seen.value), ("Footprint", &seen.footprint)] {
            let now = part.field(field).unwrap_or_default();
            if let Some(was) = was.as_ref().filter(|was| *was != now) {
                self.notes.push(format!(
                    "{table}: {reference} is now {now:?}, not {was:?}: check that it still belongs there"
                ));
            }
        }
    }
}

/// A linked board with a project file of its own
struct Linked<'s> {
    board: BoardId,
    name: &'s str,
    /// Its project file
    file: &'s str,
    /// The project file of the host
    host: &'s str,
}

impl Linked<'_> {
    /// The entry of its file for a note
    fn table(&self, name: &str) -> String {
        format!("{}: {TABLE}.{}", self.file, toml_key(name))
    }

    /// The note on an entry that one of the host's file stands for
    fn replaced(&self, name: &str) -> String {
        let of_host = linked_name(self.name, name);
        format!(
            "{}: {TABLE}.{} of {} is used in its place",
            self.table(name),
            toml_key(&of_host),
            self.host
        )
    }
}

/// A sheet that a block names
struct NamedSheet<'s> {
    own: OwnName<'s>,
    board: BoardId,
    path: &'s str,
    /// Whether the entry names the board: without it, the path is of every own board that has the sheet
    has_board: bool,
}

/// Every sheet of the design by its path on its board, with the parts on it itself where the board is in the diagram
struct Sheets(BTreeMap<BoardId, Vec<(String, Vec<At>)>>);

impl Sheets {
    fn of(boards: &Boards<'_>) -> Sheets {
        let count = boards.selected.snapshot.design.boards.len();
        let paths = |id: BoardId| {
            let board = boards.board(id);
            let sheets = (0..board.sheets.len()).map(SheetId::from_index);
            sheets.map(|s| (board.sheet_path(s), Vec::new())).collect()
        };
        let ids = (0..count).map(BoardId::from_index);
        let mut out: BTreeMap<BoardId, Vec<(String, Vec<At>)>> =
            ids.map(|id| (id, paths(id))).collect();
        for (board, part) in boards.parts() {
            let sheet = boards.board(board).part(part).sheet.index();
            let sheet = out.get_mut(&board).and_then(|on| on.get_mut(sheet));
            if let Some((_, parts)) = sheet {
                parts.push((board, part));
            }
        }
        Sheets(out)
    }

    /// Whether the board has the sheet, also when it is not in the diagram
    fn has(&self, board: BoardId, path: &str) -> bool {
        let sheets = self.0.get(&board);
        sheets.is_some_and(|on| on.iter().any(|(own, _)| own == path))
    }

    /// The parts of each block by the sheets it names, those below them too: a sheet goes to the block that names the
    /// nearest one, and of two that name the same one to that with the board in its path
    fn shared_out<'s>(&self, named: &[NamedSheet<'s>]) -> BTreeMap<OwnName<'s>, BTreeSet<At>> {
        let mut out: BTreeMap<OwnName<'s>, BTreeSet<At>> = BTreeMap::new();
        for (board, sheets) in &self.0 {
            let here: Vec<_> = named.iter().filter(|n| n.board == *board).collect();
            for (own, parts) in sheets {
                let above = here.iter().filter(|n| own.starts_with(n.path));
                let nearest = above.max_by_key(|n| (n.path.len(), n.has_board));
                if let Some(nearest) = nearest {
                    out.entry(nearest.own).or_default().extend(parts);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::PartId;

    #[test]
    fn a_sheet_goes_to_the_block_that_names_its_board() {
        let (first, second) = (BoardId::from_index(0), BoardId::from_index(1));
        let on = |board: BoardId| vec![("/MCU/".to_owned(), vec![(board, PartId::from_index(0))])];
        let sheets = Sheets([(first, on(first)), (second, on(second))].into());
        let own = |name| OwnName { board: None, name };
        let every = |board| NamedSheet {
            own: own("Z"),
            board,
            path: "/MCU/",
            has_board: false,
        };
        let one = NamedSheet {
            own: own("A"),
            has_board: true,
            ..every(second)
        };
        let out = sheets.shared_out(&[one, every(first), every(second)]);
        let boards = |name| {
            let parts = out.get(&own(name)).into_iter().flatten();
            parts.map(|(board, _)| *board).collect::<Vec<_>>()
        };
        assert_eq!(boards("A"), [second]);
        assert_eq!(boards("Z"), [first]);
    }
}
