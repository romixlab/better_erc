//! The blocks a person names in the project file (VIEW-62): which parts each holds, and what in the file does not fit
//! the design any more.

use super::{At, Boards};
use erc_checks::internals::apply::part_by_key;
use erc_checks::project_file::blocks::{BlockDef, TABLE};
use erc_checks::project_file::nets::toml_key;
use erc_model::{BoardId, SheetId};
use std::collections::{BTreeMap, BTreeSet};

/// The named blocks of the project file on the boards of a diagram
#[derive(Default)]
pub(super) struct Own<'s> {
    /// By name
    pub blocks: BTreeMap<&'s str, OwnBlock<'s>>,
    /// A sentence for each entry that does not fit
    pub notes: Vec<String>,
}

/// A block of the project file with what it means here
pub(super) struct OwnBlock<'s> {
    pub def: &'s BlockDef,
    /// The parts it names
    pub parts: BTreeSet<At>,
    /// The parts of the sheets it names
    pub on_sheets: BTreeSet<At>,
}

impl<'s> Own<'s> {
    pub fn of(boards: &Boards<'s>) -> Own<'s> {
        let mut own = Own::default();
        let snapshot = &boards.selected.snapshot;
        let Some(file) = &snapshot.project_file else {
            return own;
        };
        for (name, def) in &file.config.blocks {
            let table = format!("{TABLE}.{}", toml_key(name));
            let mut block = OwnBlock {
                def,
                parts: BTreeSet::new(),
                on_sheets: BTreeSet::new(),
            };
            for (reference, seen) in &def.parts {
                let Some((board, id)) = part_by_key(&snapshot.design, reference) else {
                    let note = format!("{table}: no board has a part {reference}");
                    own.notes.push(note);
                    continue;
                };
                let part = boards.board(board).part(id);
                for (field, was) in [("Value", &seen.value), ("Footprint", &seen.footprint)] {
                    let now = part.field(field).unwrap_or_default();
                    if let Some(was) = was.as_ref().filter(|was| *was != now) {
                        own.notes.push(format!(
                            "{table}: {reference} is now {now:?}, not {was:?}: check that it still belongs there"
                        ));
                    }
                }
                if boards.on.contains_key(&board) {
                    block.parts.insert((board, id));
                }
            }
            for path in &def.sheets {
                let parts = parts_on(boards, path);
                match parts {
                    Some(parts) => block.on_sheets.extend(parts),
                    None => own.notes.push(format!("{table}: no sheet {path}")),
                }
            }
            own.blocks.insert(name, block);
        }
        own
    }
}

/// The parts on a sheet of the project's own boards and on those below it; `None` for a path no board has
fn parts_on(boards: &Boards<'_>, path: &str) -> Option<BTreeSet<At>> {
    let own_boards = boards.selected.snapshot.own_boards;
    let mut is_found = false;
    let mut out = BTreeSet::new();
    for index in 0..own_boards {
        let id = BoardId::from_index(index);
        let board = boards.board(id);
        let is_in = |sheet: usize| {
            let own = board.sheet_path(SheetId::from_index(sheet));
            own.starts_with(path)
        };
        let sheets: Vec<bool> = (0..board.sheets.len()).map(is_in).collect();
        is_found |= sheets.contains(&true);
        if boards.on.contains_key(&id) {
            let parts = boards.parts().filter(|(on, _)| *on == id);
            out.extend(parts.filter(|(_, p)| sheets[board.part(*p).sheet.index()]));
        }
    }
    is_found.then_some(out)
}
