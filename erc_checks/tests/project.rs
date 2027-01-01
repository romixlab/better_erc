//! The library entry `berc check` stands on: open a path, run, compare with a baseline, decide the verdict

use erc_checks::{
    BaselineState, CheckError, CheckOptions, Exit, Format, Need, Project, Severity, read_baseline,
};
use std::path::Path;

/// The I2C checks only: the counts below are about the verdict and the baseline, not about what other checks find
fn i2c() -> CheckOptions {
    CheckOptions {
        run: erc_checks::RunOptions {
            only: vec!["I2C".into()],
            ..Default::default()
        },
        ..CheckOptions::default()
    }
}

fn sources() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../test_schematics/sources"
    ))
}

#[test]
fn open_check_and_verdict() {
    let p = Project::open(&sources().join("i2c-1_no_pull_ups.kicad_sch")).unwrap();
    assert_eq!(
        (p.main.as_str(), p.importer),
        ("i2c-1_no_pull_ups.kicad_sch", "kicad")
    );
    let run = p.check(&i2c()).unwrap();
    assert_eq!(run.report.findings.len(), 3);
    assert_eq!(run.verdict.exit, Exit::Findings);
    assert_eq!((run.verdict.failing, run.verdict.exit.code()), (3, 1));

    let required = p
        .check(&CheckOptions {
            require: vec![Need::Layout, Need::Graph],
            ..i2c()
        })
        .unwrap();
    assert_eq!(required.verdict.exit, Exit::Unavailable);
    assert_eq!(required.verdict.unavailable.len(), 1);
    assert_eq!(required.verdict.unavailable[0].need, "layout");

    // Against itself: nothing new, nothing fails, nothing fixed
    let again = p
        .check(&CheckOptions {
            baseline: Some(run.report.clone()),
            ..i2c()
        })
        .unwrap();
    assert_eq!(again.verdict.exit, Exit::Clean);
    let d = again.report.baseline.as_ref().unwrap();
    assert_eq!((d.new, d.unchanged, d.fixed.len()), (0, 3, 0));
    assert!(
        again
            .render(Format::Json, erc_checks::Render::default())
            .contains("\"baseline\": \"unchanged\"")
    );
}

#[test]
fn compare_counts_repeated_fingerprints() {
    let p = Project::open(&sources().join("i2c-1_no_pull_ups.kicad_sch")).unwrap();
    let run = p.check(&i2c()).unwrap();
    // The baseline has the first finding twice and lacks the last one
    let mut baseline = run.report.clone();
    let first = baseline.findings[0].clone();
    let last = baseline.findings.pop().unwrap();
    baseline.findings.push(first.clone());
    let mut report = run.report.clone();
    report.compare(&baseline);
    let states: Vec<_> = report
        .findings
        .iter()
        .map(|f| f.baseline.unwrap())
        .collect();
    assert_eq!(
        states,
        [
            BaselineState::Unchanged,
            BaselineState::Unchanged,
            BaselineState::New
        ]
    );
    let d = report.baseline.unwrap();
    assert_eq!((d.new, d.unchanged), (1, 2));
    assert_eq!(d.fixed, vec![first]);
    assert_ne!(d.fixed[0].fingerprint, last.fingerprint);
}

#[test]
fn fail_on_and_errors() {
    let p = Project::open(&sources().join("i2c-10_non_equal_pull_ups.kicad_sch")).unwrap();
    let only = |fail_on| CheckOptions {
        run: erc_checks::RunOptions {
            only: vec!["I2C-10".into()],
            ..Default::default()
        },
        fail_on,
        ..CheckOptions::default()
    };
    assert_eq!(
        p.check(&only(Severity::Error)).unwrap().verdict.exit,
        Exit::Clean
    );
    assert_eq!(
        p.check(&only(Severity::Warning)).unwrap().verdict.exit,
        Exit::Findings
    );
    assert!(matches!(
        Project::open(Path::new("/nonexistent")),
        Err(CheckError::NotFound(_))
    ));
    assert!(matches!(
        read_baseline(Path::new("/nonexistent.json")),
        Err(CheckError::Baseline { .. })
    ));
    assert_eq!(CheckError::EXIT_CODE, 2);
}

#[test]
fn sarif_uri_base() {
    use erc_checks::project::uri_base;
    assert_eq!(uri_base(Path::new(".")), "");
    assert_eq!(uri_base(Path::new("hw/my board")), "hw/my%20board/");
    assert_eq!(uri_base(Path::new("./hw/b/")), "hw/b/");
    let cwd = std::env::current_dir().unwrap();
    assert_eq!(uri_base(&cwd.join("x")), "x/");
    assert_eq!(
        uri_base(Path::new("/elsewhere/b c")),
        "file:///elsewhere/b%20c/"
    );
}

