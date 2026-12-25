//! The blocks of project files (VIEW-62): those of a linked board, what goes first, and what no longer fits.

use crate::workspace::{HOST, fixture, linked_copy};
use better_erc::blocks::Blocks;
use better_erc::workspace::query::{Block, BlockDiagram, BlockOptions, Level};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const SHEETS: &str = "wire-16_bus_members";

fn diagram(design: &Path, level: Level) -> BlockDiagram {
    let options = BlockOptions {
        level,
        ..BlockOptions::default()
    };
    Blocks::open(design, None).unwrap().report(&options).diagram
}

/// The host with its sensor board, with `host` added to its project file and `sensor` as that of the sensor board
fn linked(test: &str, host: &str, sensor: &str) -> PathBuf {
    let (main, board) = linked_copy(&format!("blocks-own-{test}"));
    let file = main.with_extension("berc.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text}\n{host}")).unwrap();
    std::fs::write(board.with_extension("berc.toml"), sensor).unwrap();
    main
}

/// A design with four sheets below its root and this project file
fn sheets(test: &str, text: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("blocks-own-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(fixture(SHEETS).parent().unwrap()).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
    }
    let main = dir.join(format!("{SHEETS}.kicad_sch"));
    std::fs::write(main.with_extension("berc.toml"), text).unwrap();
    main
}

fn own<'d>(diagram: &'d BlockDiagram, name: &str) -> Option<&'d Block> {
    let mut blocks = diagram.blocks.iter();
    blocks.find(|b| b.own_name.as_deref() == Some(name))
}

/// The parts of a block with their boards
fn parts(block: &Block) -> BTreeSet<(&str, &str)> {
    let parts = block.parts.iter();
    parts.map(|p| (&*p.item.board.name, &*p.name)).collect()
}

/// Every part of the closed blocks and the leftovers
fn all(diagram: &BlockDiagram) -> Vec<String> {
    let closed = diagram.blocks.iter().filter(|b| !b.is_open);
    let taken = closed.flat_map(|b| b.parts.iter().map(|p| &p.item));
    let left = diagram.leftovers.iter().map(|l| &l.part.item);
    let mut all: Vec<String> = taken.chain(left).map(|i| i.without_project()).collect();
    all.sort_unstable();
    all
}

fn has_note(diagram: &BlockDiagram, texts: &[&str]) {
    let is_it = |note: &&String| texts.iter().all(|t| note.contains(t));
    let count = diagram.notes.iter().filter(is_it).count();
    assert_eq!(count, 1, "{texts:?} in {:#?}", diagram.notes);
}

#[test]
fn a_linked_board_brings_its_blocks() {
    let sensor = "[blocks.Expander]\ntext = \"Reads the buttons\"\n[blocks.Expander.parts.U1]\n";
    let main = linked("brings", "", sensor);
    for level in Level::ALL {
        let diagram = diagram(&main, level);
        let block = own(&diagram, "sensor/Expander").unwrap();
        assert_eq!(block.title, "sensor/Expander");
        assert_eq!(block.text.as_deref(), Some("Reads the buttons"));
        assert_eq!(block.board.board.name, "sensor");
        assert!(parts(block).contains(&("sensor", "U1")));
        assert!(parts(block).iter().all(|(board, _)| *board == "sensor"));
        assert_eq!(diagram.notes, Vec::<String>::new());
        let plain = self::diagram(&fixture(HOST), level);
        assert_eq!(all(&diagram), all(&plain), "{level:?}");
    }
}

#[test]
fn two_boards_have_a_block_of_the_same_name() {
    let host = "[blocks.Main.parts.U1]\n";
    let main = linked("same-name", host, "[blocks.Main.parts.U1]\n");
    let diagram = diagram(&main, Level::Functions);
    assert!(parts(own(&diagram, "Main").unwrap()).contains(&(HOST, "U1")));
    let linked = own(&diagram, "sensor/Main").unwrap();
    assert!(parts(linked).contains(&("sensor", "U1")));
    let ids: BTreeSet<_> = diagram.blocks.iter().map(|b| &b.id).collect();
    assert_eq!(ids.len(), diagram.blocks.len());
}

#[test]
fn the_host_replaces_a_block_of_a_linked_board() {
    let host = "[blocks.\"sensor/Expander\"]\ntext = \"as the product has it\"\n\
                [blocks.\"sensor/Expander\".parts.\"sensor/J1\"]\n";
    let sensor = "[blocks.Expander]\ntext = \"Reads the buttons\"\n[blocks.Expander.parts.U1]\n";
    let diagram = diagram(&linked("replaces", host, sensor), Level::Sheets);
    let block = own(&diagram, "sensor/Expander").unwrap();
    assert_eq!(block.text.as_deref(), Some("as the product has it"));
    assert!(parts(block).contains(&("sensor", "J1")));
    assert!(!parts(block).contains(&("sensor", "U1")));
    has_note(
        &diagram,
        &["sensor.berc.toml: blocks.Expander", "is used in its place"],
    );
}

