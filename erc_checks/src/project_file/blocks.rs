//! `[blocks.NAME]`: a block of the block diagram by the name a person gives it (VIEW-62): the parts and sheets it
//! holds, its kind and what it does.
//!
//! ```toml
//! [blocks."Motor driver"]
//! kind = "supply"
//! text = "Drives the two pumps"
//! sheets = ["/Pumps/"]
//! [blocks."Motor driver".parts.U7]
//! value = "DRV8833"
//! footprint = "Package_SO:HTSSOP-16"
//! ```
//!
//! References change, so an entry records the value and footprint of a part as `[parts.REF]` does.
//!
//! A linked board brings the blocks of its own project file along ([`of_linked`]). The host's file names what is on it
//! with the board in front: the part `sensor/U1`, the sheet `sensor/MCU/`, the block `sensor/Power`.

use super::nets::toml_key;
use super::{ProjectFileError, Reader, kind};
use crate::ctx::Config;
use crate::link::settings;
use erc_model::system::designator;
use erc_model::{BoardId, Design, SheetId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use toml::Value;

/// The table of the project file
pub const TABLE: &str = "blocks";

/// How many blocks a project may name
const BLOCKS_MAX: usize = 512;

/// What a block of the diagram is
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    /// A part that runs firmware or a bitstream
    Mcu,
    /// It makes or switches a supply
    Supply,
    Connector,
    /// It turns one interface or level into another
    Interface,
    Sensor,
    Memory,
    /// It keeps a fault or a discharge from the rest
    Protection,
    Other,
}

impl BlockKind {
    /// Every kind, in the order of a list
    pub const ALL: [BlockKind; 8] = [
        BlockKind::Mcu,
        BlockKind::Supply,
        BlockKind::Connector,
        BlockKind::Interface,
        BlockKind::Sensor,
        BlockKind::Memory,
        BlockKind::Protection,
        BlockKind::Other,
    ];

    /// The name in the project file (`mcu`)
    pub fn name(self) -> &'static str {
        match self {
            BlockKind::Mcu => "mcu",
            BlockKind::Supply => "supply",
            BlockKind::Connector => "connector",
            BlockKind::Interface => "interface",
            BlockKind::Sensor => "sensor",
            BlockKind::Memory => "memory",
            BlockKind::Protection => "protection",
            BlockKind::Other => "other",
        }
    }

    /// The kind of this name in the project file
    pub fn from_name(name: &str) -> Option<BlockKind> {
        BlockKind::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// One block as the project file gives it
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockDef {
    /// `None`: as the parts say
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<BlockKind>,
    /// What it does, for people
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The sheets it holds with all in them, by path (`/MCU/`, `sensor/MCU/` of a linked board)
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub sheets: BTreeSet<String>,
    /// The parts it holds by reference (`U7`, `sensor/U1` of a linked board); each brings what serves it
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, SeenPart>,
    /// The diagram leaves the block out and says so
    #[serde(default)]
    pub hide: bool,
}

/// What a part was when a person put it into a block
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenPart {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint: Option<String>,
}

impl BlockDef {
    /// The block that the own project file of the linked `board` has, as the host's file writes it: each part and
    /// sheet with the board in front. What it holds of boards linked to that one is left out: they are not in the
    /// host's design.
    pub fn of_linked(&self, board: &str) -> BlockDef {
        let sheets = self.sheets.iter().filter(|path| is_own_sheet(path));
        let parts = self.parts.iter().filter(|(name, _)| is_own_part(name));
        BlockDef {
            sheets: sheets.map(|path| format!("{board}{path}")).collect(),
            parts: parts
                .map(|(name, seen)| (designator(board, false, name), seen.clone()))
                .collect(),
            ..self.clone()
        }
    }
}

/// Whether a reference is of the file's own board, not of one linked to it
pub fn is_own_part(reference: &str) -> bool {
    !reference.contains('/')
}

/// Whether a sheet path is of the file's own board, not of one linked to it
pub fn is_own_sheet(path: &str) -> bool {
    path.starts_with('/')
}

/// The name in the host's project file of the block that the own file of the linked `board` calls `name`
pub fn linked_name(board: &str, name: &str) -> String {
    format!("{board}/{name}")
}

/// What the own project file of a linked board states, its blocks among it; `None` for the host's own boards
pub fn of_linked<'c>(host: &'c Config, design: &Design, board: BoardId) -> Option<&'c Config> {
    let (_, def) = settings::def_of(host, design, board)?;
    Some(&def.project.config)
}

/// The path of a sheet as the project file of the host writes it: `/MCU/`, or `sensor/MCU/` of a linked board
pub fn sheet_key(design: &Design, board: BoardId, sheet: SheetId) -> String {
    let b = design.board(board);
    let path = b.sheet_path(sheet);
    match board.index() {
        0 => path,
        _ => format!("{}{path}", b.name),
    }
}

/// The board that a sheet path of the host's project file names, with the path on it; `None` in place of the board
/// for the host's own boards, and `None` for a board that the design does not have
pub fn sheet_place<'p>(design: &Design, key: &'p str) -> Option<(Option<BoardId>, &'p str)> {
    if is_own_sheet(key) {
        return Some((None, key));
    }
    let mut linked = design.boards.iter().enumerate().skip(1);
    linked.find_map(|(at, board)| {
        let path = key.strip_prefix(board.name.as_str())?;
        is_own_sheet(path).then(|| (Some(BoardId::from_index(at)), path))
    })
}

