//! What the host's report shows of a linked board, what waives it, and whose settings hold (CFG-14)

use super::*;
use crate::internals::PartSettings;
use crate::link::LinkedProject;
use crate::meta::registered;
use crate::project::{Exit, verdict};
use crate::project_file::ProjectFile;
use crate::project_file::nets::toml_key;
use crate::project_file::waiver::{self, Waiver};
use crate::testing::{design, with_project};
use crate::{BaselineState, Render, Report, Severity, run_with};
use erc_model::{Provenance, Time};
use erc_parts::PartsLock;
use std::sync::Arc;

/// The host's J5 stands for `sensor-board`, whose +3V3 joins the host's /3V3_SENSOR
const MODULE: &str = "rail-18_module_schematic";
const MODULE_ENTRY: &str = "sensor-board";

/// A fixture with a `dut` project and a `probe`; both boards have pull-ups on the bus
const FIXTURE: &str = "short-5_fixture_short";

/// The checks by their ids
fn checks(ids: &[&str]) -> Vec<&'static dyn Check> {
    let all = registered();
    let found: Vec<_> = all
        .iter()
        .copied()
        .filter(|c| ids.contains(&c.meta().id))
        .collect();
    assert_eq!(found.len(), ids.len(), "{ids:?}");
    found
}

/// The case's options with `text` as the project file of the linked board `entry`
fn linked_file(case: &str, entry: &str, text: &str) -> RunOptions {
    linked_text(with_project(case), entry, text)
}

/// `opts` with `text` as the project file of the linked board `entry`
fn linked_text(mut opts: RunOptions, entry: &str, text: &str) -> RunOptions {
    let file = ProjectFile::parse("own.berc.toml", text).expect("a project file");
    let def = opts.config.linked.get_mut(entry).expect("in the case");
    def.project = Arc::new(LinkedProject {
        config: file.config,
        waivers: file.waivers,
        parts: None,
    });
    opts
}

/// `opts` with what the host's own file states in `text` over it
fn host_file(mut opts: RunOptions, text: &str) -> RunOptions {
    let file = ProjectFile::parse("host.berc.toml", text).expect("a project file");
    opts.config.overlay(&file.config);
    opts.config.file = file.config.file;
    opts
}

fn run(case: &str, ids: &[&str], opts: &RunOptions) -> Report {
    run_with(&checks(ids), &design(case), opts).expect("it runs")
}

fn find<'r>(report: &'r Report, fingerprint: &str) -> &'r Finding {
    let mut all = report.findings.iter().chain(&report.candidates);
    all.find(|f| f.fingerprint == fingerprint)
        .unwrap_or_else(|| panic!("no {fingerprint} in {:#?}", fingerprints(report)))
}

fn fingerprints(report: &Report) -> Vec<&str> {
    let all = report.findings.iter().chain(&report.candidates);
    all.map(|f| f.fingerprint.as_str()).collect()
}

fn waiver(fingerprint: &str, board: Option<&str>) -> Waiver {
    Waiver {
        fingerprint: fingerprint.to_owned(),
        board: board.map(str::to_owned),
        input_hash: None,
        who: "test".to_owned(),
        date: Time(0),
        reason: "for the test".to_owned(),
        expires: None,
    }
}

fn waived(mut report: Report, waivers: &[Waiver], opts: &RunOptions) -> Report {
    waiver::apply(&mut report, waivers, &opts.config.linked, Time(0));
    report
}

/// What a linked board's file waives, in its text
fn waives(fingerprint: &str) -> String {
    format!(
        "[[waiver]]\nfingerprint = \"{fingerprint}\"\nwho = \"test\"\ndate = 2026-12-01\nreason = \"right as it is\"\n"
    )
}

// What the report shows

