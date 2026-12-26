//! What opens and what closes for the box that is marked: a block into what it holds, a sheet between its frame and
//! one box.

use super::BlocksFilter;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{Block, BlockDiagram};
use erc_diagram::{Meaning, SheetBlocks, sheets};

/// The page's filter after each of the two, or why there is nothing to do
pub(super) struct Doors {
    pub opens: Result<BlocksFilter, &'static str>,
    pub closes: Result<BlocksFilter, &'static str>,
}

impl Doors {
    pub(super) fn of(
        picked: Option<&Meaning>,
        diagrams: &[BlockDiagram],
        filter: &BlocksFilter,
    ) -> Doors {
        let nothing = Doors {
            opens: Err("Click a block or a sheet first"),
            closes: Err("Click an open block or one inside it first"),
        };
        match picked {
            Some(Meaning::Sheet(_, sheet)) => of_sheet(sheet, diagrams, filter).unwrap_or(nothing),
            Some(Meaning::Block(project, id)) => {
                let diagram = diagrams.iter().find(|d| d.project == *project);
                let found = diagram.and_then(|d| Some((d, d.block(id)?)));
                found.map_or(nothing, |found| of_block(found, diagrams, filter))
            }
            Some(Meaning::Harnesses(..)) | None => nothing,
        }
    }
}

/// `filter` with a sheet as one box, or with its blocks
pub(super) fn folded(filter: &BlocksFilter, sheet: &ItemRef, is_folded: bool) -> BlocksFilter {
    let mut wanted = filter.clone();
    wanted.shown.folds.insert(sheet.clone(), is_folded);
    wanted
}

/// `None` for a sheet that these diagrams do not draw
fn of_sheet(sheet: &ItemRef, diagrams: &[BlockDiagram], filter: &BlocksFilter) -> Option<Doors> {
    let sheets = sheets(diagrams, &filter.shown);
    let found = sheets.iter().find(|s| s.sheet.item == *sheet)?;
    let (opens, closes) = match found.is_folded {
        true => (
            Ok(folded(filter, sheet, false)),
            Err("The sheet is one box"),
        ),
        false => (
            Err("The sheet shows its blocks"),
            Ok(folded(filter, sheet, true)),
        ),
    };
    Some(Doors { opens, closes })
}

fn of_block(
    (diagram, block): (&BlockDiagram, &Block),
    diagrams: &[BlockDiagram],
    filter: &BlocksFilter,
) -> Doors {
    let opens = if block.is_open {
        Err("The block is open")
    } else if block.can_open {
        let mut wanted = filter.clone();
        wanted.open.insert(block.id.clone());
        Ok(wanted)
    } else {
        Err("The block holds nothing more")
    };
    let mut around = std::iter::successors(Some(block), |b| diagram.block(b.parent.as_ref()?));
    // What the level itself opens does not close
    let closes = match around.find(|b| b.is_open && filter.open.contains(&b.id)) {
        Some(open) => {
            let mut wanted = filter.clone();
            wanted.open.remove(&open.id);
            Ok(wanted)
        }
        None => {
            let has = |s: &&SheetBlocks<'_>| s.blocks.iter().any(|b| b.id == block.id);
            let sheets = sheets(diagrams, &filter.shown);
            let sheet = sheets.iter().filter(|s| !s.is_folded).find(has);
            let sheet = sheet.map(|s| folded(filter, &s.sheet.item, true));
            sheet.ok_or("The block is in no block or sheet that is open")
        }
    };
    Doors { opens, closes }
}