/// The app's file pickers: an Altium EDIF and its WireList from two directories make one design
#[test]
fn open_files_from_two_directories() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../erc_import/tests/fixtures");
    let elsewhere = Path::new(env!("CARGO_TARGET_TMPDIR")).join("open_files");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let wirelist = elsewhere.join("netlist_altium_wirelist.net");
    std::fs::copy(fixtures.join("netlist_altium_wirelist.net"), &wirelist).unwrap();
    let edif = elsewhere.join("edif/netlist_altium_edif.edf");
    std::fs::create_dir_all(edif.parent().unwrap()).unwrap();
    std::fs::copy(fixtures.join("netlist_altium_edif.edf"), &edif).unwrap();
    let alone = Project::open(&edif).unwrap();
    let listing = std::sync::Arc::new(Listing::default());
    let opts = erc_checks::OpenOptions {
        boards: Some(listing.clone()),
        ..Default::default()
    };
    let mut stages = Vec::new();
    let both = Project::open_files(&edif, &[wirelist], &opts, &mut |s| stages.push(s)).unwrap();
    let main = "netlist_altium_edif.edf".to_owned();
    assert_eq!(
        *listing.0.lock().unwrap(),
        std::slice::from_ref(&main),
        "the source gives the import"
    );
    assert_eq!(stages, [erc_checks::Stage::Importing(main)]);
    assert_eq!(both.importer, "altium");
    assert_eq!(both.main, "netlist_altium_edif.edf");
    let footprint = |p: &Project| {
        let b = &p.imported.design.boards[0];
        b.part(b.part_by_designator("J2").unwrap())
            .field("Footprint")
            .map(String::from)
    };
    assert_eq!(
        footprint(&both).as_deref(),
        Some("HEADER-2.54-2x3-VSMT"),
        "from the WireList"
    );
    let run = both.check(&CheckOptions::default()).unwrap();
    assert_eq!(run.importer, "altium");
    assert_eq!(footprint(&alone), None, "no WireList beside the EDIF");
    let missing = [elsewhere.join("nothing.net")];
    let missing = Project::open_files(&edif, &missing, &opts, &mut |_| {});
    assert!(matches!(missing, Err(CheckError::NotFound(_))));
}

/// Imports as asked and writes down what
#[derive(Debug, Default)]
struct Listing(std::sync::Mutex<Vec<String>>);

impl erc_checks::BoardSource for Listing {
    fn import(
        &self,
        request: &erc_checks::ImportRequest,
    ) -> Result<std::sync::Arc<erc_model::Imported>, erc_model::ImportError> {
        let mut asked = self.0.lock().unwrap();
        asked.push(request.main.to_owned());
        request.run().map(std::sync::Arc::new)
    }
}

#[test]
fn a_board_source_gives_every_import() {
    let dir = sources().join("i2c-1_pull_ups_on_linked_board");
    let listing = std::sync::Arc::new(Listing::default());
    let opts = erc_checks::OpenOptions {
        boards: Some(listing.clone()),
        ..Default::default()
    };
    let given = Project::open_with(&dir, &opts, &mut |_| {}).unwrap();
    let mut asked = listing.0.lock().unwrap().clone();
    asked.sort();
    assert_eq!(
        asked,
        [
            "i2c-1_pull_ups_on_linked_board.kicad_sch",
            "sensor.kicad_sch"
        ]
    );

    // Without a source the open imports the same design and linked board
    let own = Project::open(&dir).unwrap();
    assert!(own.imported.design == given.imported.design);
    assert_eq!(own.imported.notes, given.imported.notes);
    let linked = |p: &Project| p.file.as_ref().unwrap().config.linked.clone();
    assert!(linked(&own)["sensor"].board.is_some());
    assert!(linked(&own) == linked(&given));
}

