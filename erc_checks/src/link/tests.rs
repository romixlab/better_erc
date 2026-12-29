use super::*;
use crate::internals::PartSettings;
use crate::meta::Check;
use crate::testing::{design, report_with, with_project};

const CASE: &str = "rail-18_module_schematic";

/// The case's design and config, J5 naming `internals` from the project file when given
fn case(internals: &[(&str, &str)]) -> (Design, Config) {
    let mut config = with_project(CASE).config;
    for (part, text) in internals {
        config.parts.insert(
            (*part).to_owned(),
            PartSettings {
                internals: Some((*text).to_owned()),
                ..PartSettings::default()
            },
        );
    }
    (design(CASE), config)
}

#[test]
fn a_header_part_links_its_board() {
    let (design, config) = case(&[]);
    let (linked, notes) = apply(&design, &config);
    assert!(notes.is_empty(), "{notes:?}");
    let names: Vec<&str> = linked.boards.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, [CASE, "sensor-board"]);
    let module = &linked.boards[1];
    assert_eq!(module.sheets[0].file, "modules/sensor-board.kicad_sch");
    let drawn = module
        .geometry
        .as_ref()
        .expect("a sheet file has a drawing");
    assert_eq!(drawn.sheets[0].file, module.sheets[0].file);
    let [link] = &linked.links[..] else {
        panic!("one link: {:?}", linked.links)
    };
    assert_eq!(linked.boards[0].part(link.a.1).designator, "J5");
    assert_eq!(
        (link.b.0, module.part(link.b.1).designator.as_str()),
        (BoardId(1), "J1")
    );
    assert_eq!(link.map, LinkMap::ByNumber);
    assert_eq!(link.pairs(&linked).len(), 4);
}

#[test]
fn instances_are_boards_of_their_own() {
    let (design, config) = case(&[("J5", "sensor-board@A:J1"), ("U4", "sensor-board@B:J1")]);
    let (linked, notes) = apply(&design, &config);
    assert!(notes.is_empty(), "{notes:?}");
    let names: Vec<&str> = linked.boards.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, [CASE, "sensor-board@A", "sensor-board@B"]);
    assert_eq!(linked.links.len(), 2);
}

#[test]
fn what_cannot_be_linked_is_noted() {
    let (design, config) = case(&[("J5", "sensor-board"), ("U4", "sensor-board:J7")]);
    let (linked, notes) = apply(&design, &config);
    assert!(linked.links.is_empty());
    assert_eq!(
        notes,
        [
            "project file parts.J5.internals: \"sensor-board\" names no header part of sensor-board: write sensor-board:REF, not linked",
            "project file parts.U4.internals: modules/sensor-board.kicad_sch has no part J7, not linked",
        ]
    );
    let (design, config) = case(&[("U4", "sensor-board:J1")]);
    let (linked, notes) = apply(&design, &config);
    assert_eq!(linked.links.len(), 1);
    assert_eq!(
        notes,
        [
            "project file parts.U4.internals: J5 is also sensor-board:J1; name the instances (sensor-board@A:J1, sensor-board@B:J1), or give each part a map to pins of its own, not linked"
        ]
    );
    let (design, mut config) = case(&[]);
    config
        .linked
        .get_mut("sensor-board")
        .expect("in the case")
        .board = None;
    let (_, notes) = apply(&design, &config);
    assert_eq!(
        notes,
        ["J5 field Internals: the board of sensor-board was not read, not linked"]
    );
}

#[test]
fn no_link_leaves_the_design_alone() {
    let design = design("drv-14_fan_header");
    let (d, notes) = apply(&design, &Config::default());
    assert!(matches!(d, Cow::Borrowed(_)));
    assert!(notes.is_empty());
}

