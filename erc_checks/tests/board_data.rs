//! What a board file states decides which checks run on it: a placement file alone, and a board with zones that are not
//! filled

use erc_checks::{Availability, Config, Ctx, Need, RunOptions, Status, registered, run_with};
use erc_model::layout::{BoardData, Stated};
use erc_model::{BoardId, Design, DirFiles, ImportOptions, MemFiles, Source};

const PLACEMENT: &str = "Ref,Val,Package,PosX,PosY,Rot,Side
C1,100n,C_0402,10.0,-10.0,0.0,top
R1,10k,R_0402,20.0,-10.0,90.0,top
U1,Sensor,QFN-16,30.0,-10.0,0.0,bottom
";

fn placement() -> Design {
    placement_of(PLACEMENT)
}

fn placement_of(text: &str) -> Design {
    let files = MemFiles::default().with("pos.csv", text);
    let registry = erc_import::Registry::default();
    let source = Source::new("pos.csv", &files);
    registry
        .import(&source, &ImportOptions::default())
        .unwrap()
        .design
}

fn availability(design: &Design, need: Need) -> Availability {
    let config = Config::default();
    Ctx::new(design, BoardId(0), None, &config).availability(need)
}

fn why(design: &Design, need: Need) -> String {
    match availability(design, need) {
        Availability::Missing { why } => why,
        other => panic!("{need:?}: {other:?}"),
    }
}

#[test]
fn a_placement_file_alone_runs_the_checks_that_need_positions() {
    let mut options = RunOptions::default();
    options
        .config
        .set_text("LAY-2.inside", "C1, R1 in 0,-20 to 15,0")
        .unwrap();
    options
        .config
        .set_text("LAY-8.assembly", "machine")
        .unwrap();
    let checks: Vec<_> = registered()
        .into_iter()
        .filter(|c| ["LAY", "LIB"].contains(&c.meta().category))
        .collect();
    let report = run_with(&checks, &placement(), &options).unwrap();
    let ran: Vec<&str> = report
        .checks
        .iter()
        .filter(|c| matches!(c.status, Status::Ran { .. }))
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(ran, ["LAY-2", "LAY-8", "LAY-11"]);
    let found: Vec<(&str, &str)> = report
        .findings
        .iter()
        .map(|f| (f.check.as_str(), f.message.as_str()))
        .collect();
    assert!(
        found
            .iter()
            .any(|(c, m)| *c == "LAY-2" && m.starts_with("R1 outside")),
        "{found:?}"
    );
    assert!(
        found.iter().all(|(c, _)| *c != "LAY-8"),
        "a file without fiducials may leave them out: {found:?}"
    );
    assert!(
        report
            .notes
            .iter()
            .any(|n| n.message.contains("pos.csv lists no fiducials")),
        "{:?}",
        report.notes
    );
}

fn messages(check: &str, text: &str, settings: &[(&str, &str)]) -> Vec<String> {
    let mut options = RunOptions::default();
    for (key, value) in settings {
        options.config.set_text(key, value).unwrap();
    }
    let checks: Vec<_> = registered()
        .into_iter()
        .filter(|c| c.meta().id == check)
        .collect();
    let report = run_with(&checks, &placement_of(text), &options).unwrap();
    let found = report.findings.iter().map(|f| f.message.clone());
    found.collect()
}

const HEAD: &str = "Ref,Val,Package,PosX,PosY,Rot,Side\n";

// U1: 0.4 mm pitch and a fiducial of its side 30 mm away. U2: the same with one at 5 mm (right). U3: one at 14.5 mm,
// which is less than 10 mm from a pad at the worst (right). U4: 1.27 mm pitch (right).
#[test]
fn fiducials_of_a_placement_file_count_from_the_body() {
    let qfn = "QFN-56-1EP_7x7mm_P0.4mm_EP5.6x5.6mm";
    let text = format!(
        "{HEAD}FID1,,Fiducial_1mm,0,0,0,top\nU1,MCU,{qfn},30,0,0,top\nU2,MCU,{qfn},5,0,0,top\n\
         U3,MCU,{qfn},0,14.5,45,top\nU4,Driver,SOIC-8_3.9x4.9mm_P1.27mm,60,0,0,top\n"
    );
    let settings = [("LAY-8.assembly", "machine"), ("LAY-8.global", "0")];
    assert_eq!(
        messages("LAY-8", &text, &settings),
        ["U1 has a pad pitch of 0.4 mm and no fiducial within 10 mm on its side"]
    );
}