#[test]
fn what_a_linked_board_has_by_itself_is_counted_for_it() {
    let opts = with_project(MODULE);
    let report = run(MODULE, &["BOM-14", "DEC-7"], &opts);
    let own = find(&report, "BOM-14:board sensor-board");
    assert!(own.linked_own);
    assert!(!find(&report, "BOM-14:part U3").linked_own);
    // On a net that crosses the link
    let joint = find(
        &report,
        "DEC-7:net /3V3_SENSOR|part U4|part sensor-board/U2",
    );
    assert!(!joint.linked_own);
    let own = report.findings.iter().filter(|f| f.linked_own).count();
    assert_eq!(report.summary.warnings, report.findings.len() - own);
    let lines: Vec<String> = report.own_lines().collect();
    assert_eq!(
        lines,
        [format!(
            "sensor-board: {own} warnings of its own; check it by itself"
        )]
    );
    let text = report.to_text();
    assert!(text.contains(&lines[0]), "{text}");
    let of_board = report.findings.iter().filter(|f| f.board == MODULE_ENTRY);
    let ids: Vec<&str> = of_board.map(|f| f.short_id.as_str()).collect();
    let listed = |text: &str| ids.iter().filter(|id| text.contains(**id)).count();
    assert_eq!(listed(&text), 0, "{text}");
    let render = Render {
        linked: true,
        ..Render::default()
    };
    let shown = report.to_text_with(render);
    assert_eq!(listed(&shown), ids.len(), "{shown}");
    assert!(report.to_markdown().contains(&lines[0]));
    let back = Report::from_json(&report.to_json()).expect("its own JSON");
    assert!(find(&back, "BOM-14:board sensor-board").linked_own);
}

#[test]
fn an_error_of_a_linked_board_stays_in_its_count_and_fails_no_run() {
    let mut opts = with_project(FIXTURE);
    opts.config
        .severity
        .insert("DEC-1".to_owned(), Severity::Error);
    let report = run(FIXTURE, &["DEC-1"], &opts);
    assert!(find(&report, "DEC-1:net dut/+5V").linked_own);
    let dut = report.summary.boards.iter().find(|b| b.name == "dut");
    assert_eq!(dut.expect("linked").own.warnings, 1);
    let verdict = verdict(&report, Severity::Info, Vec::new());
    let listed = report.findings.iter().filter(|f| !f.linked_own).count();
    assert_eq!(verdict.failing, listed);
    assert_eq!(
        verdict.exit,
        if listed == 0 {
            Exit::Clean
        } else {
            Exit::Findings
        }
    );
}

#[test]
fn a_finding_inside_a_linked_board_that_it_does_not_have_alone_is_listed() {
    let opts = with_project(FIXTURE);
    let checks = checks(&["DEC-1"]);
    let mut report = run(FIXTURE, &["DEC-1"], &opts);
    let mut f = find(&report, "DEC-1:net dut/+5V").clone();
    f.linked_own = false;
    let fixture = design(FIXTURE);
    let (linked, _) = engine::applied(&fixture, &opts.config, None);
    let alone = Alone::run(&checks, &linked, &opts);
    let same = f.clone();
    let mut worse = f.clone();
    worse.severity = Severity::Error;
    let mut in_a_state = f.clone();
    in_a_state.states = vec!["probe off".to_owned()];
    let mut only_linked = f;
    only_linked.identity.by_itself = Some("DEC-1:net /OTHER".to_owned());
    report.findings = vec![same, worse, in_a_state, only_linked];
    alone.mark(&mut report.findings);
    let own: Vec<bool> = report.findings.iter().map(|f| f.linked_own).collect();
    assert_eq!(own, [true, false, false, false]);
}

#[test]
fn a_check_the_linked_board_turns_off_is_quiet_there_only() {
    let off = "[checks]\ndisabled = [\"BOM-14\"]\n";
    let report = run(MODULE, &["BOM-14"], &linked_file(MODULE, MODULE_ENTRY, off));
    assert!(!report.findings.is_empty());
    let mut boards = report.findings.iter().map(|f| f.board.as_str());
    assert!(boards.all(|board| board == MODULE));
}

// Fingerprints, waivers and baselines

const JOINT: &str = "RAIL-18:net /3V3_SENSOR|part U3|part sensor-board/U1";
const JOINT_BEFORE: &str =
    "RAIL-18:net /3V3_SENSOR = sensor-board/+3V3|part U3|part sensor-board/U1";