#[test]
fn nets_join_through_the_header_only() {
    let case = "i2c-1_pull_ups_on_linked_board";
    let (design, opts) = (design(case), with_project(case));
    let (linked, notes) = apply(&design, &opts.config);
    assert!(notes.is_empty(), "{notes:?}");
    let system = erc_model::system::flatten(&linked);
    let names: Vec<&str> = system.design.boards[0]
        .nets
        .iter()
        .map(|n| n.name.as_str())
        .collect();
    for joined in [
        "/SDA = sensor/SDA",
        "/SCL = sensor/SCL",
        "+3V3 = sensor/+3V3",
    ] {
        assert!(names.contains(&joined), "{joined} in {names:?}");
    }
    // Both boards name a net INT; the header carries neither
    assert!(
        names.contains(&"/INT") && names.contains(&"sensor/INT"),
        "{names:?}"
    );
}

#[test]
fn a_finding_only_the_flipped_plug_has_names_the_orientation() {
    // The adapter wires only the plug's A row; the host has GND on B4, which meets the plug's VBUS when flipped
    let case = "conn-13_usb_c_flipped";
    let short_1 = *crate::meta::registered()
        .iter()
        .find(|c| c.meta().id == "SHORT-1")
        .expect("SHORT-1 is registered");
    let report = crate::testing::report_with(short_1, case, &with_project(case));
    let messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
    assert!(!messages.is_empty(), "the flipped plug shorts VBUS to GND");
    assert!(
        messages.iter().all(|m| m.ends_with("(J1: plug flipped)")),
        "{messages:?}"
    );
}

fn registered(id: &str) -> &'static dyn Check {
    *crate::meta::registered()
        .iter()
        .find(|c| c.meta().id == id)
        .expect("the check is registered")
}

/// The locations of the findings of `check` on the case reported under `board` (the host's name for one whose
/// subjects span boards): what is there, its file and whether it has a position
fn locations_on(check: &str, case: &str, board: &str) -> Vec<Vec<(String, String, bool)>> {
    let report = report_with(registered(check), case, &with_project(case));
    report
        .findings
        .iter()
        .filter(|f| f.board == board)
        .map(|f| {
            f.locations
                .iter()
                .map(|l| (l.what.clone(), l.file.clone(), l.at.is_some()))
                .collect()
        })
        .collect()
}

#[test]
fn a_finding_on_a_linked_board_shows_on_the_host_connector() {
    let case = "short-5_fixture_short";
    // The shorted net is the host's GND too, so the finding is the host's
    let [found] = &locations_on("SHORT-5", case, case)[..] else {
        panic!("one SHORT-5")
    };
    let host = format!("{case}.kicad_sch");
    assert!(
        found.contains(&("linked board dut through J1".to_owned(), host, true)),
        "{found:?}"
    );
    assert!(
        found.iter().all(|(what, _, _)| !what.contains("probe")),
        "the finding names nothing of the probe: {found:?}"
    );
}

#[test]
fn a_finding_on_a_board_on_needles_shows_on_a_needle() {
    let case = "test-8_pogo_needles";
    let found = locations_on("BOM-14", case, "dut");
    let host: Vec<Vec<&str>> = found
        .iter()
        .map(|f| {
            f.iter()
                .filter(|(_, file, _)| *file == format!("{case}.kicad_sch"))
                .map(|(what, _, _)| what.as_str())
                .collect()
        })
        .collect();
    assert_eq!(host, [["linked board dut through TP1"]]);
}