// Three fiducials and R1 on top. On the bottom a through-hole header and a part whose package tells nothing (right);
// with R2 there too, the bottom has an SMD part and no fiducial.
#[test]
fn only_smd_parts_of_a_placement_file_want_fiducials() {
    let text = format!(
        "{HEAD}FID1,,Fiducial_1mm,0,0,0,top\nFID2,,Fiducial_1mm,50,0,0,top\nFID3,,Fiducial_1mm,0,40,0,top\n\
         R1,10k,R_0402_1005Metric,10,10,0,top\nJ1,IO,PinHeader_1x04_P2.54mm_Vertical,20,10,0,bottom\n\
         U1,Module,MODULE-A,30,10,0,bottom\n"
    );
    let settings = [("LAY-8.assembly", "machine")];
    assert!(messages("LAY-8", &text, &settings).is_empty());
    let text = text + "R2,10k,R_0402_1005Metric,40,10,0,bottom\n";
    let found = messages("LAY-8", &text, &settings);
    let [message] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert!(message.contains("0 on the bottom"), "{message}");
}

// R1 to R4: 0402 parts side by side, 0.8 mm between their middles, so at most 0.3 mm between the bodies. R5 to R8: the
// same with 1 mm (right, as they can be 0.5 mm apart).
#[test]
fn small_parts_of_a_placement_file_count_from_the_body() {
    let mut text = HEAD.to_owned();
    for (i, x) in [0.0, 0.8, 1.6, 2.4, 20.0, 21.0, 22.0, 23.0]
        .iter()
        .enumerate()
    {
        text += &format!("R{},10k,R_0402_1005Metric,{x},5,90,top\n", i + 1);
    }
    let found = messages("LAY-11", &text, &[("LAY-8.assembly", "hand")]);
    let [message] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert!(message.starts_with("4 parts of 0402"), "{message}");
    assert!(message.ends_with("R1, R2, R3 and R4"), "{message}");
}

// U1: its middle 1 mm beside the area and its body 3.9 mm wide. U2: 3 mm beside it (right).
#[test]
fn a_body_reaches_into_an_area() {
    let text = format!(
        "{HEAD}U1,Driver,SOIC-8_3.9x4.9mm_P1.27mm,11,5,0,top\nU2,Driver,SOIC-8_3.9x4.9mm_P1.27mm,13,5,0,top\n"
    );
    let found = messages("LAY-2", &text, &[("LAY-2.outside", "U* in 0,0 to 10,10")]);
    let [message] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert!(message.starts_with("U1 in the area"), "{message}");
}

#[test]
fn a_kicad_board_alone_runs_the_checks_on_nets() {
    let board = r#"(kicad_pcb (version 20260206) (generator "pcbnew")
 (layers (0 "F.Cu" signal) (2 "B.Cu" signal))
 (footprint "R:R_0603" (layer "F.Cu") (at 10 10)
  (property "Reference" "R1") (property "Value" "10k")
  (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net "GND") (pintype "passive"))
  (pad "2" smd rect (at 2 0) (size 1 1) (layers "F.Cu") (net "OUT") (pintype "passive"))))"#;
    let files = MemFiles::default().with("b.kicad_pcb", board);
    let source = Source::new("b.kicad_pcb", &files);
    let read = erc_import::Registry::default().import(&source, &ImportOptions::default());
    let design = read.unwrap().design;
    for need in [Need::Graph, Need::Conduction, Need::Values, Need::Layout] {
        let found = availability(&design, need);
        assert_eq!(found, Availability::Available, "{need:?}");
    }
    for need in [Need::Drawing, Need::Schematic, Need::Libraries] {
        assert!(!why(&design, need).is_empty(), "{need:?}");
    }
}

#[test]
fn a_board_file_alone_has_no_schematic() {
    let why = why(&placement(), Need::Schematic);
    assert!(why.contains("--board FILE"), "{why}");
}

#[test]
fn what_a_file_does_not_state_is_said_with_what_gives_it() {
    let design = placement();
    assert_eq!(
        availability(&design, Need::Board(BoardData::Positions)),
        Availability::Available
    );
    let pads = why(&design, Need::Board(BoardData::Pads));
    assert!(
        pads.starts_with("pos.csv does not state the pads of the parts: import the board itself"),
        "{pads}"
    );
    assert!(why(&design, Need::CurrentFills).contains("filled zones"));
    assert!(why(&design, Need::Graph).contains("no nets"));
}

#[test]
fn every_kind_of_board_data_is_a_need() {
    for data in BoardData::ALL {
        let need = Need::Board(*data);
        assert_eq!(Need::from_slug(&need.slug()), Some(need));
        assert!(Need::FIXED.contains(&need), "{need:?}");
    }
    assert!(Stated::all().has(BoardData::Library));
}