#[test]
fn a_fingerprint_has_the_boards_own_net_name() {
    let report = run(MODULE, &["RAIL-18"], &with_project(MODULE));
    let f = find(&report, JOINT);
    let net = f.subjects.iter().find(|s| s.kind == "net").expect("a net");
    assert_eq!(net.name, "/3V3_SENSOR = sensor-board/+3V3");
}

#[test]
fn a_waiver_matches_with_and_without_the_link() {
    let opts = with_project(MODULE);
    let report = || run(MODULE, &["RAIL-18", "TEST-4"], &opts);
    // As it is written now, as it was with the link, and as it was before there was one
    for (fingerprint, board) in [
        (JOINT, None),
        (JOINT_BEFORE, None),
        (JOINT_BEFORE, Some(MODULE)),
        ("TEST-4:net GND", None),
        ("TEST-4:net GND = sensor-board/GND", Some(MODULE)),
    ] {
        let report = waived(report(), &[waiver(fingerprint, board)], &opts);
        assert_eq!(report.summary.waived, 1, "{fingerprint}");
    }
    for (fingerprint, board) in [
        ("TEST-4:net sensor-board/GND", None),
        ("TEST-4:net GND", Some(MODULE_ENTRY)),
        ("TEST-4:net +3V3", None),
    ] {
        let report = waived(report(), &[waiver(fingerprint, board)], &opts);
        assert_eq!(report.summary.waived, 0, "{fingerprint}");
    }
}

#[test]
fn an_unlinked_design_has_the_same_fingerprints() {
    let alone = run(MODULE, &["TEST-4"], &RunOptions::default());
    let linked = run(MODULE, &["TEST-4"], &with_project(MODULE));
    for f in &alone.findings {
        find(&linked, &f.fingerprint);
    }
    assert!(!alone.findings.is_empty());
}

#[test]
fn an_older_baseline_still_matches() {
    let ids = ["RAIL-18", "BOM-14"];
    let mut report = run(MODULE, &ids, &with_project(MODULE));
    let mut before = report.clone();
    for f in &mut before.findings {
        f.linked_own = false;
        if f.fingerprint == JOINT {
            f.fingerprint = JOINT_BEFORE.to_owned();
        }
    }
    report.compare(&before);
    let delta = report.baseline.as_ref().expect("compared");
    let listed = report.findings.iter().filter(|f| !f.linked_own).count();
    assert_eq!((delta.new, delta.unchanged), (0, listed));
    assert!(delta.fixed.is_empty(), "{:#?}", delta.fixed);
    let own = find(&report, "BOM-14:board sensor-board");
    assert_eq!(own.baseline, None);
}

#[test]
fn a_finding_that_was_the_linked_boards_own_is_new_when_it_is_listed() {
    let mut report = run(MODULE, &["RAIL-18"], &with_project(MODULE));
    let mut before = report.clone();
    before.findings[0].linked_own = true;
    report.compare(&before);
    assert_eq!(find(&report, JOINT).baseline, Some(BaselineState::New));
}

#[test]
fn a_waiver_of_the_linked_board_covers_what_lies_inside_it() {
    let own = waives("BOM-14:board sensor-board");
    let opts = linked_file(MODULE, MODULE_ENTRY, &own);
    let before = run(MODULE, &["BOM-14"], &opts);
    let warnings = |report: &Report| report.summary.boards[1].own.warnings;
    let (listed, own) = (before.summary.warnings, warnings(&before));
    let report = waived(before, &[], &opts);
    let f = find(&report, "BOM-14:board sensor-board");
    let met = f.waiver.as_ref().expect("waived");
    assert_eq!(met.linked.as_deref(), Some(MODULE_ENTRY));
    assert_eq!(warnings(&report), own - 1);
    let summary = &report.summary;
    assert_eq!((summary.warnings, summary.waived), (listed, 0));
}

