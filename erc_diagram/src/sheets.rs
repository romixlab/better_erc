//! The sheets of the functions level: a frame around the blocks of each, or one box in place of them.

use crate::Shown;
use better_erc::workspace::query::{Block, BlockDiagram, BlockId, Level, Named};
use better_erc::workspace::{ItemRef, ProjectName};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The most blocks with which the sheets show what is on them until a person folds one: more than these do not fit a
/// window at a size that can be read. What is in an open block does not count: opening one folds nothing.
pub const UNFOLDED_BLOCKS_MAX: usize = 40;

/// A sheet with the blocks whose main part is on it
#[derive(Debug)]
pub struct SheetBlocks<'a> {
    pub project: &'a ProjectName,
    pub board: &'a ItemRef,
    pub sheet: &'a Named,
    /// Its closed blocks, also those in an open one
    pub blocks: Vec<&'a Block>,
    /// Whether one box stands for all of them
    pub is_folded: bool,
}

impl SheetBlocks<'_> {
    /// How many blocks there are, each of the same ones counted
    pub fn count(&self) -> usize {
        self.blocks.iter().map(|b| b.alike.len().max(1)).sum()
    }
}

/// The sheets that are drawn as a frame or a box: at the functions level, those of each board that has blocks on
/// several. A block that names no sheet, such as one of the project file, is in none.
pub fn sheets<'a>(diagrams: &'a [BlockDiagram], shown: &Shown) -> Vec<SheetBlocks<'a>> {
    let all = diagrams.iter().flat_map(|d| &d.blocks);
    let count = all.filter(|b| b.parent.is_none()).count();
    let mut out = Vec::new();
    for diagram in diagrams.iter().filter(|d| d.level == Level::Functions) {
        let mut found: Vec<SheetBlocks<'a>> = Vec::new();
        let mut places: BTreeMap<&ItemRef, usize> = BTreeMap::new();
        let on = sheet_of(diagram);
        for block in &diagram.blocks {
            let Some(&sheet) = on.get(&block.id) else {
                continue;
            };
            let at = *places.entry(&sheet.item).or_insert_with(|| {
                let chosen = shown.folds.get(&sheet.item).copied();
                found.push(SheetBlocks {
                    project: &diagram.project,
                    board: &block.board,
                    sheet,
                    blocks: Vec::new(),
                    is_folded: chosen.unwrap_or(count > UNFOLDED_BLOCKS_MAX),
                });
                found.len() - 1
            });
            if !block.is_open {
                found[at].blocks.push(block);
            }
        }
        // The boards met a second time
        let mut met = BTreeSet::new();
        let several = found.iter().map(|s| s.board);
        let several: BTreeSet<&ItemRef> = several.filter(|b| !met.insert(*b)).collect();
        out.extend(found.into_iter().filter(|s| several.contains(s.board)));
    }
    out
}

/// The sheet of each block: its own, or for one in an open block that of the outermost
fn sheet_of(diagram: &BlockDiagram) -> HashMap<&BlockId, &Named> {
    let mut out: HashMap<&BlockId, &Named> = HashMap::new();
    // A block stands before those in it
    for block in &diagram.blocks {
        let sheet = match &block.parent {
            Some(parent) => out.get(parent).copied(),
            None => block.sheet.as_ref(),
        };
        if let Some(sheet) = sheet {
            out.insert(&block.id, sheet);
        }
    }
    out
}

/// The sheets of one diagram by the blocks on them
pub(crate) struct Folds<'a> {
    pub sheets: Vec<SheetBlocks<'a>>,
    /// Into `sheets`
    on: HashMap<&'a BlockId, usize>,
}

impl<'a> Folds<'a> {
    /// `sheets` are those of `diagram`
    pub fn new(diagram: &'a BlockDiagram, sheets: Vec<SheetBlocks<'a>>) -> Folds<'a> {
        let places: BTreeMap<&ItemRef, usize> = { sheets.iter().enumerate() }
            .map(|(at, s)| (&s.sheet.item, at))
            .collect();
        let on = sheet_of(diagram).into_iter();
        let on = on.filter_map(|(block, sheet)| Some((block, *places.get(&sheet.item)?)));
        Folds {
            on: on.collect(),
            sheets,
        }
    }

    /// The sheet a block is on, when it is drawn
    pub fn of(&self, block: &BlockId) -> Option<&SheetBlocks<'a>> {
        self.on.get(block).map(|at| &self.sheets[*at])
    }

    /// The box a block is seen as
    pub fn place(&self, block: &'a BlockId) -> Place<'a> {
        match self.on.get(block).map(|at| &self.sheets[*at]) {
            Some(sheet) if sheet.is_folded => Place::Sheet(&sheet.sheet.item),
            _ => Place::Block(block),
        }
    }
}

/// A box of the picture
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Place<'a> {
    Block(&'a BlockId),
    /// A folded sheet
    Sheet(&'a ItemRef),
}
