//! What a board file states decides which checks run on it: a placement file alone, and a board with zones that are not
//! filled

use erc_checks::{Availability, Config, Ctx, Need, RunOptions, Status, registered, run_with};
use erc_model::layout::{BoardData, Stated};
use erc_model::{BoardId, Design, ImportOptions, MemFiles, Source};

const PLACEMENT: &str = "Ref,Val,Package,PosX,PosY,Rot,Side
C1,100n,C_0402,10.0,-10.0,0.0,top
R1,10k,R_0402,20.0,-10.0,90.0,top
U1,Sensor,QFN-16,30.0,-10.0,0.0,bottom
";

fn placement() -> Design {
    let files = MemFiles::default().with("pos.csv", PLACEMENT);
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
    assert_eq!(ran, ["LAY-2", "LAY-8"]);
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
        found
            .iter()
            .any(|(c, m)| *c == "LAY-8" && m.contains("0 on the top and 0 on the bottom")),
        "{found:?}"
    );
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