#[test]
fn a_waiver_of_the_linked_board_hides_nothing_of_the_joint() {
    // The board has it by itself too, but the net now goes on to the host
    let alone = design_of(MODULE, MODULE_ENTRY);
    let report = run_with(&checks(&["TEST-4"]), &alone, &RunOptions::default()).expect("it runs");
    let by_itself = "TEST-4:net +3V3";
    find(&report, by_itself);
    let opts = linked_file(MODULE, MODULE_ENTRY, &waives(by_itself));
    let report = waived(run(MODULE, &["TEST-4"], &opts), &[], &opts);
    let f = find(&report, "TEST-4:net /3V3_SENSOR");
    assert!(f.waiver.is_none() && !f.linked_own);
}

// A ground crosses every link

/// The host and a display joined by J1, each with a part between two nets
fn grounds(host: [&str; 2], display: [&str; 2]) -> Design {
    let board = |name: &str, [signal, ground]: [&str; 2]| {
        let node = |net: &str, pin: usize| {
            let parts = ["J1", "U1"].map(|part| format!(r#"(node (ref "{part}") (pin "{pin}"))"#));
            format!(
                r#"(net (code "{pin}") (name "{net}") {} {})"#,
                parts[0], parts[1]
            )
        };
        let comp = |part: &str, lib: &str, symbol: &str| {
            format!(
                r#"(comp (ref "{part}") (value "{symbol}") (libsource (lib "{lib}") (part "{symbol}") (description ""))
                (sheetpath (names "/") (tstamps "/")) (tstamps "{part}"))"#
            )
        };
        let text = format!(
            r#"(export (version "E") (design (source "t.kicad_sch") (tool "Eeschema 8.0.9"))
            (components {} {}) (libparts) (nets {} {}))"#,
            comp("J1", "Connector_Generic", "Conn_01x02"),
            comp("U1", "Test", "Chip"),
            node(signal, 1),
            node(ground, 2)
        );
        let mut board = erc_kicad::netlist::read(&text, "t.net")
            .expect("a netlist")
            .0;
        board.name = name.to_owned();
        board
    };
    let boards = vec![board("host", host), board("display", display)];
    let end = |id: usize| {
        let part = boards[id].part_by_designator("J1").expect("a connector");
        (BoardId::from_index(id), part)
    };
    let link = erc_model::BoardLink {
        a: end(0),
        b: end(1),
        map: erc_model::LinkMap::ByNumber,
        source: erc_model::Provenance::Datasheet {
            doc: "test".to_owned(),
        },
    };
    Design {
        links: vec![link],
        boards,
    }
}

/// A finding of the joined boards on `net` and U1 of `board`, as [`names::map_back`] leaves it
fn mapped(design: &Design, net: &str, board: &str) -> Finding {
    let sys = erc_model::system::flatten(design);
    let config = crate::Config::default();
    let cx = Ctx::new(&sys.design, BoardId(0), None, &config);
    let flat = &sys.design.boards[0];
    let id = |name: &str| {
        let at = flat.nets.iter().position(|n| n.name == name);
        erc_model::NetId::from_index(at.unwrap_or_else(|| panic!("no {name}")))
    };
    let part = flat.part_by_designator(board).expect("a part");
    let meta = checks(&["SHORT-6"])[0].meta();
    let mut f = cx
        .finding(meta)
        .net(id(net))
        .part(part)
        .message("test")
        .build();
    let ids = (0..design.boards.len()).map(BoardId::from_index);
    let each: Vec<Ctx> = ids.map(|id| Ctx::new(design, id, None, &config)).collect();
    let boards = names::Boards {
        design,
        config: &config,
        each: &each,
    };
    names::map_back(&mut f, &sys.map, &boards);
    f
}

#[test]
fn a_shared_ground_is_of_the_board_the_finding_is_on() {
    let design = grounds(["/OUT", "GND"], ["/IN", "GND"]);
    let f = mapped(&design, "GND = display/GND", "display/U1");
    assert_eq!(f.board, "display");
    assert_eq!(f.fingerprint, "SHORT-6:net GND|part display/U1");
    let net = f.subjects.iter().find(|s| s.kind == "net").expect("a net");
    assert_eq!(net.subject.board(), BoardId(1));
    // Known to a waiver written while the finding was the host's
    for board in ["display", "host"] {
        assert!(
            names::means(&f, "SHORT-6:net GND|part display/U1", Some(board)),
            "{board}"
        );
    }
    let of_host = mapped(&design, "GND = display/GND", "U1");
    assert_eq!(of_host.board, "host");
}

