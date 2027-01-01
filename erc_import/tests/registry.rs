//! The registry picks the importer by the main file's name and contents, KiCad's among them

use erc_import::Registry;
use erc_model::{Confidence, DirFiles, ImportError, ImportOptions, MemFiles, Source};
use std::path::Path;

mod common;

#[test]
fn picks_by_contents_and_name() {
    let reg = Registry::default();
    let names: Vec<&str> = reg.importers().map(|i| i.name()).collect();
    assert_eq!(
        names,
        [
            "kicad-board",
            "kicad",
            "kicad-netlist",
            "altium",
            "orcad",
            "pnp",
            "pdf",
            "ipc2581",
            "odb"
        ]
    );

    let kicad_net = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../erc_kicad/tests/fixtures/netlist/netlist_kicad.net"),
    )
    .unwrap();
    let files = MemFiles::default()
        .with("board.net", kicad_net)
        .with("wires.NET", common::fixture("netlist_altium_wirelist.net"))
        .with("odd.edf", "not EDIF at all")
        .with("bom.csv", "Item,Qty\n1,2\n")
        .with("notes.txt", "hello");
    let pick = |main: &str| {
        reg.pick(&Source::new(main, &files))
            .map(|(i, c)| (i.name(), c))
    };
    assert_eq!(pick("board.net"), Some(("kicad-netlist", Confidence::Yes)));
    assert_eq!(
        pick("wires.NET"),
        Some(("altium", Confidence::Yes)),
        "contents over the extension"
    );
    assert_eq!(pick("odd.edf"), Some(("altium", Confidence::Maybe)));
    assert_eq!(pick("bom.csv"), Some(("pnp", Confidence::Maybe)));
    assert_eq!(pick("notes.txt"), None);
    assert_eq!(pick("missing.kicad_sch"), None);
    assert!(matches!(
        reg.import(&Source::new("notes.txt", &files), &ImportOptions::default()),
        Err(ImportError::Unsupported(_))
    ));
}

#[test]
fn scan_a_directory() {
    let reg = Registry::default();
    let dir = DirFiles(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"));
    let found: Vec<(String, &str)> = reg
        .scan(&dir)
        .into_iter()
        .filter(|c| c.confidence == Confidence::Yes)
        .map(|c| (c.main, c.importer))
        .collect();
    assert_eq!(found.len(), 12, "{found:#?}");
    assert!(found.contains(&("smart_pdf.pdf".into(), "pdf")));
    assert!(found.contains(&("smart_pdf_owner_only.pdf".into(), "pdf")));
    assert!(
        !found.contains(&("smart_pdf_user_password.pdf".into(), "pdf")),
        "a file it cannot open is no more than a Maybe"
    );
    assert!(found.contains(&("netlist_orcad_pstchip.dat".into(), "orcad")));
    assert!(found.contains(&("pnp_allegro.csv".into(), "pnp")));
    // EDIF found beside the WireList in a real directory
    let imported = reg
        .import(
            &Source::new("netlist_altium_wirelist.net", &dir),
            &ImportOptions::default(),
        )
        .unwrap();
    assert_eq!(imported.design.boards[0].source.files.len(), 2);
}

#[test]
fn board_files_of_any_tool_are_recognised() {
    let reg = Registry::default();
    let wanted = [
        ("board.xml", "ipc2581"),
        ("board_xml.zip", "ipc2581"),
        ("job.zip", "odb"),
        ("job.tgz", "odb"),
    ];
    for ((main, bytes), (name, importer)) in common::board_files().into_iter().zip(wanted) {
        assert_eq!(main, name);
        let files = MemFiles::default().with(main, bytes);
        let src = Source::new(main, &files);
        let (picked, confidence) = reg.pick(&src).unwrap();
        assert_eq!((picked.name(), confidence), (importer, Confidence::Yes));
        let read = reg.import(&src, &ImportOptions::default());
        if importer == "ipc2581" {
            let design = read.unwrap().design;
            let layout = design.boards[0].layout.as_ref().unwrap();
            assert_eq!(
                (layout.vias.len(), layout.footprints.len()),
                (1, 1),
                "{main}"
            );
        } else {
            // Its matrix has a step and nothing else
            let error = read.unwrap_err().to_string();
            assert!(
                error.contains(main) && error.contains("the matrix lists no layers"),
                "{error}"
            );
        }
    }
}

/// Gerber files and drawings come in archives too, and other tools write XML
#[test]
fn other_archives_and_documents_are_no_boards() {
    let reg = Registry::default();
    let files = MemFiles::default()
        .with("gerbers.zip", common::zipped(&[("top.gbr", b"G04*")]))
        .with("bom.xml", "<?xml version=\"1.0\"?><bom/>")
        .with("cut.zip", "PK\u{3}\u{4}")
        .with("plain.zip", "no archive");
    assert_eq!(reg.scan(&files), []);
}
