//! An ODB++ job of KiCad against the board it was exported from, beyond what `exchange.rs` compares for every format:
//! pads, masks, parts, and what each of the two files states. Then the same job as a directory, as tools other than
//! KiCad leave it.

use erc_import::{Registry, archive};
use erc_model::layout::{BoardData, LayerKind, Layout, Stated};
use erc_model::{Confidence, DirFiles, ImportOptions, Imported, MemFiles, Source, dump};
use std::collections::BTreeSet;
use std::path::Path;

mod common;

const JOB: &str = "exchange/split_planes.odb.zip";

fn import(files: &dyn erc_model::Files, main: &str) -> Imported {
    let source = Source::new(main, files);
    let imported = Registry::default().import(&source, &ImportOptions::default());
    imported.unwrap_or_else(|e| panic!("{main}: {e}"))
}

fn job() -> Imported {
    let files = MemFiles::default().with("job.zip", common::fixture(JOB));
    import(&files, "job.zip")
}

fn kicad() -> Imported {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    import(&DirFiles(dir), "lay-26_split_planes.kicad_sch")
}

fn layout(imported: &Imported) -> &Layout {
    let board = imported.design.boards.first().expect("one board");
    board.layout.as_ref().expect("a layout")
}

/// Everything of the parts, pads and vias that both files can hold, a line for each
fn parts(layout: &Layout) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for f in &layout.footprints {
        // A job has the name of the package without its library
        let library = f.lib_id.rsplit(':').next().unwrap_or_default();
        let (of, turn) = (&f.reference, f.rotation);
        out.insert(format!(
            "{of}: {library}, {}, {:?} at {:?} turned {turn}",
            f.value, f.side, f.at
        ));
        for pad in layout.pads_of(f) {
            let name = format!("{of}.{}", pad.number);
            let (shape, size, turn) = (&pad.shape, pad.size, pad.rotation);
            out.insert(format!(
                "{name}: {} {shape} {size:?} turned {turn}",
                pad.kind
            ));
            let net = pad.net_name.as_deref();
            let net = net.filter(|n| !n.starts_with("unconnected-("));
            out.insert(format!("{name}: net {net:?}"));
            let layers = layout.layers.iter().map(|l| &l.layer);
            for layer in layers.filter(|l| pad.on(l.role)) {
                out.insert(format!("{name}: on {}", layer.role.dumped()));
            }
        }
    }
    for via in &layout.vias {
        let ends: Vec<String> = via.layers.iter().map(|l| l.role.dumped()).collect();
        out.insert(format!("via at {:?}: {} {ends:?}", via.at, via.kind));
    }
    out
}

/// The list of what is not the same. It is empty: the job leaves out the library of a footprint, and the net that
/// KiCad makes up for a pin on none.
#[test]
fn parts_pads_and_vias_are_those_of_the_board() {
    let (board, job) = (kicad(), job());
    let (board, job) = (parts(layout(&board)), parts(layout(&job)));
    assert!(board.len() > 100, "{}", board.len());
    let missing: Vec<&String> = board.difference(&job).collect();
    let extra: Vec<&String> = job.difference(&board).collect();
    assert_eq!((missing, extra), (Vec::new(), Vec::new()));
}

/// What a board file states and its job does not: a check that needs it says "not run"
#[test]
fn what_the_job_states() {
    let job = job();
    let wanted = Stated::of(&[
        BoardData::Positions,
        BoardData::Pads,
        BoardData::Nets,
        BoardData::Copper,
        BoardData::Fills,
        BoardData::Mask,
        BoardData::Paste,
        BoardData::Outline,
        BoardData::Stackup,
        BoardData::Drills,
        BoardData::Texts,
        BoardData::Silk,
    ]);
    assert_eq!(layout(&job).states.to_string(), wanted.to_string());
    assert_eq!(layout(&job).outline().count(), 4);
}

/// The texts of the silkscreen, with the part each belongs to, as KiCad has them: where they are differs, as KiCad
/// states the anchor and a job only the lines
#[test]
fn the_silkscreen_has_its_texts() {
    let texts = |imported: &Imported| -> Vec<String> {
        let layout = layout(imported);
        let own = layout.footprints.iter().flat_map(|f| {
            let own = f.texts.iter();
            own.map(|t| (f.reference.as_str(), t))
        });
        let all = own.chain(layout.texts.iter().map(|t| ("", t)));
        let on_silk = all.filter(|(_, t)| !t.hidden && t.layer.kind() == LayerKind::Silk);
        let mut out: Vec<String> = on_silk
            .map(|(of, t)| {
                let text = t.text.replace("${REFERENCE}", of).to_uppercase();
                format!("{of}: {text}")
            })
            .collect();
        out.sort();
        out
    };
    let (board, job) = (texts(&kicad()), texts(&job()));
    assert!(board.len() >= 15, "{board:?}");
    assert_eq!(job, board);
}

#[test]
fn a_dump_of_the_job_reads_back() {
    let written = dump::write(&job().design);
    let back = dump::read(&written).unwrap();
    assert_eq!(dump::write(&back), written);
}

/// The layout without the name of its file
fn unnamed(imported: &Imported) -> Layout {
    Layout {
        file: String::new(),
        ..layout(imported).clone()
    }
}

/// A job in a directory is found by the directory itself and by its matrix
#[test]
fn a_job_in_a_directory() {
    let packed = common::fixture(JOB);
    let files = archive::unpack("job.zip", &packed).unwrap();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("odb_job");
    for (path, bytes) in &files.0 {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let wanted = unnamed(&job());
    let top = DirFiles(dir.clone());
    let found = Registry::default().scan(&top);
    let found: Vec<_> = found
        .iter()
        .map(|c| (c.main.as_str(), c.importer, c.confidence, c.is_board_only))
        .collect();
    assert_eq!(found, [("matrix/matrix", "odb", Confidence::Yes, true)]);
    assert_eq!(unnamed(&import(&top, "matrix/matrix")), wanted);
    assert_eq!(
        unnamed(&import(&DirFiles(dir.join("matrix")), "matrix")),
        wanted
    );
}

/// Most tools pack the directory of the job, not what is in it
#[test]
fn a_job_below_a_directory_of_its_archive() {
    let packed = common::fixture(JOB);
    let files = archive::unpack("job.zip", &packed).unwrap();
    let named: Vec<(String, Vec<u8>)> = files
        .0
        .into_iter()
        .map(|(path, bytes)| (format!("Job_1/{path}"), bytes))
        .collect();
    let members: Vec<(&str, &[u8])> = named
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect();
    let files = MemFiles::default().with("job.zip", common::zipped(&members));
    assert_eq!(unnamed(&import(&files, "job.zip")), unnamed(&job()));
}