#[test]
fn a_signal_or_a_ground_of_one_side_stays_of_the_joint() {
    let design = grounds(["/OUT", "GND"], ["/IN", "GND"]);
    let signal = mapped(&design, "/OUT = display/IN", "display/U1");
    assert_eq!(signal.board, "host");
    let design = grounds(["/OUT", "GND"], ["/IN", "/RETURN"]);
    let half = mapped(&design, "GND = display/RETURN", "display/U1");
    assert_eq!(half.board, "host");
}

#[test]
fn what_a_linked_board_has_on_a_shared_ground_is_its_own() {
    let entry = "short-6_power_controller";
    let design = crate::testing::linked("drv-9_relay_flyback", entry);
    let by_itself = "SHORT-6:net GND|part U1|pin U1.4";
    let opts = |text: &str| {
        let mut opts = with_project(MODULE);
        let mut def = opts
            .config
            .linked
            .remove(MODULE_ENTRY)
            .expect("in the case");
        def.board = Some(Arc::new(crate::testing::design(entry).boards.remove(0)));
        opts.config.linked.insert(entry.to_owned(), def);
        linked_text(opts, entry, text)
    };
    let joined = format!("SHORT-6:net GND|part {entry}/U1|pin {entry}/U1.4");
    let run = |opts: &RunOptions| run_with(&checks(&["SHORT-6"]), &design, opts).expect("it runs");
    let report = run(&opts(""));
    let f = find(&report, &joined);
    assert!(f.linked_own);
    assert_eq!(f.board, entry);
    // So a waiver of that board holds, and one for another pin does not
    let opts_waived = opts(&waives(by_itself));
    let report = waived(run(&opts_waived), &[], &opts_waived);
    assert!(find(&report, &joined).waiver.is_some());
    let opts_other = opts(&waives("SHORT-6:net GND|part U1|pin U1.5"));
    let report = waived(run(&opts_other), &[], &opts_other);
    assert!(find(&report, &joined).waiver.is_none());
}

/// The board of a linked entry as a design of its own
fn design_of(case: &str, entry: &str) -> Design {
    let board = with_project(case).config.linked[entry].board.clone();
    Design {
        boards: vec![(*board.expect("read")).clone()],
        links: Vec::new(),
    }
}

#[test]
fn a_waiver_of_the_host_without_a_board_is_not_for_a_linked_part() {
    let opts = with_project(MODULE);
    let report = run(MODULE, &["DRAW-56"], &opts);
    let f = report.findings.iter().find(|f| f.board == MODULE_ENTRY);
    let f = f.expect("DRAW-56 on the linked board").clone();
    let is_waived = |board| {
        let report = waived(report.clone(), &[waiver(&f.fingerprint, board)], &opts);
        let mut all = report.findings.iter().filter(|f| f.board == MODULE_ENTRY);
        all.any(Finding::waived)
    };
    assert!(!is_waived(None));
    assert!(is_waived(Some(MODULE_ENTRY)));
}

// Whose settings hold

/// The nominal voltage a net has by the project files, with the file and key that state it
fn stated(cx: &Ctx, net: &str) -> Option<(f64, String)> {
    let board = cx.board();
    let net = board.net_by_name(net).expect("a net of the board");
    let volts = cx.project_net(net)?.voltage?.nominal?;
    let name = erc_model::system::primary_name(&board.net(net).name);
    let Provenance::ProjectFile { file, key } = cx
        .config()
        .source(&format!("nets.{}.voltage", toml_key(name)))
    else {
        panic!("a project file states it")
    };
    Some((volts, format!("{file} {key}")))
}