/// A board linked through J1 and J2: a finding on J2 shows on J2, not on the first connector of the board
#[test]
fn a_subject_that_links_the_board_gets_the_marker() {
    let case = "conn-13_mirrored_mezzanine";
    let (design, opts) = (design(case), with_project(case));
    let mut linked = apply(&design, &opts.config).0.into_owned();
    let of = |designator: &str| {
        linked
            .links
            .iter()
            .position(|l| linked.boards[0].part(l.a.1).designator == designator)
            .expect("in the case")
    };
    let (first, second) = (of("J1"), of("J2"));
    let mezz = linked.links[first].b;
    linked.links[second].b = mezz;
    let mut report = report_with(registered("CONN-13"), case, &opts);
    for (designator, fingerprint) in [("J1", "CONN-13:part J1"), ("J2", "CONN-13:part J2")] {
        let finding = report
            .findings
            .iter_mut()
            .find(|f| f.fingerprint == fingerprint)
            .expect("the case has both");
        finding.locations.clear();
        for s in &mut finding.related {
            s.subject = erc_model::Subject::Part(mezz.0, mezz.1);
        }
        locate::add_host_locations(&linked, std::iter::once(&mut *finding));
        let whats: Vec<&str> = finding.locations.iter().map(|l| l.what.as_str()).collect();
        assert_eq!(whats, [format!("linked board mezz through {designator}")]);
    }
}

const FIXTURE: &str = "short-5_fixture_short";

/// The design of [`FIXTURE`] and its config with these `[parts]` naming internals: `dut` has the connectors J1 and J2,
/// `probe` has J1
fn onward(internals: &[(&str, &str)]) -> (Design, Config) {
    let mut config = with_project(FIXTURE).config;
    config.parts.clear();
    for (part, text) in internals {
        let settings = PartSettings {
            internals: Some((*text).to_owned()),
            ..PartSettings::default()
        };
        config.parts.insert((*part).to_owned(), settings);
    }
    (design(FIXTURE), config)
}

/// The links as `near part - far part`
fn ends(linked: &Design) -> Vec<String> {
    let links = linked.links.iter();
    links
        .map(|l| format!("{} - {}", name_of(linked, l.a), name_of(linked, l.b)))
        .collect()
}

#[test]
fn two_adapters_that_name_one_instance_hold_one_board() {
    let (design, config) = onward(&[
        ("J1", "probe@A:J1"),
        ("J2", "probe@B:J1"),
        ("probe@A/R1", "dut@X:J1"),
        ("probe@B/R1", "dut@X:J2"),
    ]);
    let (linked, notes) = apply(&design, &config);
    assert!(notes.is_empty(), "{notes:?}");
    let names: Vec<&str> = linked.boards.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, [FIXTURE, "probe@A", "probe@B", "dut@X"]);
    assert_eq!(
        ends(&linked),
        [
            "J1 - probe@A/J1",
            "J2 - probe@B/J1",
            "probe@A/R1 - dut@X/J1",
            "probe@B/R1 - dut@X/J2",
        ]
    );
    // The board goes only when no adapter holds it
    let gone = |names: &[&str]| -> Vec<&str> {
        let ids = erc_model::system::gone_with(&linked, &names.iter().copied().collect());
        ids.iter().map(|b| linked.board(*b).name.as_str()).collect()
    };
    assert_eq!(gone(&["probe@A"]), ["probe@A"]);
    assert_eq!(gone(&["dut@X"]), ["dut@X"]);
    assert_eq!(
        gone(&["probe@A", "probe@B"]),
        ["probe@A", "probe@B", "dut@X"]
    );
}

#[test]
fn a_chain_goes_on_board_by_board() {
    let (design, config) = onward(&[
        ("J1", "dut@A:J1"),
        ("J2", "probe@Z:J1"),
        ("dut@A/J2", "dut@B:J1"),
        ("dut@B/J2", "probe:J1"),
    ]);
    let (linked, notes) = apply(&design, &config);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        ends(&linked),
        [
            "J1 - dut@A/J1",
            "J2 - probe@Z/J1",
            "dut@A/J2 - dut@B/J1",
            "dut@B/J2 - probe/J1",
        ]
    );
}

#[test]
fn a_header_named_twice_through_two_boards_says_how_to_name_one() {
    let (design, config) = onward(&[
        ("J1", "probe@A:J1"),
        ("J2", "probe@B:J1"),
        ("probe@A/R1", "dut:J1"),
        ("probe@B/R1", "dut:J1"),
    ]);
    let (linked, notes) = apply(&design, &config);
    assert_eq!(linked.links.len(), 3);
    assert_eq!(
        notes,
        [
            "project file parts.\"probe@B/R1\".internals: probe@A/R1 is also dut:J1; name the instances (dut@A:J1, dut@B:J1), or give each part a map to pins of its own, not linked"
        ]
    );
}