/// A job has the silkscreen and its texts, and does not say which part a shape belongs to
#[test]
fn an_odb_job_runs_the_checks_on_silk_but_not_those_on_the_silk_of_a_part() {
    let fixtures = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../erc_import/tests/fixtures/exchange"
    );
    let files = DirFiles(fixtures.into());
    let source = Source::new("split_planes.odb.zip", &files);
    let registry = erc_import::Registry::default();
    let read = registry.import(&source, &ImportOptions::default());
    let ids = ["LAY-6", "LAY-7", "LAY-21", "LAY-23", "LIB-9"];
    let checks: Vec<_> = registered()
        .into_iter()
        .filter(|c| ids.contains(&c.meta().id))
        .collect();
    let report = run_with(&checks, &read.unwrap().design, &RunOptions::default()).unwrap();
    let ran: Vec<&str> = report
        .checks
        .iter()
        .filter(|c| matches!(c.status, Status::Ran { .. }))
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(ran, ["LAY-7", "LAY-21", "LAY-23"]);
    let found: Vec<(&str, &str)> = report
        .findings
        .iter()
        .chain(&report.candidates)
        .map(|f| (f.check.as_str(), f.message.as_str()))
        .collect();
    // As on the KiCad board, but for whose silk it is. The lines of the text `X1` are on a pad of X5, and its middle,
    // which is all that the KiCad board tells, is not.
    assert_eq!(
        found,
        [
            (
                "LAY-21",
                "the board's texts on silk, copper and mask have no revision and no date code"
            ),
            (
                "LAY-23",
                "designators nearer to another part than to their own: J2 (beside J1) and X1 (beside X5)"
            ),
            (
                "LAY-23",
                "silk on pads of J5 and X5: the fab clips it there, or it is printed where solder goes"
            ),
        ]
    );
    assert_eq!(report.findings.len(), 1, "the silk is a candidate");
}

/// The row of `docs/importers.md` for a check, from what it needs
fn importers_row(check: &erc_checks::CheckMeta) -> String {
    let id = check.id;
    let has = |need: Need| check.needs.contains(&need);
    let data: Vec<BoardData> = check
        .needs
        .iter()
        .filter_map(|n| match n {
            Need::Board(data) => Some(*data),
            _ => None,
        })
        .collect();
    let lacking = |kinds: &[(BoardData, &'static str)]| -> Vec<&'static str> {
        let needed = kinds.iter().filter(|(d, _)| data.contains(d));
        needed.map(|(_, what)| *what).collect()
    };
    let not_exchanged = lacking(&[
        (BoardData::Zones, "zone settings"),
        (BoardData::Library, "library data"),
    ]);
    let not_in_odb = lacking(&[
        (BoardData::Fab, "fabrication drawing"),
        (BoardData::Courtyard, "courtyards"),
        (BoardData::PartSilk, "silkscreen of each part"),
    ]);
    let positions_do = [
        Need::Layout,
        Need::PartClasses,
        Need::Values,
        Need::Board(BoardData::Positions),
    ];
    let of_the_sheet = [
        Need::Schematic,
        Need::Drawing,
        Need::Geometry,
        Need::Variant,
        Need::Libraries,
    ];
    let setting = |n: &Need| matches!(n, Need::Project(_));
    let placement = if data.iter().any(|d| *d != BoardData::Positions) || has(Need::CurrentFills) {
        "no"
    } else if check
        .needs
        .iter()
        .all(|n| positions_do.contains(n) || setting(n))
    {
        "yes"
    } else {
        "with the schematic"
    };
    let exchange = |can_state: bool| {
        if !can_state {
            "no"
        } else if of_the_sheet.iter().any(|n| has(*n)) {
            "with the schematic"
        } else {
            "yes"
        }
    };
    let ipc2581 = exchange(not_exchanged.is_empty());
    let odb = exchange(not_exchanged.is_empty() && not_in_odb.is_empty());
    let lacks = not_exchanged.into_iter().chain(not_in_odb);
    let mut besides: Vec<String> = lacks.map(str::to_owned).collect();
    if has(Need::Libraries) {
        besides.push("KiCad libraries".to_owned());
    }
    if has(Need::Drawing) || has(Need::Geometry) {
        besides.push("the drawing of the sheet".to_owned());
    }
    besides.extend(check.needs.iter().filter_map(|n| match n {
        Need::Project(key) => Some(format!("`{key}`")),
        _ => None,
    }));
    let (category, file) = (check.category.to_lowercase(), id.to_lowercase());
    format!(
        "| [`{id}`](checks/{category}/{file}.md) | {placement} | {ipc2581} | {odb} | {} |",
        besides.join(", ")
    )
}

#[test]
fn the_docs_say_which_checks_run_on_which_file() {
    let docs = include_str!("../../docs/importers.md");
    let wrong: Vec<String> = registered()
        .iter()
        .map(|c| c.meta())
        .filter(|m| ["LAY", "LIB", "TEST"].contains(&m.category))
        .map(importers_row)
        .filter(|row| !docs.lines().any(|l| l == row))
        .collect();
    assert!(
        wrong.is_empty(),
        "docs/importers.md needs these rows:\n{}",
        wrong.join("\n")
    );
}