/// What [`stated`] says of the host's /3V3_SENSOR, the linked board's +3V3, and the net they join to
fn voltages(opts: &RunOptions) -> [Option<(f64, String)>; 3] {
    engine::analyse(&design(MODULE), opts, |analysed| {
        let (_, joined) = analysed.system.as_ref().expect("linked");
        [
            stated(&analysed.boards[0], "/3V3_SENSOR"),
            stated(&analysed.boards[1], "+3V3"),
            stated(joined, "/3V3_SENSOR = sensor-board/+3V3"),
        ]
    })
}

#[test]
fn a_voltage_the_linked_board_states_holds_on_the_joint() {
    let own = "[nets.\"+3V3\"]\nvoltage = 3.3\n";
    let opts = linked_file(MODULE, MODULE_ENTRY, own);
    let expected = Some((3.3, "own.berc.toml nets.\"+3V3\".voltage".to_owned()));
    let [_, own, joint] = voltages(&opts);
    assert_eq!((&own, &joint), (&expected, &expected));
}

#[test]
fn the_host_wins_and_a_contradiction_is_noted() {
    let of = |own: &str, host: &str| {
        let own = format!("[nets.\"+3V3\"]\nvoltage = {own}\n");
        let host = format!("[nets.\"/3V3_SENSOR\"]\nvoltage = {host}\n");
        host_file(linked_file(MODULE, MODULE_ENTRY, &own), &host)
    };
    let opts = of("3.3", "5.0");
    for stated in voltages(&opts) {
        let from = "host.berc.toml nets.\"/3V3_SENSOR\".voltage".to_owned();
        assert_eq!(stated, Some((5.0, from)));
    }
    let notes = |opts: &RunOptions| -> Vec<String> {
        let report = run(MODULE, &["RAIL-18"], opts);
        let of_links = report.notes.into_iter().filter(|n| n.kind == "link");
        of_links.map(|n| n.message).collect()
    };
    let found = notes(&opts);
    let [note] = &found[..] else {
        panic!("one note: {found:?}")
    };
    for part in ["host.berc.toml", "own.berc.toml", "/3V3_SENSOR", "+3V3"] {
        assert!(note.contains(part), "{part}: {note}");
    }
    // Two that can both hold
    let range = "{ min = 3.0, max = 3.6, nominal = 3.3 }";
    assert!(notes(&of(range, "3.4")).is_empty());
}

#[test]
fn the_host_states_facts_of_a_linked_part_over_its_own_file() {
    let own = "[parts.U2]\nvalue = \"OWN\"\nfootprint = \"OWN\"\n";
    let host = "[parts.\"sensor-board/U2\"]\nvalue = \"HOST\"\n";
    let opts = host_file(linked_file(MODULE, MODULE_ENTRY, own), host);
    engine::analyse(&design(MODULE), &opts, |analysed| {
        let (_, joined) = analysed.system.as_ref().expect("linked");
        for (config, name) in [
            (analysed.boards[1].config(), "U2"),
            (joined.config(), "sensor-board/U2"),
        ] {
            let settings: &PartSettings = &config.parts[name];
            assert_eq!(settings.value.as_deref(), Some("HOST"), "{name}");
            assert_eq!(settings.footprint.as_deref(), Some("OWN"), "{name}");
        }
        // The host's own U2 is another part
        assert!(!analysed.boards[0].config().parts.contains_key("U2"));
    });
}

#[test]
fn each_board_has_its_own_parts_snapshot() {
    let mut opts = with_project(MODULE);
    let lock = |source: &str| PartsLock {
        source: source.to_owned(),
        ..PartsLock::default()
    };
    opts.parts = Some(Arc::new(lock("host")));
    let def = opts
        .config
        .linked
        .get_mut(MODULE_ENTRY)
        .expect("in the case");
    Arc::make_mut(&mut def.project).parts = Some(Arc::new(lock("own")));
    let sources = engine::analyse(&design(MODULE), &opts, |analysed| {
        let each = analysed.boards.iter();
        each.map(|cx| cx.parts().map(|p| p.source.clone()))
            .collect::<Vec<_>>()
    });
    assert_eq!(sources, [Some("host".to_owned()), Some("own".to_owned())]);
}