#[test]
fn a_part_the_host_names_leaves_the_block_of_the_linked_board() {
    let host = "[blocks.Bus.parts.U1]\n[blocks.Bus.parts.\"sensor/U1\"]\n";
    let sensor = "[blocks.Board.parts.J1]\n[blocks.Board.parts.U1]\n";
    let diagram = diagram(&linked("part", host, sensor), Level::Sheets);
    let bus = parts(own(&diagram, "Bus").unwrap());
    assert!(bus.contains(&(HOST, "U1")) && bus.contains(&("sensor", "U1")));
    let board = parts(own(&diagram, "sensor/Board").unwrap());
    assert!(board.contains(&("sensor", "J1")) && !board.contains(&("sensor", "U1")));
    has_note(&diagram, &["blocks.Board: U1 of sensor", "blocks.Bus of"]);
}

#[test]
fn a_sheet_of_a_linked_board_is_named_with_the_board() {
    let host = "[blocks.\"Sensor board\"]\nsheets = [\"sensor/\"]\n";
    let diagram = diagram(&linked("sheet", host, ""), Level::Functions);
    let block = own(&diagram, "Sensor board").unwrap();
    let names: BTreeSet<&str> = parts(block).into_iter().map(|(_, name)| name).collect();
    assert_eq!(names, ["C1", "J1", "R1", "R2", "R3", "U1"].into());
    assert!(
        parts(block).iter().all(|(board, _)| *board == "sensor"),
        "the host's root is not meant"
    );
    assert_eq!(diagram.notes, Vec::<String>::new());
}

#[test]
fn a_block_of_a_linked_board_is_hidden() {
    let sensor = "[blocks.Expander]\nhide = true\nsheets = [\"/\"]\n";
    let diagram = diagram(&linked("hidden", "", sensor), Level::Sheets);
    assert!(own(&diagram, "sensor/Expander").is_none());
    let hidden = diagram.leftovers.iter().filter(|l| {
        let why = l.reason.to_string();
        why == "in sensor/Expander, which the project file hides"
    });
    assert_eq!(hidden.count(), 6);
}

#[test]
fn what_no_longer_fits_is_told_with_its_file() {
    let host = "[blocks.A]\nsheets = [\"sensor/Gone/\", \"screen/\"]\n\
                [blocks.A.parts.U1]\nvalue = \"another one\"\n[blocks.A.parts.\"sensor/U99\"]\n[blocks.B]\n";
    let sensor = "[blocks.C]\nsheets = [\"/Gone/\", \"far/MCU/\"]\n\
                  [blocks.C.parts.U1]\nvalue = \"another one\"\n[blocks.C.parts.U98]\n[blocks.C.parts.\"far/U1\"]\n";
    let diagram = diagram(&linked("notes", host, sensor), Level::Sheets);
    for texts in [
        ["blocks.A: ", "no sheet sensor/Gone/"],
        ["blocks.A: ", "no sheet screen/"],
        ["blocks.A: U1 is now ", "not \"another one\""],
        ["blocks.A: ", "no board has a part sensor/U99"],
        ["blocks.B: ", "it names no part and no sheet"],
        ["sensor.berc.toml: blocks.C: ", "sensor has no sheet /Gone/"],
        [
            "sensor.berc.toml: blocks.C: U1 is now ",
            "not \"another one\"",
        ],
        ["sensor.berc.toml: blocks.C: ", "sensor has no part U98"],
    ] {
        has_note(&diagram, &texts);
    }
    assert_eq!(diagram.notes.len(), 8, "{:#?}", diagram.notes);
}

#[test]
fn a_sheet_goes_to_the_block_that_names_the_nearest() {
    let text = "[blocks.All]\nsheets = [\"/\"]\n[blocks.Storage]\nsheets = [\"/Memory/\"]\n";
    let diagram = diagram(&sheets("nearest", text), Level::Sheets);
    let storage = parts(own(&diagram, "Storage").unwrap());
    let names: BTreeSet<&str> = storage.into_iter().map(|(_, name)| name).collect();
    assert_eq!(names, ["R21", "R22"].into());
    let all = parts(own(&diagram, "All").unwrap());
    assert!(all.iter().any(|(_, name)| *name == "R11"));
    assert!(!all.iter().any(|(_, name)| *name == "R21"));
}

#[test]
fn a_block_with_both_connectors_of_a_link_has_no_harness_to_itself() {
    let host = "[blocks.Link.parts.J1]\n[blocks.Link.parts.\"sensor/J1\"]\n";
    let diagram = diagram(&linked("both", host, ""), Level::Functions);
    let link = parts(own(&diagram, "Link").unwrap());
    assert!(link.iter().filter(|(_, name)| *name == "J1").count() == 2);
    assert!(diagram.harnesses.iter().all(|h| h.a != h.b));
}