/// Needles on a pin header: each part touches a pin of its own
#[test]
fn parts_share_a_header_when_their_maps_name_different_pins() {
    let with = |second: &str| {
        let (design, mut config) = onward(&[("J1", "dut:J1"), ("J2", "dut:J1")]);
        for (part, far) in [("J1", "1"), ("J2", second)] {
            let settings = config.parts.get_mut(part).expect("in the case");
            settings.map = Some(LinkMap::Table(vec![("1".into(), far.into())]));
        }
        let (linked, notes) = apply(&design, &config);
        (ends(&linked), notes)
    };
    let (linked, notes) = with("2");
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(linked, ["J1 - dut/J1", "J2 - dut/J1"]);
    let (linked, notes) = with("1");
    assert_eq!(linked, ["J1 - dut/J1"]);
    assert_eq!(notes.len(), 1, "{notes:?}");
}

/// The `Internals` field of a linked board's part speaks of that board's own project
#[test]
fn a_field_on_a_linked_board_links_nothing() {
    let (design, mut config) = onward(&[("J1", "dut:J1"), ("J2", "")]);
    config.parts.remove("J2");
    let dut = config.linked.get_mut("dut").expect("in the case");
    let mut board = Board::clone(dut.board.as_ref().expect("was read"));
    let j2 = board.part_by_designator("J2").expect("in the case");
    let field = design.boards[0]
        .part_by_designator("J2")
        .map(|p| design.boards[0].part(p).fields.clone())
        .expect("names probe:J1");
    board.parts[j2.index()].fields = field;
    dut.board = Some(Arc::new(board));
    let (linked, notes) = apply(&design, &config);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(ends(&linked), ["J1 - dut/J1", "J2 - probe/J1"]);
}

/// The report of a check on the fixture whose dut links on from J2
fn behind_the_dut(id: &str, settings: PartSettings) -> crate::Report {
    let mut opts = with_project(FIXTURE);
    opts.config.parts.insert("dut/J2".to_owned(), settings);
    report_with(registered(id), FIXTURE, &opts)
}

#[test]
fn a_clash_behind_a_linked_board_names_the_connector_and_its_table() {
    let probe = |map| PartSettings {
        internals: Some("probe@B:J1".to_owned()),
        map,
        ..PartSettings::default()
    };
    let report = behind_the_dut("CONN-13", probe(None));
    let found = report
        .findings
        .iter()
        .find(|f| f.fingerprint == "CONN-13:part dut/J2")
        .unwrap_or_else(|| panic!("{:#?}", report.findings));
    assert!(
        found.message.starts_with("dut/J2 mates probe@B/J1: "),
        "{}",
        found.message
    );
    assert_eq!(found.board, "dut");
    let whats: Vec<&str> = found.locations.iter().map(|l| l.what.as_str()).collect();
    assert!(whats.contains(&"linked board dut through J1"), "{whats:?}");
    assert!(
        whats.contains(&"linked board probe@B through J1"),
        "{whats:?}"
    );
}

#[test]
fn roles_and_facts_reach_the_parts_of_a_linked_board() {
    let (design, mut config) = onward(&[("J1", "dut:J1"), ("dut/J2", "pc-fan-4pin")]);
    config
        .parts
        .insert("dut/J77".to_owned(), PartSettings::default());
    let (linked, _) = apply(&design, &config);
    let (filled, notes) = crate::internals::apply(&linked, &config);
    let dut = filled.boards.iter().find(|b| b.name == "dut");
    assert!(!dut.expect("linked").internals.roles.is_empty());
    assert_eq!(
        notes,
        ["project file parts.\"dut/J77\": no board has a part dut/J77"]
    );
}