#[test]
fn a_design_opens_from_the_files_beside_it() {
    let dir = std::env::temp_dir().join(format!("berc-design-of-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let design = dir.join("board.kicad_sch");
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../test_schematics/sources/rail-1_unpowered_pins.kicad_sch");
    std::fs::copy(from, &design).unwrap();
    for name in ["board.berc.toml", "board.kicad_prl", "berc.toml"] {
        let settings = dir.join(name);
        std::fs::write(&settings, "").unwrap();
        let project = erc_checks::project::Project::open(&settings);
        let project = project.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(project.main, "board.kicad_sch", "{name}");
        std::fs::remove_file(settings).unwrap();
    }
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "none").unwrap();
    let error = erc_checks::project::Project::open(&notes).err().unwrap();
    assert!(error.to_string().contains(".kicad_pro"), "{error}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_check_gives_the_analyses_of_its_run() {
    let project = Project::open(&sources().join("i2c-1_pull_ups_on_linked_board")).unwrap();
    let (run, (boards, joined)) = project
        .check_with(&i2c(), |analysed| {
            let boards = analysed.boards.iter().map(|cx| cx.board().name.clone());
            let (map, cx) = analysed.system.as_ref().unwrap();
            let nets = (0..cx.board().nets.len()).map(erc_model::NetId::from_index);
            // +3V3, ground and the bus run over both boards
            let joined = nets.filter(|n| map.members(*n).len() > 1).count();
            (boards.collect::<Vec<_>>(), joined)
        })
        .unwrap();
    assert_eq!(boards, ["i2c-1_pull_ups_on_linked_board", "sensor"]);
    assert_eq!(joined, 4);
    let checked: Vec<&str> = run
        .report
        .summary
        .boards
        .iter()
        .map(|b| b.name.as_str())
        .collect();
    assert_eq!(checked, boards);

    // Without a run: the same boards, whatever keeps the checks from starting
    let mut unknown = i2c();
    unknown.run.variant = Some("none".to_owned());
    assert!(project.check_with(&unknown, |_| ()).is_err());
    let design = &project.imported.design;
    let count = erc_checks::engine::analyse(design, &unknown.run, |a| a.boards.len());
    assert_eq!(count, 1, "the link is a setting of the project file");
}

/// A directory with a netlist and the board files exported from the same design opens as the netlist
#[test]
fn an_exported_board_file_is_not_the_design_of_a_directory() {
    use erc_checks::project::pick_main;
    use erc_import::Registry;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exported_board_file");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let xml = r#"<?xml version="1.0"?><IPC-2581 revision="C"/>"#;
    std::fs::write(dir.join("board.xml"), xml).unwrap();
    let registry = Registry::default();
    assert_eq!(pick_main(&registry, &dir).unwrap(), "board.xml");
    // A file without a board in it is named with what is missing
    let refused = Project::open(&dir).err().unwrap().to_string();
    assert!(
        refused.contains("board.xml") && refused.contains("IPC-2581 without a board"),
        "{refused}"
    );
    let sheet = sources().join("i2c-1_no_pull_ups.kicad_sch");
    std::fs::copy(sheet, dir.join("design.kicad_sch")).unwrap();
    assert_eq!(pick_main(&registry, &dir).unwrap(), "design.kicad_sch");
}

/// A netlist of one tool with the placement file of another one, from another directory
#[test]
fn a_netlist_takes_its_board_from_a_file() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../erc_import/tests/fixtures");
    let netlist = fixtures.join("netlist_altium_edif.edf");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("board_of_a_netlist");
    std::fs::create_dir_all(&dir).unwrap();
    let placed = dir.join("placed.csv");
    let head = "Designator,Comment,Layer,Footprint,Center-X(mm),Center-Y(mm),Rotation\n";
    std::fs::write(&placed, format!("{head}J2,IO,TopLayer,HEADER,10,20,90\n")).unwrap();
    let open = |board: &Path| {
        let opts = erc_checks::OpenOptions {
            board_file: Some(board.to_path_buf()),
            ..Default::default()
        };
        Project::open_with(&netlist, &opts, &mut |_| {})
    };
    let project = open(&placed).unwrap();
    assert_eq!(project.importer, "altium");
    let board = &project.imported.design.boards[0];
    let layout = board.layout.as_ref().unwrap();
    assert_eq!(layout.footprints[0].part, board.part_by_designator("J2"));
    assert!(board.source.files.contains(&"placed.csv".to_owned()));
    let run = project
        .check(&CheckOptions {
            require: vec![Need::Graph, Need::Layout, Need::Schematic],
            ..i2c()
        })
        .unwrap();
    assert_eq!(run.verdict.unavailable, []);

    let refused = |board: &Path| open(board).err().unwrap().to_string();
    let other = dir.join("other.csv");
    std::fs::write(&other, format!("{head}ZZ99,IO,TopLayer,HEADER,10,20,90\n")).unwrap();
    assert!(
        refused(&other).contains("another design"),
        "{}",
        refused(&other)
    );
    assert!(
        refused(&netlist).contains("no board in it"),
        "{}",
        refused(&netlist)
    );
    assert!(matches!(
        open(&dir.join("nothing.csv")),
        Err(CheckError::NotFound(_))
    ));
}

/// A board file in place of the project's own: the nets that the schematic does not have are a note
#[test]
fn another_board_file_takes_the_place_of_the_own_one() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("another_board_file");
    std::fs::create_dir_all(&dir).unwrap();
    let text =
        std::fs::read_to_string(sources().join("lay-1_board_out_of_step.kicad_pcb")).unwrap();
    let revised = dir.join("revised.kicad_pcb");
    std::fs::write(&revised, text.replace("\"/GND\"", "\"/GROUND\"")).unwrap();
    let opts = erc_checks::OpenOptions {
        board_file: Some(revised),
        ..Default::default()
    };
    let main = sources().join("lay-1_board_out_of_step.kicad_sch");
    let project = Project::open_with(&main, &opts, &mut |_| {}).unwrap();
    let board = &project.imported.design.boards[0];
    assert_eq!(board.layout.as_ref().unwrap().file, "revised.kicad_pcb");
    let files = &board.source.files;
    assert!(
        !files.contains(&"lay-1_board_out_of_step.kicad_pcb".to_owned()),
        "{files:?}"
    );
    let notes = &project.imported.notes;
    assert!(
        notes
            .iter()
            .any(|n| n.file == "revised.kicad_pcb" && n.message.contains("/GROUND")),
        "{notes:?}"
    );
}
