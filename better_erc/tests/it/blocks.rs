//! The block diagram (VIEW-9, VIEW-61, VIEW-62): every part once, ids that stay, harnesses, linked boards.

use crate::workspace::{HOST, fixture, loaded, unwatched};
use better_erc::blocks::Blocks;
use better_erc::workspace::query::{BlockDiagram, BlockId, BlockOptions, HarnessKind, Level};
use better_erc::workspace::{OpenSpec, Scope};
use std::collections::BTreeSet;
use std::path::Path;

const SHEETS: &str = "wire-16_bus_members";

fn at(level: Level) -> BlockOptions {
    BlockOptions {
        level,
        ..BlockOptions::default()
    }
}

fn diagram(name: &str, options: &BlockOptions) -> BlockDiagram {
    let blocks = Blocks::open(&fixture(name), None).unwrap();
    blocks.report(options).diagram
}

fn titles(diagram: &BlockDiagram) -> Vec<&str> {
    diagram.blocks.iter().map(|b| b.title.as_str()).collect()
}

/// The parts of every closed block and the leftovers: each part of the boards once
fn parts(diagram: &BlockDiagram) -> Vec<&str> {
    let closed = diagram.blocks.iter().filter(|b| !b.is_open);
    let taken = closed.flat_map(|b| b.parts.iter().map(|p| p.name.as_str()));
    let left = diagram.leftovers.iter().map(|l| l.part.name.as_str());
    let mut all: Vec<&str> = taken.chain(left).collect();
    all.sort_unstable();
    all
}

#[test]
fn every_level_has_each_part_once() {
    let sheets = diagram(SHEETS, &at(Level::Sheets));
    for title in ["MCU", "Memory", "Latch", "Sensor"] {
        assert!(titles(&sheets).contains(&title), "{:?}", titles(&sheets));
    }
    for level in Level::ALL {
        let diagram = diagram(SHEETS, &at(level));
        assert_eq!(parts(&diagram), parts(&sheets), "{level:?}");
        let ids: BTreeSet<_> = diagram.blocks.iter().map(|b| &b.id).collect();
        assert_eq!(ids.len(), diagram.blocks.len(), "{level:?}: an id twice");
        for harness in &diagram.harnesses {
            for end in [&harness.a, &harness.b] {
                assert!(!diagram.block(end).unwrap().is_open);
            }
        }
    }
}

#[test]
fn two_runs_give_the_same_diagram() {
    for level in Level::ALL {
        assert_eq!(diagram(SHEETS, &at(level)), diagram(SHEETS, &at(level)));
    }
}

#[test]
fn an_opened_block_holds_its_parts_and_its_harnesses_move_inside() {
    let closed = diagram(SHEETS, &at(Level::Sheets));
    let mcu = closed.blocks.iter().find(|b| b.title == "MCU").unwrap();
    assert!(mcu.can_open && !mcu.is_open);
    let mut options = at(Level::Sheets);
    options.open.insert(mcu.id.clone());
    let opened = diagram(SHEETS, &options);
    assert!(opened.block(&mcu.id).unwrap().is_open);
    let inside = opened
        .blocks
        .iter()
        .any(|b| b.parent.as_ref() == Some(&mcu.id));
    assert!(inside);
    let ends = |id: &BlockId| opened.harnesses.iter().any(|h| h.a == *id || h.b == *id);
    assert!(!ends(&mcu.id));
    assert_eq!(parts(&opened), parts(&closed));
}

#[test]
fn a_bus_runs_from_its_controller() {
    let diagram = diagram("i2c-11_sensors_on_second_sheet", &at(Level::Parts));
    let buses = diagram
        .harnesses
        .iter()
        .filter(|h| h.kind == HarnessKind::I2c);
    let title = |id| diagram.block(id).unwrap().title.as_str();
    let ends: Vec<[&str; 2]> = buses.map(|h| [title(&h.a), title(&h.b)]).collect();
    assert!(ends.len() > 3, "{ends:?}");
    for pair in ends {
        assert!(pair.contains(&"U2 MCU_IO12"), "{pair:?}");
    }
}

#[test]
fn a_linked_board_hangs_on_a_connector_pair() {
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(fixture(HOST)));
    loaded(&workspace, &name);
    let diagrams = workspace
        .select(&Scope::Workspace)
        .blocks(&at(Level::Sheets));
    let [diagram] = diagrams.as_slice() else {
        panic!("one project, one diagram");
    };
    assert_eq!(diagram.boards.len(), 2);
    let is_link = |h: &&better_erc::workspace::query::Harness| h.kind == HarnessKind::Link;
    let link = diagram.harnesses.iter().find(is_link).unwrap();
    let board = |id| &diagram.block(id).unwrap().board;
    assert_ne!(board(&link.a), board(&link.b));
    assert!(
        link.lines
            .iter()
            .all(|l| l.far.is_some() && !l.a.is_empty() && !l.b.is_empty())
    );
}

fn named(test: &str, table: &str) -> BlockDiagram {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("blocks-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(fixture(SHEETS).parent().unwrap()).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            std::fs::copy(entry.path(), dir.join(entry.file_name())).unwrap();
        }
    }
    let main = dir.join(format!("{SHEETS}.kicad_sch"));
    std::fs::write(main.with_extension("berc.toml"), table).unwrap();
    let blocks = Blocks::open(&main, None).unwrap();
    blocks.report(&at(Level::Sheets)).diagram
}

#[test]
fn a_block_of_the_project_file_takes_its_sheets_and_a_hidden_one_goes() {
    let table = "[blocks.Storage]\nkind = \"memory\"\ntext = \"Keeps the log\"\nsheets = [\"/Memory/\"]\n\n\
                 [blocks.Bus]\nsheets = [\"/Latch/\"]\nhide = true\n";
    let diagram = named("own", table);
    let own = diagram
        .blocks
        .iter()
        .find(|b| b.title == "Storage")
        .unwrap();
    assert_eq!(own.own_name.as_deref(), Some("Storage"));
    assert_eq!(own.text.as_deref(), Some("Keeps the log"));
    assert!(!own.parts.is_empty());
    assert!(!titles(&diagram).contains(&"Memory"));
    assert!(!titles(&diagram).contains(&"Bus"));
    let hidden = diagram
        .leftovers
        .iter()
        .filter(|l| l.reason.to_string().contains("Bus"));
    assert!(hidden.count() > 0);
    assert_eq!(diagram.notes, Vec::<String>::new());
}

#[test]
fn a_part_that_is_another_one_now_is_told() {
    let table = "[blocks.Main.parts.U1]\nvalue = \"not this one\"\n";
    let notes = named("changed", table).notes;
    assert!(notes.iter().any(|n| n.contains("U1")), "{notes:?}");
}