/// Every `[blocks.NAME]` table
pub(super) fn read(
    r: &mut Reader,
    v: &Value,
    blocks: &mut BTreeMap<String, BlockDef>,
) -> Result<(), ProjectFileError> {
    let tables = r.table(TABLE, v)?;
    if tables.len() > BLOCKS_MAX {
        let why = format!("{} blocks, {BLOCKS_MAX} at most", tables.len());
        return Err(r.err(TABLE, why));
    }
    // By the part or sheet, the block that has it
    let mut taken: BTreeMap<String, &str> = BTreeMap::new();
    for (name, v) in tables {
        let path = format!("{TABLE}.{}", toml_key(name));
        if name.trim().is_empty() {
            return Err(r.err(&path, "a block needs a name"));
        }
        let block = read_one(r, &path, v)?;
        for held in block.parts.keys().chain(&block.sheets) {
            if let Some(other) = taken.insert(held.clone(), name) {
                return Err(r.err(&path, format!("{held} is in the block {other} already")));
            }
        }
        blocks.insert(name.clone(), block);
    }
    Ok(())
}

fn read_one(r: &mut Reader, path: &str, v: &Value) -> Result<BlockDef, ProjectFileError> {
    let mut block = BlockDef::default();
    for (key, v) in r.table(path, v)? {
        let path = format!("{path}.{}", toml_key(key));
        match key.as_str() {
            "kind" => {
                let name = r.string(&path, v)?;
                let known = BlockKind::from_name(name).ok_or_else(|| {
                    let names = BlockKind::ALL.map(BlockKind::name).join(", ");
                    r.err(&path, format!("one of {names}, not {name:?}"))
                })?;
                block.kind = Some(known);
            }
            "text" => block.text = Some(r.string(&path, v)?.to_owned()),
            "sheets" => {
                let list = v.as_array().ok_or_else(|| {
                    r.err(&path, format!("a list of sheet paths, not {}", kind(v)))
                })?;
                for sheet in list {
                    let sheet = r.string(&path, sheet)?;
                    if !sheet.ends_with('/') {
                        let why = format!(
                            "a sheet path such as \"/MCU/\", or \"sensor/MCU/\" of a linked board, not {sheet:?}"
                        );
                        return Err(r.err(&path, why));
                    }
                    block.sheets.insert(sheet.to_owned());
                }
            }
            "parts" => {
                for (reference, v) in r.table(&path, v)? {
                    let path = format!("{path}.{}", toml_key(reference));
                    let part = read_seen(r, &path, v)?;
                    block.parts.insert(reference.clone(), part);
                }
            }
            "hide" => block.hide = r.boolean(&path, v)?,
            _ => r.unknown(&path),
        }
    }
    Ok(block)
}

fn read_seen(r: &mut Reader, path: &str, v: &Value) -> Result<SeenPart, ProjectFileError> {
    let mut seen = SeenPart::default();
    for (key, v) in r.table(path, v)? {
        let path = format!("{path}.{}", toml_key(key));
        match key.as_str() {
            "value" => seen.value = Some(r.string(&path, v)?.to_owned()),
            "footprint" => seen.footprint = Some(r.string(&path, v)?.to_owned()),
            _ => r.unknown(&path),
        }
    }
    Ok(seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_file::ProjectFile;

    #[test]
    fn a_table_reads_as_the_block() {
        let text = "[blocks.Pumps]\nkind = \"supply\"\ntext = \"two pumps\"\nsheets = [\"/P/\"]\nhide = true\n\
                    [blocks.Pumps.parts.U7]\nvalue = \"X\"\nfootprint = \"Y\"\n";
        let config = ProjectFile::parse("t.berc.toml", text).unwrap().config;
        let seen = SeenPart {
            value: Some("X".into()),
            footprint: Some("Y".into()),
        };
        let expected = BlockDef {
            kind: Some(BlockKind::Supply),
            text: Some("two pumps".into()),
            sheets: ["/P/".to_owned()].into(),
            parts: [("U7".to_owned(), seen)].into(),
            hide: true,
        };
        assert_eq!(config.blocks["Pumps"], expected);
    }

    #[test]
    fn what_is_wrong_is_named() {
        let error = |text: &str| {
            let read = ProjectFile::parse("t.berc.toml", text);
            read.unwrap_err().to_string()
        };
        let e = error("[blocks.A]\nkind = \"cpu\"\n");
        assert!(e.contains("one of mcu, supply"), "{e}");
        let e = error("[blocks.A]\nsheets = [\"MCU\"]\n");
        assert!(e.contains("a sheet path"), "{e}");
        let e = error("[blocks.A]\nsheets = [\"\"]\n");
        assert!(e.contains("a sheet path"), "{e}");
        let e = error("[blocks.A.parts.U1]\n[blocks.B.parts.U1]\n");
        assert!(e.contains("U1 is in the block A already"), "{e}");
    }

    #[test]
    fn a_block_of_a_linked_board_has_the_board_in_front() {
        let text = "[blocks.Power]\ntext = \"5 V in\"\nsheets = [\"/P/\", \"far/Q/\"]\n\
                    [blocks.Power.parts.U7]\nvalue = \"X\"\n[blocks.Power.parts.\"far/U1\"]\n";
        let config = ProjectFile::parse("t.berc.toml", text).unwrap().config;
        let seen = SeenPart {
            value: Some("X".into()),
            footprint: None,
        };
        let expected = BlockDef {
            text: Some("5 V in".into()),
            sheets: ["sensor@A/P/".to_owned()].into(),
            parts: [("sensor@A/U7".to_owned(), seen)].into(),
            ..BlockDef::default()
        };
        assert_eq!(config.blocks["Power"].of_linked("sensor@A"), expected);
    }
}
